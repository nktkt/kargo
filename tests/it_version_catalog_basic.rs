//! Integration test: `kargo import` resolves Gradle version catalog refs
//! (`libs.foo.bar`) using a sibling `libs.versions.toml`. Pure file
//! transformation — no kotlinc, no network — runs by default.

use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

const LIBS_VERSIONS_TOML: &str = r#"[versions]
ktor = "2.3.12"

[libraries]
ktor-server-core = { module = "io.ktor:ktor-server-core", version.ref = "ktor" }
"#;

const BUILD_GRADLE_KTS: &str = r#"plugins { kotlin("jvm") version "2.0.20" }
dependencies {
  implementation(libs.ktor.server.core)
}
"#;

#[test]
fn version_catalog_sibling_libs_resolves() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    std::fs::write(root.join("libs.versions.toml"), LIBS_VERSIONS_TOML)
        .expect("write libs.versions.toml");
    std::fs::write(root.join("build.gradle.kts"), BUILD_GRADLE_KTS)
        .expect("write build.gradle.kts");

    let output = Command::new(BIN)
        .arg("import")
        .current_dir(root)
        .output()
        .expect("failed to invoke kargo binary");

    assert!(
        output.status.success(),
        "kargo import failed: status={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    let manifest_path = root.join("kargo.toml");
    assert!(manifest_path.is_file(), "kargo.toml not created");
    let manifest = std::fs::read_to_string(&manifest_path).expect("read kargo.toml");
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");

    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] table missing");
    assert_eq!(
        deps.get("io.ktor:ktor-server-core")
            .and_then(|v| v.as_str()),
        Some("2.3.12"),
        "expected ktor-server-core resolved from sibling catalog; manifest was:\n{manifest}",
    );
}
