use anyhow::{Context, Result};
use std::env;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use crate::cache;
use crate::coord::Coord;
use crate::kotlinc::{self, CompileSpec};
use crate::lockfile::Lockfile;
use crate::manifest::Manifest;
use crate::status;

pub fn run(release: bool) -> Result<()> {
    run_with(release, false)
}

pub fn run_with(release: bool, force: bool) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest = Manifest::load(&cwd).context("not inside a kargo package")?;

    // Workspace dispatch: if [workspace] is present, recurse into each member.
    if let Some(ws) = manifest.workspace.clone() {
        crate::status::line(
            "Workspace",
            console::Color::Cyan,
            format!("{} members", ws.members.len()),
        );
        let original = env::current_dir()?;
        for member in &ws.members {
            let member_dir = cwd.join(member);
            if !member_dir.join("kargo.toml").exists() {
                anyhow::bail!(
                    "workspace member `{member}` has no kargo.toml at {}",
                    member_dir.display()
                );
            }
            env::set_current_dir(&member_dir)?;
            let result = run_with(release, force);
            env::set_current_dir(&original)?;
            result?;
        }
        return Ok(());
    }

    let lock = ensure_lock(&cwd)?;

    let profile = if release { "release" } else { "dev" };
    let target_dir = cwd.join("target").join(profile);
    let output_jar = target_dir.join(format!("{}.jar", manifest.package.name));
    let fingerprint_path = target_dir.join(".fingerprint");

    let sources = kotlinc::collect_kt_sources(&cwd.join("src/main/kotlin"))?;
    if sources.is_empty() {
        anyhow::bail!("no .kt sources found in src/main/kotlin");
    }

    let classpath_paths = filter_stdlib(jar_classpath_from_lock(&lock)?);
    let current_fp = Fingerprint::compute(&sources, &cwd, &classpath_paths, &manifest);

    // Incremental skip — fingerprint catches source deletion, kotlinc upgrade,
    // edition/jvm_target changes; mtime catches edits. Both must agree.
    if !force
        && !needs_rebuild(&output_jar, &sources, &cwd)?
        && Fingerprint::matches_stamp(&fingerprint_path, &current_fp)?
    {
        status::fresh(format!(
            "{} v{} (no changes)",
            manifest.package.name, manifest.package.version
        ));
        eprintln!("        Output: {}", output_jar.display());
        return Ok(());
    }

    let start = Instant::now();
    status::compiling(format!(
        "{} v{} ({})",
        manifest.package.name,
        manifest.package.version,
        cwd.display()
    ));

    std::fs::create_dir_all(&target_dir)?;

    let spec = CompileSpec {
        sources: sources.clone(),
        classpath: classpath_paths,
        output: output_jar.clone(),
        include_runtime: true,
        jvm_target: manifest.package.jvm_target.clone(),
        module_name: Some(manifest.package.name.clone()),
        no_stdlib: false,
        no_reflect: false,
    };
    kotlinc::compile(&spec)?;

    // Persist the fingerprint after a successful build.
    current_fp.write(&fingerprint_path)?;

    // On --release, also produce sources JAR + pom.xml for publishing.
    if release {
        let src_dir = cwd.join("src/main/kotlin");
        let sources_jar = crate::publish::sources_jar_path(
            &target_dir,
            &manifest.package.name,
            &manifest.package.version,
        );
        if let Err(e) = crate::publish::build_sources_jar(&src_dir, &sources_jar) {
            status::warn(format!("sources jar generation failed: {e}"));
        } else {
            eprintln!("        Sources: {}", sources_jar.display());
        }
        let pom_xml = crate::publish::render_pom(&manifest, Some(&lock));
        let pom_path = crate::publish::pom_path(
            &target_dir,
            &manifest.package.name,
            &manifest.package.version,
        );
        std::fs::write(&pom_path, pom_xml).context("writing pom.xml")?;
        eprintln!("        POM:     {}", pom_path.display());
    }

    let elapsed = start.elapsed();
    status::finished(format!(
        "`{}` profile target(s) in {:.2}s",
        profile,
        elapsed.as_secs_f64()
    ));
    eprintln!("        Output: {}", output_jar.display());
    Ok(())
}

#[derive(Debug, serde::Serialize, serde::Deserialize, PartialEq)]
struct Fingerprint {
    kargo_version: String,
    kotlin: String,
    jvm_target: Option<String>,
    edition: Option<String>,
    source_files: Vec<String>,
    classpath_hash: String,
}

impl Fingerprint {
    fn compute(
        sources: &[PathBuf],
        cwd: &Path,
        classpath: &[PathBuf],
        manifest: &Manifest,
    ) -> Self {
        use sha2::{Digest, Sha256};
        let mut source_files: Vec<String> = sources
            .iter()
            .map(|p| {
                p.strip_prefix(cwd)
                    .unwrap_or(p)
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        source_files.sort();
        let mut h = Sha256::new();
        let mut cp_strs: Vec<&str> = classpath.iter().map(|p| p.to_str().unwrap_or("")).collect();
        cp_strs.sort();
        for s in &cp_strs {
            h.update(s.as_bytes());
            h.update(b"\n");
        }
        let classpath_hash = hex::encode(h.finalize());
        Self {
            kargo_version: env!("CARGO_PKG_VERSION").to_string(),
            kotlin: manifest.package.kotlin.clone(),
            jvm_target: manifest.package.jvm_target.clone(),
            edition: manifest.package.edition.clone(),
            source_files,
            classpath_hash,
        }
    }

    fn matches_stamp(stamp: &Path, current: &Self) -> Result<bool> {
        let raw = match std::fs::read_to_string(stamp) {
            Ok(s) => s,
            Err(_) => return Ok(false), // no stamp yet — needs rebuild
        };
        let prev: Self = match toml::from_str(&raw) {
            Ok(p) => p,
            Err(_) => return Ok(false), // corrupt stamp — rebuild
        };
        Ok(&prev == current)
    }

    fn write(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let body = toml::to_string_pretty(self).context("serializing fingerprint")?;
        std::fs::write(path, body).context("writing fingerprint")?;
        Ok(())
    }
}

pub(crate) fn ensure_lock(cwd: &Path) -> Result<Lockfile> {
    if let Some(lock) = Lockfile::load(cwd)? {
        return Ok(lock);
    }
    status::updating("kargo.lock not found — running install first");
    crate::commands::install::run()?;
    Lockfile::load(cwd)?.ok_or_else(|| anyhow::anyhow!("install did not produce a kargo.lock"))
}

pub(crate) fn jar_classpath_from_lock(lock: &Lockfile) -> Result<Vec<PathBuf>> {
    let mut paths: Vec<PathBuf> = Vec::new();
    for pkg in &lock.package {
        let parts: Vec<&str> = pkg.name.splitn(2, ':').collect();
        if parts.len() != 2 {
            continue;
        }
        let coord = Coord::new(parts[0], parts[1], pkg.version.clone());
        let p = cache::artifact_path(&coord, "jar", None)?;
        if p.exists() {
            paths.push(p);
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// Drop classpath entries pointing at kotlin-stdlib JARs. With
/// `-include-runtime`, kotlinc embeds its bundled stdlib at link time;
/// leaving a lockfile copy on the classpath causes duplicate-class warnings.
pub(crate) fn filter_stdlib(classpath: Vec<PathBuf>) -> Vec<PathBuf> {
    classpath
        .into_iter()
        .filter(|p| {
            !p.components()
                .any(|c| c.as_os_str().to_str().is_some_and(|s| s == "kotlin-stdlib"))
        })
        .collect()
}

/// True if kotlinc should run. Compares the output JAR's mtime to every
/// source file, plus kargo.toml and kargo.lock.
pub(crate) fn needs_rebuild(jar: &Path, sources: &[PathBuf], cwd: &Path) -> Result<bool> {
    let jar_mtime = match std::fs::metadata(jar).and_then(|m| m.modified()) {
        Ok(t) => t,
        Err(_) => return Ok(true), // no jar -> rebuild
    };
    let trigger_paths = [cwd.join("kargo.toml"), cwd.join("kargo.lock")];
    for path in &trigger_paths {
        if let Ok(t) = std::fs::metadata(path).and_then(|m| m.modified()) {
            if t > jar_mtime {
                return Ok(true);
            }
        }
    }
    for src in sources {
        let t: SystemTime = std::fs::metadata(src)?.modified()?;
        if t > jar_mtime {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn filter_stdlib_drops_stdlib_jar() {
        let cp = vec![
            PathBuf::from(
                "/Users/x/.kargo/cache/maven/org/jetbrains/kotlin/kotlin-stdlib/2.0.20/kotlin-stdlib-2.0.20.jar",
            ),
            PathBuf::from("/Users/x/.kargo/cache/maven/io/ktor/ktor-core/2.3.12/ktor-core-2.3.12.jar"),
        ];
        let filtered = filter_stdlib(cp);
        assert_eq!(filtered.len(), 1);
        assert!(filtered[0].to_string_lossy().contains("ktor-core"));
    }

    #[test]
    fn filter_stdlib_keeps_kotlin_reflect() {
        let cp = vec![PathBuf::from(
            "/cache/org/jetbrains/kotlin/kotlin-reflect/2.0.20/kotlin-reflect-2.0.20.jar",
        )];
        let filtered = filter_stdlib(cp);
        assert_eq!(filtered.len(), 1, "kotlin-reflect must NOT be filtered");
    }
}
