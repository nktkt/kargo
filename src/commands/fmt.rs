use anyhow::{bail, Context, Result};
use std::env;
use std::process::Command;
use std::sync::Arc;

use crate::coord::Coord;
use crate::registry::Registry;
use crate::status;

const KTLINT_GROUP: &str = "com.pinterest.ktlint";
const KTLINT_ARTIFACT: &str = "ktlint-cli";
pub const DEFAULT_KTLINT_VERSION: &str = "1.5.0";

pub fn run(check: bool) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest_path = cwd.join("kargo.toml");
    if !manifest_path.exists() {
        bail!("not inside a kargo package (no kargo.toml)");
    }

    // Resolve ktlint JAR via Maven Central (cached at ~/.kargo/cache/maven/...).
    let coord = Coord::new(KTLINT_GROUP, KTLINT_ARTIFACT, DEFAULT_KTLINT_VERSION);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let jar_path = runtime.block_on(async {
        let reg = Arc::new(Registry::central()?);
        let (path, _sha) = reg.fetch_jar(&coord).await?;
        Ok::<std::path::PathBuf, anyhow::Error>(path)
    })?;

    let mut targets: Vec<&str> = Vec::new();
    for sub in ["src/main/kotlin", "src/test/kotlin"] {
        if cwd.join(sub).exists() {
            targets.push(sub);
        }
    }
    if targets.is_empty() {
        status::warn("no .kt sources to format");
        return Ok(());
    }

    let verb = if check { "Checking" } else { "Formatting" };
    status::line(
        verb,
        console::Color::Green,
        format!("via ktlint {DEFAULT_KTLINT_VERSION}"),
    );

    let mut cmd = Command::new("java");
    cmd.arg("-jar").arg(&jar_path);
    if !check {
        cmd.arg("--format");
    }
    for t in &targets {
        cmd.arg(t);
    }
    let status = cmd
        .status()
        .context("failed to invoke `java` — is a JDK installed and on PATH?")?;
    if !status.success() {
        if let Some(code) = status.code() {
            std::process::exit(code);
        }
        bail!("ktlint terminated by signal");
    }
    Ok(())
}
