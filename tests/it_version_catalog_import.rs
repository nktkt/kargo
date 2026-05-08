//! Integration test: `kargo import` should resolve `libs.foo.bar` references
//! in build.gradle.kts using a sibling `gradle/libs.versions.toml` catalog.
//!
//! This is a pure file-transformation test (no kotlinc, no network), but it
//! requires v0.4 version-catalog support — `#[ignore]` until that ships.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

const LIBS_VERSIONS_TOML: &str = r#"[versions]
ktor = "2.3.12"
junit = "5.10.2"
logback = "1.4.14"

[libraries]
ktor-server-core = { module = "io.ktor:ktor-server-core", version.ref = "ktor" }
ktor-server-netty = { module = "io.ktor:ktor-server-netty", version.ref = "ktor" }
junit-jupiter = { group = "org.junit.jupiter", name = "junit-jupiter", version.ref = "junit" }
logback-classic = { module = "ch.qos.logback:logback-classic", version.ref = "logback" }
"#;

const BUILD_GRADLE_KTS: &str = r#"plugins { kotlin("jvm") version "2.0.20" }
dependencies {
  implementation(libs.ktor.server.core)
  implementation(libs.ktor.server.netty)
  implementation(libs.logback.classic)
  testImplementation(libs.junit.jupiter)
}
"#;

fn write_fixture(root: &Path) {
    let gradle_dir = root.join("gradle");
    std::fs::create_dir_all(&gradle_dir).expect("mkdir gradle/");
    std::fs::write(gradle_dir.join("libs.versions.toml"), LIBS_VERSIONS_TOML)
        .expect("write libs.versions.toml");
    std::fs::write(root.join("build.gradle.kts"), BUILD_GRADLE_KTS)
        .expect("write build.gradle.kts");
}

#[test]
#[ignore = "requires v0.4 version catalog support"]
fn version_catalog_references_resolve() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    write_fixture(root);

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
        "expected ktor-server-core resolved from catalog; manifest was:\n{manifest}",
    );

    let dev = parsed
        .get("dev-dependencies")
        .and_then(|v| v.as_table())
        .expect("[dev-dependencies] table missing");
    assert_eq!(
        dev.get("org.junit.jupiter:junit-jupiter")
            .and_then(|v| v.as_str()),
        Some("5.10.2"),
        "expected junit-jupiter resolved from catalog; manifest was:\n{manifest}",
    );
}
