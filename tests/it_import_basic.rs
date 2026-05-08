//! Basic integration test for `kargo import` (v0.3).
//! Pure file transformation — no kotlinc, no network — runs by default.

use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

const GRADLE_SRC: &str = r#"plugins { kotlin("jvm") version "2.0.20" }
dependencies {
  implementation("io.ktor:ktor-server-core:2.3.12")
  testImplementation("org.junit.jupiter:junit-jupiter:5.10.2")
}
"#;

fn write_gradle(dir: &std::path::Path) {
    std::fs::write(dir.join("build.gradle.kts"), GRADLE_SRC).expect("write build.gradle.kts");
}

fn run_import(cwd: &std::path::Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .arg("import")
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("failed to invoke kargo binary")
}

#[test]
fn import_produces_expected_manifest() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    write_gradle(root);

    let out = run_import(root, &[]);
    assert!(
        out.status.success(),
        "kargo import failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    let manifest_path = root.join("kargo.toml");
    assert!(manifest_path.is_file(), "kargo.toml not created");
    let manifest = std::fs::read_to_string(&manifest_path).expect("read kargo.toml");
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");

    let kotlin = parsed
        .get("package")
        .and_then(|v| v.as_table())
        .and_then(|t| t.get("kotlin"))
        .and_then(|v| v.as_str())
        .expect("[package].kotlin missing");
    assert_eq!(kotlin, "2.0.20", "manifest was:\n{manifest}");

    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] table missing");
    assert_eq!(
        deps.get("io.ktor:ktor-server-core")
            .and_then(|v| v.as_str()),
        Some("2.3.12"),
        "manifest was:\n{manifest}",
    );

    let dev = parsed
        .get("dev-dependencies")
        .and_then(|v| v.as_table())
        .expect("[dev-dependencies] table missing");
    assert_eq!(
        dev.get("org.junit.jupiter:junit-jupiter")
            .and_then(|v| v.as_str()),
        Some("5.10.2"),
        "manifest was:\n{manifest}",
    );
}

#[test]
fn import_without_force_fails_when_manifest_exists() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    write_gradle(root);

    let first = run_import(root, &[]);
    assert!(first.status.success(), "first import should succeed");

    let second = run_import(root, &[]);
    assert!(
        !second.status.success(),
        "second import without --force should fail; stdout={} stderr={}",
        String::from_utf8_lossy(&second.stdout),
        String::from_utf8_lossy(&second.stderr),
    );
}

#[test]
fn import_with_force_overwrites_existing_manifest() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    write_gradle(root);

    let first = run_import(root, &[]);
    assert!(first.status.success(), "first import should succeed");

    let forced = run_import(root, &["--force"]);
    assert!(
        forced.status.success(),
        "kargo import --force failed: status={:?}\nstdout={}\nstderr={}",
        forced.status.code(),
        String::from_utf8_lossy(&forced.stdout),
        String::from_utf8_lossy(&forced.stderr),
    );
}
