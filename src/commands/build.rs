use anyhow::Result;

pub fn run(release: bool) -> Result<()> {
    let profile = if release { "release" } else { "dev" };
    println!("🔨 build ({}): not yet implemented", profile);
    println!("   Planned: invoke kotlinc daemon with incremental compilation,");
    println!("   resolve classpath from .kargo/cache, emit to target/{}/", profile);
    Ok(())
}
