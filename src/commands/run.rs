use anyhow::{bail, Context, Result};
use std::env;
use std::process::Command;

use crate::manifest::Manifest;
use crate::status;

pub fn run(args: &[String]) -> Result<()> {
    let cwd = env::current_dir()?;
    let manifest = Manifest::load(&cwd).context("not inside a kargo package")?;

    super::build::run(false)?;

    let jar = cwd
        .join("target")
        .join("dev")
        .join(format!("{}.jar", manifest.package.name));
    if !jar.exists() {
        bail!("expected JAR not found: {}", jar.display());
    }

    status::running(format!("`java -jar {}`", jar.display()));
    let mut cmd = Command::new("java");
    cmd.arg("-jar").arg(&jar);
    for a in args {
        cmd.arg(a);
    }
    let status = cmd
        .status()
        .with_context(|| "failed to invoke `java` — is a JDK installed and on PATH?")?;
    if !status.success() {
        if let Some(code) = status.code() {
            std::process::exit(code);
        }
        bail!("program terminated by signal");
    }
    Ok(())
}
