//! Integration test for `kargo import <build.gradle.kts>` (v0.3 feature).
//! No network, no kotlinc — pure file transformation. Marked `#[ignore]`
//! until v0.3 lands; run with `cargo test -- --ignored`.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");
const FIXTURE_PATH: &str = "tests/fixtures/gradle/simple-jvm-app.gradle.kts";

// Inline fallback if the on-disk fixture is missing — keeps the test self-contained.
const INLINE_FIXTURE: &str = r#"plugins {
    kotlin("jvm") version "2.0.20"
    application
}

dependencies {
    implementation("io.ktor:ktor-server-core:2.3.12")
    testImplementation("org.junit.jupiter:junit-jupiter:5.10.2")
}
"#;

fn load_fixture() -> String {
    let p = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE_PATH);
    std::fs::read_to_string(&p).unwrap_or_else(|_| INLINE_FIXTURE.to_string())
}

#[test]
#[ignore = "requires kargo import (v0.3 feature)"]
fn kargo_import_produces_expected_manifest() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // 1. Stage build.gradle.kts in the tempdir.
    let gradle_src = load_fixture();
    let gradle_path = root.join("build.gradle.kts");
    std::fs::write(&gradle_path, gradle_src).expect("write build.gradle.kts");

    // 2. Run `kargo import build.gradle.kts`.
    let output = Command::new(BIN)
        .args(["import", "build.gradle.kts"])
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

    // 3. kargo.toml must exist and parse as TOML.
    let manifest_path = root.join("kargo.toml");
    assert!(manifest_path.is_file(), "kargo.toml not created");
    let manifest = std::fs::read_to_string(&manifest_path).expect("read kargo.toml");
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");

    // 4. [dependencies] entry.
    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] table missing");
    assert_eq!(
        deps.get("io.ktor:ktor-server-core")
            .and_then(|v| v.as_str()),
        Some("2.3.12"),
        "missing expected dep; manifest was:\n{manifest}",
    );

    // 5. [dev-dependencies] entry.
    let dev = parsed
        .get("dev-dependencies")
        .and_then(|v| v.as_table())
        .expect("[dev-dependencies] table missing");
    assert_eq!(
        dev.get("org.junit.jupiter:junit-jupiter")
            .and_then(|v| v.as_str()),
        Some("5.10.2"),
        "missing expected dev-dep; manifest was:\n{manifest}",
    );

    // 6. [package].kotlin must come from the plugins block.
    let kotlin = parsed
        .get("package")
        .and_then(|v| v.as_table())
        .and_then(|t| t.get("kotlin"))
        .and_then(|v| v.as_str())
        .expect("[package].kotlin missing");
    assert_eq!(kotlin, "2.0.20", "manifest was:\n{manifest}");
}
