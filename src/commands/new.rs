use anyhow::{bail, Result};
use std::fs;
use std::path::Path;

use crate::manifest::{Manifest, Package};

pub fn run(name: &str, lib: bool) -> Result<()> {
    let dir = Path::new(name);
    if dir.exists() {
        bail!("destination `{}` already exists", dir.display());
    }
    fs::create_dir_all(dir.join("src/main/kotlin"))?;
    fs::create_dir_all(dir.join("src/test/kotlin"))?;

    let manifest = Manifest {
        package: Package {
            name: name.to_string(),
            version: "0.1.0".into(),
            kotlin: "2.0.20".into(),
            jvm_target: Some("17".into()),
            edition: Some("2024".into()),
        },
        dependencies: Default::default(),
        dev_dependencies: Default::default(),
        repositories: Vec::new(),
    };
    manifest.save(dir)?;

    if lib {
        fs::write(
            dir.join("src/main/kotlin/Lib.kt"),
            "fun greet(name: String): String = \"Hello, $name!\"\n",
        )?;
    } else {
        fs::write(
            dir.join("src/main/kotlin/Main.kt"),
            "fun main() {\n    println(\"Hello from kargo!\")\n}\n",
        )?;
    }
    fs::write(dir.join(".gitignore"), "/target\n/.kargo\n")?;

    println!(
        "✨ Created {} project `{}`",
        if lib { "library" } else { "binary" },
        name
    );
    Ok(())
}
