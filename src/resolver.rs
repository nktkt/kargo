use anyhow::{anyhow, Context, Result};
use futures::stream::{FuturesUnordered, StreamExt};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use tokio::sync::Mutex;

use crate::coord::{Coord, GroupArtifact};
use crate::pom::{self, Dependency, EffectivePom, Packaging, Scope};
use crate::registry::Registry;
use crate::version::VersionReq;

#[derive(Debug, Clone)]
pub struct Resolved {
    pub coord: Coord,
    pub packaging: Packaging,
    pub scope: Scope,
    pub direct_dependencies: Vec<Coord>,
}

#[derive(Debug, Clone)]
pub struct ResolveRequest {
    pub coord: Coord,
    pub scope: Scope,
}

/// Recursive Maven dependency resolver. v0.1: BFS, nearest-wins, scope-filtered,
/// honours `<dependencyManagement>` and `<exclusions>` along the path.
pub struct Resolver {
    pub registry: Arc<Registry>,
    pom_cache: Arc<Mutex<HashMap<Coord, Arc<EffectivePom>>>>,
}

impl Resolver {
    pub fn new(registry: Arc<Registry>) -> Self {
        Self {
            registry,
            pom_cache: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub async fn resolve(&self, roots: Vec<ResolveRequest>) -> Result<Vec<Resolved>> {
        // (coord, scope, depth, declaration-order, exclusions)
        #[derive(Clone)]
        struct Node {
            coord: Coord,
            scope: Scope,
            depth: usize,
            order: usize,
            excludes: Vec<GroupArtifact>,
        }

        // Selected version per GA: keep best (smallest depth, then smallest order).
        let mut selected: HashMap<GroupArtifact, (Coord, usize, usize, Scope)> = HashMap::new();
        let mut frontier: Vec<Node> = roots
            .into_iter()
            .enumerate()
            .map(|(i, r)| Node {
                coord: r.coord,
                scope: r.scope,
                depth: 0,
                order: i,
                excludes: Vec::new(),
            })
            .collect();

        // Top-level depMgmt from any root POM (including BOMs we encounter at root).
        let mut root_managed: HashMap<GroupArtifact, String> = HashMap::new();

        let mut depth_marker = 0usize;
        let mut visited: HashSet<Coord> = HashSet::new();

        while !frontier.is_empty() {
            depth_marker += 1;
            // Dedup the layer by Coord (prevents two same-layer nodes both spawning
            // a fetch task) — keep the one with smaller order at equal depth.
            {
                let mut by_coord: HashMap<Coord, Node> = HashMap::new();
                for n in frontier.drain(..) {
                    by_coord
                        .entry(n.coord.clone())
                        .and_modify(|e| {
                            if n.order < e.order {
                                *e = n.clone();
                            }
                        })
                        .or_insert(n);
                }
                frontier = by_coord.into_values().collect();
            }
            // Within a layer, fetch all POMs concurrently (capped via FuturesUnordered).
            let mut tasks: FuturesUnordered<_> = frontier
                .iter()
                .filter(|n| !visited.contains(&n.coord))
                .map(|n| {
                    let n = n.clone();
                    let resolver = self;
                    async move {
                        let pom = resolver.effective_pom(&n.coord).await?;
                        Ok::<(Node, Arc<EffectivePom>), anyhow::Error>((n, pom))
                    }
                })
                .collect();

            let mut next_layer: Vec<Node> = Vec::new();
            while let Some(res) = tasks.next().await {
                let (node, pom) = res?;
                if !visited.insert(node.coord.clone()) {
                    continue;
                }

                // Track selection: insert if better (lower depth, or lower order at same depth).
                let ga = node.coord.ga();
                let better = match selected.get(&ga) {
                    None => true,
                    Some((_, d, o, _)) => node.depth < *d || (node.depth == *d && node.order < *o),
                };
                if better {
                    selected.insert(
                        ga.clone(),
                        (node.coord.clone(), node.depth, node.order, node.scope),
                    );
                } else {
                    // Lost mediation — its children would only be relevant if its
                    // version were chosen. The winning version's POM is/was visited
                    // separately; skip propagating this branch's deps.
                    continue;
                }

                // depMgmt and BOM imports from ROOT POMs become global overrides.
                // Both are gated on depth == 0 (Maven semantics: only root POMs and
                // root-imported BOMs participate in mediation).
                if node.depth == 0 {
                    for (bga, m) in &pom.managed {
                        if !m.version.is_empty() {
                            root_managed.entry(bga.clone()).or_insert(m.version.clone());
                        }
                    }
                    for d in &pom.dependencies {
                        if matches!(d.scope, Scope::Import) {
                            if let Some(v) = effective_version(d, &pom, &root_managed) {
                                if let Ok(bom_coord) = parse_dep_coord(d, &v) {
                                    if let Ok(bom) = self.effective_pom(&bom_coord).await {
                                        for (bga, m) in &bom.managed {
                                            if !m.version.is_empty() {
                                                root_managed
                                                    .entry(bga.clone())
                                                    .or_insert(m.version.clone());
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                // Enqueue child dependencies under appropriate transitive rules.
                for (i, d) in pom.dependencies.iter().enumerate() {
                    if d.optional {
                        continue;
                    }
                    if !transitive_kept(node.scope, d.scope) {
                        continue;
                    }
                    let child_ga = d.ga();
                    if node.excludes.contains(&child_ga) {
                        continue;
                    }
                    let v = match effective_version(d, &pom, &root_managed) {
                        Some(v) => v,
                        None => {
                            crate::status::warn(format!(
                                "skipping {}:{} — no version found in {}",
                                d.group, d.artifact, node.coord
                            ));
                            continue;
                        }
                    };
                    let parsed = match VersionReq::parse(&v) {
                        Ok(r) => r,
                        Err(e) => {
                            crate::status::warn(format!(
                                "skipping {}:{} ({})",
                                d.group, d.artifact, e
                            ));
                            continue;
                        }
                    };
                    let coord = Coord::new(
                        d.group.clone(),
                        d.artifact.clone(),
                        parsed.version().to_string(),
                    );

                    let mut excludes = node.excludes.clone();
                    excludes.extend(d.exclusions.iter().cloned());

                    next_layer.push(Node {
                        coord,
                        scope: transitive_scope(node.scope, d.scope),
                        depth: node.depth + 1,
                        order: i,
                        excludes,
                    });
                }
            }
            frontier = next_layer;
            if depth_marker > 64 {
                return Err(anyhow!(
                    "dependency tree exceeded depth 64 — likely a cycle or pathological POM"
                ));
            }
        }

        // Build the final list. For direct_dependencies of each Resolved, walk its POM again
        // and emit the GAs that survived selection at their resolved versions.
        let mut output: Vec<Resolved> = Vec::new();
        let mut seen: HashSet<GroupArtifact> = HashSet::new();
        let mut queue: Vec<Coord> = selected.values().map(|(c, _, _, _)| c.clone()).collect();
        queue.sort_by_key(|c| c.to_string());

        for coord in queue {
            let ga = coord.ga();
            if !seen.insert(ga.clone()) {
                continue;
            }
            let scope = selected
                .get(&ga)
                .map(|(_, _, _, s)| *s)
                .unwrap_or(Scope::Compile);
            let pom = self.effective_pom(&coord).await?;
            let mut direct = Vec::new();
            for d in &pom.dependencies {
                if d.optional {
                    continue;
                }
                if !transitive_kept(scope, d.scope) {
                    continue;
                }
                let dep_ga = d.ga();
                if let Some((sel_coord, _, _, _)) = selected.get(&dep_ga) {
                    direct.push(sel_coord.clone());
                }
            }
            output.push(Resolved {
                coord,
                packaging: pom.packaging,
                scope,
                direct_dependencies: direct,
            });
        }
        Ok(output)
    }

    async fn effective_pom(&self, coord: &Coord) -> Result<Arc<EffectivePom>> {
        if let Some(p) = self.pom_cache.lock().await.get(coord) {
            return Ok(p.clone());
        }
        let chain = self.fetch_pom_chain(coord).await?;
        let eff = pom::build_effective(chain)
            .with_context(|| format!("building effective POM for {coord}"))?;
        let arc = Arc::new(eff);
        self.pom_cache
            .lock()
            .await
            .insert(coord.clone(), arc.clone());
        Ok(arc)
    }

    async fn fetch_pom_chain(&self, coord: &Coord) -> Result<Vec<pom::RawProject>> {
        let mut chain: Vec<pom::RawProject> = Vec::new();
        // Walk parent chain root-most first → leaf last.
        let mut current_coord = coord.clone();
        loop {
            let xml = self
                .registry
                .fetch_pom(&current_coord)
                .await
                .with_context(|| format!("fetching POM for {current_coord}"))?;
            let parsed =
                pom::parse_raw(&xml).with_context(|| format!("parsing POM for {current_coord}"))?;
            let parent = parsed
                .parent
                .as_ref()
                .map(|p| Coord::new(p.group_id.clone(), p.artifact_id.clone(), p.version.clone()));
            chain.push(parsed);
            match parent {
                Some(p) => current_coord = p,
                None => break,
            }
            if chain.len() > 16 {
                return Err(anyhow!("POM parent chain exceeded depth 16"));
            }
        }
        chain.reverse(); // now: root-most first → leaf last
        Ok(chain)
    }
}

fn parse_dep_coord(d: &Dependency, v: &str) -> Result<Coord> {
    Ok(Coord::new(
        d.group.clone(),
        d.artifact.clone(),
        v.to_string(),
    ))
}

fn effective_version(
    d: &Dependency,
    pom: &EffectivePom,
    root_managed: &HashMap<GroupArtifact, String>,
) -> Option<String> {
    if let Some(v) = &d.version {
        if !v.is_empty() {
            return Some(v.clone());
        }
    }
    let ga = d.ga();
    if let Some(v) = root_managed.get(&ga) {
        return Some(v.clone());
    }
    if let Some(m) = pom.managed.get(&ga) {
        if !m.version.is_empty() {
            return Some(m.version.clone());
        }
    }
    None
}

/// Should the transitive dependency be kept, given parent and child scopes?
fn transitive_kept(parent: Scope, child: Scope) -> bool {
    use Scope::*;
    match (parent, child) {
        (_, Test) | (_, Provided) | (_, System) | (_, Import) => false,
        (Test, _) => false, // tests' transitives are not propagated
        (Compile, _) | (Runtime, _) | (Provided, _) | (System, _) => true,
        (Import, _) => false,
    }
}

fn transitive_scope(parent: Scope, child: Scope) -> Scope {
    use Scope::*;
    match (parent, child) {
        (Compile, Compile) => Compile,
        (Compile, Runtime) => Runtime,
        (Runtime, _) => Runtime,
        (other, _) => other,
    }
}
