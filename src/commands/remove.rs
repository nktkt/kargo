use anyhow::{Context, Result};
use std::env;

use crate::manifest::Manifest;

pub fn run(coord: &str) -> Result<()> {
    let cwd = env::current_dir()?;
    let mut manifest = Manifest::load(&cwd).context("not inside a kargo package")?;
    let removed = manifest.dependencies.remove(coord).is_some()
        || manifest.dev_dependencies.remove(coord).is_some();
    manifest.save(&cwd)?;
    if removed {
        println!("🗑  removed {}", coord);
    } else {
        println!("(no such dependency: {})", coord);
    }
    Ok(())
}
