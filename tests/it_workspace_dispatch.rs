//! Integration test for v0.4 `[workspace]` dispatch on `kargo install`.
//!
//! Verifies that running `kargo install` from a workspace root (a `kargo.toml`
//! containing `[workspace]` and no `[package]`) recurses into each member and
//! runs `install` independently in each — observable via the per-member
//! `kargo.lock` files that appear after a successful run.
//!
//! Marked `#[ignore]` because `kargo install` resolves dependencies against a
//! live registry and therefore requires network access.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(path, contents).expect("write file");
}

#[test]
#[ignore = "requires network"]
fn workspace_install_recurses_into_each_member() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // Isolated KARGO_HOME so the test does not touch the user's cache.
    let kargo_home = root.join("kargo-home");
    std::fs::create_dir_all(&kargo_home).expect("mkdir KARGO_HOME");

    // Root workspace manifest — no [package], just [workspace].
    write(
        &root.join("kargo.toml"),
        r#"[workspace]
members = ["lib-a", "lib-b"]
"#,
    );

    // Member 1: lib-a — fully formed [package] with empty deps.
    write(
        &root.join("lib-a/kargo.toml"),
        r#"[package]
name = "lib-a"
version = "0.1.0"
kotlin = "2.0.20"
jvm_target = "17"
edition = "2024"

[lib]

[dependencies]
"#,
    );

    // Member 2: lib-b — fully formed [package] with empty deps.
    write(
        &root.join("lib-b/kargo.toml"),
        r#"[package]
name = "lib-b"
version = "0.1.0"
kotlin = "2.0.20"
jvm_target = "17"
edition = "2024"

[lib]

[dependencies]
"#,
    );

    // Run `kargo install` from the workspace root.
    let output = Command::new(KARGO_BIN)
        .arg("install")
        .current_dir(root)
        .env("KARGO_HOME", &kargo_home)
        .output()
        .expect("failed to invoke kargo binary");

    assert!(
        output.status.success(),
        "`kargo install` failed: status={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );

    // Each member must have produced its own kargo.lock — the only way that
    // happens is if `install` ran independently inside each member directory.
    let lock_a = root.join("lib-a/kargo.lock");
    let lock_b = root.join("lib-b/kargo.lock");

    assert!(
        lock_a.is_file(),
        "expected lib-a/kargo.lock at {} after workspace install\nstdout={}\nstderr={}",
        lock_a.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        lock_b.is_file(),
        "expected lib-b/kargo.lock at {} after workspace install\nstdout={}\nstderr={}",
        lock_b.display(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}
