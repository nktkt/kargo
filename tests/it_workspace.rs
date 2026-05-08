//! Integration test for the v0.4 [workspace] feature.
//!
//! Verifies that a root `kargo.toml` declaring `[workspace] members = [...]`
//! causes `kargo build` (run from the workspace root) to recurse into each
//! member crate and produce its output JAR.
//!
//! Marked `#[ignore]` because it requires a working `kotlinc` on PATH,
//! network access (to resolve the Kotlin stdlib + dependencies), and the
//! v0.4 workspace implementation, none of which exist on the v0.3 main
//! branch.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(path, contents).expect("write file");
}

#[test]
#[ignore = "requires kotlinc + network + v0.4 workspace impl"]
fn workspace_build_recurses_into_each_member() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // Root workspace manifest — no [package], just [workspace].
    write(
        &root.join("kargo.toml"),
        r#"[workspace]
members = ["lib-a", "app"]
"#,
    );

    // Member 1: lib-a (library crate).
    write(
        &root.join("lib-a/kargo.toml"),
        r#"[package]
name = "lib-a"
version = "0.1.0"
kotlin = "2.0.20"
jvm_target = "17"
edition = "2024"

[lib]
"#,
    );
    write(
        &root.join("lib-a/src/main/kotlin/Lib.kt"),
        "fun lib() = \"from lib\"\n",
    );

    // Member 2: app (binary crate).
    write(
        &root.join("app/kargo.toml"),
        r#"[package]
name = "app"
version = "0.1.0"
kotlin = "2.0.20"
jvm_target = "17"
edition = "2024"
"#,
    );
    write(
        &root.join("app/src/main/kotlin/Main.kt"),
        "fun main() { println(\"from app\") }\n",
    );

    // Run `kargo build` from the workspace root.
    let output = Command::new(BIN)
        .arg("build")
        .current_dir(root)
        .output()
        .expect("failed to invoke kargo binary");

    assert!(
        output.status.success(),
        "`kargo build` failed: status={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    // Both member outputs must exist after a workspace build.
    let lib_jar = root.join("lib-a/target/dev/lib-a.jar");
    let app_jar = root.join("app/target/dev/app.jar");

    assert!(
        lib_jar.is_file(),
        "expected lib member output at {} after workspace build\nstdout={}\nstderr={}",
        lib_jar.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        app_jar.is_file(),
        "expected bin member output at {} after workspace build\nstdout={}\nstderr={}",
        app_jar.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}
