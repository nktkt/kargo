use anyhow::{bail, Context, Result};
use std::env;

use crate::manifest::Manifest;

pub fn run(coord: &str, dev: bool) -> Result<()> {
    let parts: Vec<&str> = coord.split(':').collect();
    if parts.len() != 3 {
        bail!(
            "expected coordinate in form `group:artifact:version`, got `{}`",
            coord
        );
    }
    let key = format!("{}:{}", parts[0], parts[1]);
    let version = parts[2].to_string();

    let cwd = env::current_dir()?;
    let mut manifest = Manifest::load(&cwd).context("not inside a kargo package")?;
    if dev {
        manifest
            .dev_dependencies
            .insert(key.clone(), version.clone());
    } else {
        manifest.dependencies.insert(key.clone(), version.clone());
    }
    manifest.save(&cwd)?;
    println!(
        "📦 added {} {} = \"{}\"",
        if dev { "dev-dependency" } else { "dependency" },
        key,
        version
    );
    Ok(())
}
