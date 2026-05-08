use anyhow::{bail, Context, Result};
use std::env;
use std::process::Command;
use std::sync::Arc;

use crate::coord::Coord;
use crate::registry::Registry;
use crate::status;

const DETEKT_GROUP: &str = "io.gitlab.arturbosch.detekt";
const DETEKT_ARTIFACT: &str = "detekt-cli";
pub const DEFAULT_DETEKT_VERSION: &str = "1.23.7";

pub fn run(warnings_as_errors: bool) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest_path = cwd.join("kargo.toml");
    if !manifest_path.exists() {
        bail!("not inside a kargo package (no kargo.toml)");
    }

    // Resolve detekt-cli — but it's distributed as a fat JAR with classifier "all".
    // The Maven coord at io.gitlab.arturbosch.detekt:detekt-cli ships a thin POM
    // referencing transitive deps; for a one-shot `java -jar` we want the "-all" jar.
    let coord = Coord::new(DETEKT_GROUP, DETEKT_ARTIFACT, DEFAULT_DETEKT_VERSION);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    let jar_path = runtime.block_on(async {
        let reg = Arc::new(Registry::central()?);
        // Try to fetch the "-all" classifier first (fat JAR with all deps),
        // fall back to the plain JAR if not available.
        match reg.fetch_jar_classified(&coord, Some("all")).await {
            Ok((p, _)) => Ok::<std::path::PathBuf, anyhow::Error>(p),
            Err(_) => {
                let (p, _) = reg.fetch_jar(&coord).await?;
                Ok(p)
            }
        }
    })?;

    let mut inputs: Vec<&str> = Vec::new();
    for sub in ["src/main/kotlin", "src/test/kotlin"] {
        if cwd.join(sub).exists() {
            inputs.push(sub);
        }
    }
    if inputs.is_empty() {
        status::warn("no .kt sources to check");
        return Ok(());
    }

    status::line(
        "Checking",
        console::Color::Green,
        format!("via detekt {DEFAULT_DETEKT_VERSION}"),
    );

    let mut cmd = Command::new("java");
    cmd.arg("-jar").arg(&jar_path);
    cmd.arg("--input").arg(inputs.join(","));
    if warnings_as_errors {
        cmd.arg("--build-upon-default-config");
        cmd.arg("--fail-fast");
    }
    let detekt_yml = cwd.join("detekt.yml");
    if detekt_yml.exists() {
        cmd.arg("--config").arg(&detekt_yml);
    }
    let status = cmd
        .status()
        .context("failed to invoke `java` — is a JDK installed and on PATH?")?;
    if !status.success() {
        if let Some(code) = status.code() {
            std::process::exit(code);
        }
        bail!("detekt terminated by signal");
    }
    Ok(())
}
