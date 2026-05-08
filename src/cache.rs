use anyhow::{anyhow, Context, Result};
use std::path::{Path, PathBuf};

use crate::coord::Coord;

pub fn root() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("KARGO_HOME") {
        return Ok(PathBuf::from(custom));
    }
    let home = dirs::home_dir().ok_or_else(|| anyhow!("could not determine home directory"))?;
    Ok(home.join(".kargo"))
}

pub fn maven_dir() -> Result<PathBuf> {
    Ok(root()?.join("cache").join("maven"))
}

pub fn artifact_path(coord: &Coord, extension: &str, classifier: Option<&str>) -> Result<PathBuf> {
    let rel = coord.relative_path(extension, classifier);
    Ok(maven_dir()?.join(rel))
}

pub async fn ensure_dir(path: &Path) -> Result<()> {
    tokio::fs::create_dir_all(path)
        .await
        .with_context(|| format!("failed to create {}", path.display()))
}
