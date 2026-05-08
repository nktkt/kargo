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
    let rel = coord.relative_path(extension, classifier)?;
    Ok(maven_dir()?.join(rel))
}

pub async fn ensure_dir(path: &Path) -> Result<()> {
    tokio::fs::create_dir_all(path)
        .await
        .with_context(|| format!("failed to create {}", path.display()))
}

/// Acquire an exclusive advisory lock on `~/.kargo/cache/.install.lock`.
/// Multiple `kargo install` invocations against a shared cache serialise
/// here. Returns a guard that releases on drop.
pub fn install_lock() -> Result<fd_lock::RwLock<std::fs::File>> {
    let lock_dir = root()?.join("cache");
    std::fs::create_dir_all(&lock_dir)?;
    let lock_path = lock_dir.join(".install.lock");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .with_context(|| format!("opening {}", lock_path.display()))?;
    Ok(fd_lock::RwLock::new(file))
}

/// Atomic write: writes to a sibling temp file then renames into place.
/// Crash-safe within a single filesystem; concurrent writers race but each
/// final state is fully-formed.
pub async fn atomic_write(path: &Path, bytes: Vec<u8>) -> Result<()> {
    let path = path.to_path_buf();
    tokio::task::spawn_blocking(move || -> Result<()> {
        let dir = path
            .parent()
            .ok_or_else(|| anyhow!("path has no parent: {}", path.display()))?;
        std::fs::create_dir_all(dir)?;
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        std::io::Write::write_all(&mut tmp, &bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist(&path)
            .map_err(|e| anyhow!("failed to persist {}: {}", path.display(), e.error))?;
        Ok(())
    })
    .await??;
    Ok(())
}
