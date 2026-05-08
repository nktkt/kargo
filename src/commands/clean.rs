use anyhow::Result;
use std::env;
use std::fs;
use std::path::Path;

pub fn run() -> Result<()> {
    let cwd = env::current_dir()?;
    for sub in ["target", ".kargo"] {
        let p: &Path = &cwd.join(sub);
        if p.exists() {
            fs::remove_dir_all(p)?;
            println!("🧹 removed {}", p.display());
        }
    }
    Ok(())
}
