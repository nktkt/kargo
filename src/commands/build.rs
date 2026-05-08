use anyhow::{Context, Result};
use std::env;
use std::path::PathBuf;
use std::time::Instant;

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

    let start = Instant::now();
    let profile = if release { "release" } else { "dev" };
    status::compiling(format!(
        "{} v{} ({})",
        manifest.package.name,
        manifest.package.version,
        cwd.display()
    ));

    let sources = kotlinc::collect_kt_sources(&cwd.join("src/main/kotlin"))?;
    if sources.is_empty() {
        anyhow::bail!("no .kt sources found in src/main/kotlin");
    }

    let classpath = jar_classpath_from_lock(&lock)?;

    let target_dir = cwd.join("target").join(profile);
    std::fs::create_dir_all(&target_dir)?;
    let output_jar = target_dir.join(format!("{}.jar", manifest.package.name));

    let spec = CompileSpec {
        sources,
        classpath,
        output: output_jar.clone(),
        // -include-runtime makes the JAR self-contained (Cargo-like default for v0.1).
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

pub(crate) fn ensure_lock(cwd: &std::path::Path) -> Result<Lockfile> {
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
    Ok(paths)
}
