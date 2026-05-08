use anyhow::{bail, Result};
use std::env;
use std::fs;

use crate::manifest::{Manifest, Package, MANIFEST_FILE};

pub fn run(lib: bool) -> Result<()> {
    let cwd = env::current_dir()?;
    if cwd.join(MANIFEST_FILE).exists() {
        bail!("`{}` already exists in this directory", MANIFEST_FILE);
    }
    let name = cwd
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("kargo-package")
        .to_string();

    fs::create_dir_all(cwd.join("src/main/kotlin"))?;
    fs::create_dir_all(cwd.join("src/test/kotlin"))?;

    Manifest {
        package: Package {
            name: name.clone(),
            version: "0.1.0".into(),
            kotlin: "2.0.20".into(),
            jvm_target: Some("17".into()),
            edition: Some("2024".into()),
        },
        dependencies: Default::default(),
        dev_dependencies: Default::default(),
        repositories: Vec::new(),
    }
    .save(&cwd)?;

    let entry = if lib {
        (
            "src/main/kotlin/Lib.kt",
            "fun greet(name: String): String = \"Hello, $name!\"\n",
        )
    } else {
        (
            "src/main/kotlin/Main.kt",
            "fun main() {\n    println(\"Hello from kargo!\")\n}\n",
        )
    };
    if !cwd.join(entry.0).exists() {
        fs::write(cwd.join(entry.0), entry.1)?;
    }

    println!("✨ Initialized kargo package `{}`", name);
    Ok(())
}
