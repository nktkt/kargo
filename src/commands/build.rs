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
    let cwd = env::current_dir()?;
    let manifest = Manifest::load(&cwd).context("not inside a kargo package")?;
    let lock = ensure_lock(&cwd)?;

    let profile = if release { "release" } else { "dev" };
    let target_dir = cwd.join("target").join(profile);
    let output_jar = target_dir.join(format!("{}.jar", manifest.package.name));

    let sources = kotlinc::collect_kt_sources(&cwd.join("src/main/kotlin"))?;
    if sources.is_empty() {
        anyhow::bail!("no .kt sources found in src/main/kotlin");
    }

    // Incremental skip: if the output JAR is newer than every source, the
    // manifest, and the lockfile, kotlinc has nothing to do. Saves ~1-2s of
    // JVM startup on no-op rebuilds (the common case under --watch).
    if !needs_rebuild(&output_jar, &sources, &cwd)? {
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

    // -include-runtime embeds kotlin-stdlib; drop the classpath copy to avoid
    // duplicate-class link warnings.
    let classpath = filter_stdlib(jar_classpath_from_lock(&lock)?);

    std::fs::create_dir_all(&target_dir)?;

    let spec = CompileSpec {
        sources,
        classpath,
        output: output_jar.clone(),
        include_runtime: true,
        jvm_target: manifest.package.jvm_target.clone(),
        module_name: Some(manifest.package.name.clone()),
        no_stdlib: false,
        no_reflect: false,
    };
    kotlinc::compile(&spec)?;

    let elapsed = start.elapsed();
    status::finished(format!(
        "`{}` profile target(s) in {:.2}s",
        profile,
        elapsed.as_secs_f64()
    ));
    eprintln!("        Output: {}", output_jar.display());
    Ok(())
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
