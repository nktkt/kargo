use anyhow::{bail, Context, Result};
use std::env;
use std::process::Command;
use std::time::Instant;

use crate::cache;
use crate::coord::Coord;
use crate::kotlinc::{self, CompileSpec};
use crate::manifest::Manifest;
use crate::status;

fn regex_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(
            c,
            '.' | '*' | '+' | '?' | '(' | ')' | '[' | ']' | '{' | '}' | '|' | '^' | '$' | '\\'
        ) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

const JUNIT_RUNNER: (&str, &str, &str) = (
    "org.junit.platform",
    "junit-platform-console-standalone",
    "1.10.2",
);

pub fn run(filter: Option<&str>) -> Result<()> {
    run_filtered(filter, &[], &[], &[])
}

pub fn run_filtered(
    pattern: Option<&str>,
    tags: &[String],
    exclude_tags: &[String],
    methods: &[String],
) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest = Manifest::load(&cwd).context("not inside a kargo package")?;
    let lock = super::build::ensure_lock(&cwd)?;

    let start = Instant::now();
    status::compiling(format!(
        "{} v{} (test)",
        manifest.package.name, manifest.package.version
    ));

    let main_sources = kotlinc::collect_kt_sources(&cwd.join("src/main/kotlin"))?;
    let test_sources = kotlinc::collect_kt_sources(&cwd.join("src/test/kotlin"))?;
    if test_sources.is_empty() {
        status::warn("no .kt sources in src/test/kotlin — nothing to test");
        return Ok(());
    }

    let mut classpath = super::build::jar_classpath_from_lock(&lock)?;

    let target = cwd.join("target").join("test");
    std::fs::create_dir_all(&target)?;
    let main_classes = target.join("main");
    let test_classes = target.join("test");

    if !main_sources.is_empty() {
        kotlinc::compile(&CompileSpec {
            sources: main_sources,
            classpath: classpath.clone(),
            output: main_classes.clone(),
            include_runtime: false,
            jvm_target: manifest.package.jvm_target.clone(),
            module_name: Some(manifest.package.name.clone()),
            no_stdlib: false,
            no_reflect: false,
        })?;
        classpath.push(main_classes.clone());
    }

    kotlinc::compile(&CompileSpec {
        sources: test_sources,
        classpath: classpath.clone(),
        output: test_classes.clone(),
        include_runtime: false,
        jvm_target: manifest.package.jvm_target.clone(),
        module_name: Some(format!("{}-test", manifest.package.name)),
        no_stdlib: false,
        no_reflect: false,
    })?;
    classpath.push(test_classes.clone());

    // Ensure JUnit console launcher is available.
    let junit_coord = Coord::new(JUNIT_RUNNER.0, JUNIT_RUNNER.1, JUNIT_RUNNER.2);
    let junit_jar = cache::artifact_path(&junit_coord, "jar", None)?;
    if !junit_jar.exists() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()?;
        runtime.block_on(async {
            let reg = std::sync::Arc::new(crate::registry::Registry::central()?);
            reg.fetch_jar(&junit_coord).await?;
            Ok::<(), anyhow::Error>(())
        })?;
    }

    let elapsed = start.elapsed();
    status::finished(format!("test compile in {:.2}s", elapsed.as_secs_f64()));
    status::running("JUnit Platform Console Launcher");

    let mut cmd = Command::new("java");
    cmd.arg("-jar").arg(&junit_jar);
    cmd.arg(format!(
        "--class-path={}",
        kotlinc::join_classpath(&classpath)
    ));
    cmd.arg("--details=tree");
    // Build filters: positional pattern → --include-classname=.*<escaped>.*
    if let Some(p) = pattern {
        let escaped = regex_escape(p);
        cmd.arg(format!("--include-classname=.*{escaped}.*"));
    }
    for t in tags {
        cmd.arg(format!("--include-tag={t}"));
    }
    for t in exclude_tags {
        cmd.arg(format!("--exclude-tag={t}"));
    }
    for m in methods {
        cmd.arg(format!("--select-method={m}"));
    }
    // If no explicit selector, fall back to whole-classpath scan.
    if methods.is_empty() {
        cmd.arg("--scan-class-path");
    }
    let status = cmd
        .status()
        .context("failed to invoke `java` — is a JDK installed?")?;
    if !status.success() {
        bail!("tests failed (exit {})", status);
    }
    Ok(())
}
