use anyhow::{Context, Result};
use std::env;
use std::sync::Arc;

use crate::coord::Coord;
use crate::lockfile::Lockfile;
use crate::manifest::Manifest;
use crate::pom::Scope;
use crate::registry::{Registry, DEFAULT_REPO};
use crate::resolver::{ResolveRequest, Resolver};
use crate::status;
use crate::version::VersionReq;

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest = Manifest::load(&cwd).context("not inside a kargo package")?;

    // Workspace dispatch.
    if let Some(ws) = manifest.workspace.clone() {
        let original = env::current_dir()?;
        for member in &ws.members {
            env::set_current_dir(cwd.join(member))?;
            let result = run();
            env::set_current_dir(&original)?;
            result?;
        }
        return Ok(());
    }

    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(install_async(&manifest, &cwd))
}

async fn install_async(manifest: &Manifest, cwd: &std::path::Path) -> Result<()> {
    // Advisory lock on ~/.kargo/cache/.install.lock — concurrent `kargo install`
    // invocations against a shared cache serialise here. The lock guard is held
    // for the whole resolve+download phase and released on drop.
    let mut lock_handle = crate::cache::install_lock()?;
    let try_first = lock_handle.try_write().is_ok();
    if !try_first {
        status::line(
            "Blocking",
            console::Color::Yellow,
            "waiting for cache lock (another kargo install is running)",
        );
    }
    let _guard = lock_handle
        .write()
        .map_err(|e| anyhow::anyhow!("failed to acquire cache lock: {e}"))?;

    status::updating("Maven Central index");

    let registry = Arc::new(Registry::central()?);
    let resolver = Resolver::new(registry.clone());

    // Build resolution requests: deps + dev-deps + auto-injected stdlib.
    // Skip the auto-injection if the user has explicitly listed kotlin-stdlib —
    // their pin should win, and we shouldn't double-resolve at two versions.
    const STDLIB_KEY: &str = "org.jetbrains.kotlin:kotlin-stdlib";
    let user_pinned_stdlib = manifest.dependencies.contains_key(STDLIB_KEY)
        || manifest.dev_dependencies.contains_key(STDLIB_KEY);
    let mut requests: Vec<ResolveRequest> = Vec::new();
    if !user_pinned_stdlib {
        requests.push(ResolveRequest {
            coord: Coord::new(
                "org.jetbrains.kotlin",
                "kotlin-stdlib",
                manifest.package.kotlin.clone(),
            ),
            scope: Scope::Compile,
        });
    }
    for (key, ver) in &manifest.dependencies {
        let req = VersionReq::parse(ver)?;
        let parts: Vec<&str> = key.splitn(2, ':').collect();
        if parts.len() != 2 {
            anyhow::bail!("invalid dependency key `{key}` — expected `group:artifact`");
        }
        requests.push(ResolveRequest {
            coord: Coord::new(parts[0], parts[1], req.version().to_string()),
            scope: Scope::Compile,
        });
    }
    for (key, ver) in &manifest.dev_dependencies {
        let req = VersionReq::parse(ver)?;
        let parts: Vec<&str> = key.splitn(2, ':').collect();
        if parts.len() != 2 {
            anyhow::bail!("invalid dev-dependency key `{key}`");
        }
        requests.push(ResolveRequest {
            coord: Coord::new(parts[0], parts[1], req.version().to_string()),
            scope: Scope::Test,
        });
    }

    let resolved = resolver.resolve(requests).await?;
    status::compiling(format!(
        "resolved {} dependencies for `{}`",
        resolved.len(),
        manifest.package.name
    ));

    // Download JARs (skip pom-only packages).
    let mut to_fetch: Vec<_> = resolved
        .iter()
        .filter(|r| r.packaging.has_jar())
        .map(|r| r.coord.clone())
        .collect();
    to_fetch.sort();
    to_fetch.dedup();

    use futures::stream::{self, StreamExt};
    let registry_for_fetch = registry.clone();
    let results: Vec<Result<(crate::coord::Coord, String)>> = stream::iter(to_fetch)
        .map(|coord| {
            let reg = registry_for_fetch.clone();
            async move {
                status::downloading(format!("{}", coord));
                let (_, sha) = reg.fetch_jar(&coord).await?;
                Ok((coord, sha))
            }
        })
        .buffer_unordered(6)
        .collect()
        .await;
    let mut hashes: std::collections::HashMap<crate::coord::Coord, String> =
        std::collections::HashMap::new();
    for r in results {
        let (coord, sha) = r?;
        hashes.insert(coord, sha);
    }

    let lock = Lockfile::from_resolved(&resolved, DEFAULT_REPO, &hashes)?;
    lock.save(cwd)?;

    status::finished(format!("{} packages locked", lock.package.len()));
    Ok(())
}
