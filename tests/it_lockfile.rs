//! Integration test for `kargo install` lockfile invariants.
//!
//! This test exercises the full pipeline (`kargo new` -> `kargo add` ->
//! `kargo install`) against a real Maven Central registry, so it performs
//! live HTTP requests. It is gated behind `#[ignore]` to keep the default
//! `cargo test` run hermetic and fast — opt in with:
//!
//!     cargo test --test it_lockfile -- --ignored

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run_kargo(cwd: &Path, args: &[&str]) {
    let output = Command::new(KARGO_BIN)
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("failed to spawn kargo binary");
    assert!(
        output.status.success(),
        "kargo {:?} failed (status={})\nstdout:\n{}\nstderr:\n{}",
        args,
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
#[ignore = "hits real Maven Central over the network; run with --ignored"]
fn install_creates_deterministic_lockfile() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // 1. Scaffold a fresh project, add a dep, and install.
    run_kargo(root, &["new", "app"]);
    let app = root.join("app");
    assert!(app.is_dir(), "kargo new should create the app directory");

    run_kargo(&app, &["add", "org.jetbrains:annotations:13.0"]);
    run_kargo(&app, &["install"]);

    // 2. The lockfile must exist after `install`.
    let lock_path = app.join("kargo.lock");
    assert!(
        lock_path.is_file(),
        "kargo.lock should exist at {}",
        lock_path.display()
    );

    let lock_text = std::fs::read_to_string(&lock_path).expect("read kargo.lock");

    // 3. The first non-comment line must be `version = 1`.
    let first_meaningful = lock_text
        .lines()
        .find(|l| !l.trim().is_empty() && !l.trim_start().starts_with('#'))
        .expect("lockfile must have a non-comment line");
    assert_eq!(
        first_meaningful.trim(),
        "version = 1",
        "lockfile should start with `version = 1`; got:\n{lock_text}"
    );

    // 4. There must be a [[package]] table for org.jetbrains:annotations 13.0.
    //    Walk the file line-by-line so we can correlate name + version within
    //    the same package table without parsing TOML.
    let mut found_annotations = false;
    let mut in_package = false;
    let mut current_name: Option<String> = None;
    let mut current_version: Option<String> = None;
    for line in lock_text.lines() {
        let trimmed = line.trim();
        if trimmed == "[[package]]" {
            if current_name.as_deref() == Some("org.jetbrains:annotations")
                && current_version.as_deref() == Some("13.0")
            {
                found_annotations = true;
            }
            in_package = true;
            current_name = None;
            current_version = None;
        } else if trimmed.starts_with('[') {
            in_package = false;
        } else if in_package {
            if let Some(rest) = trimmed.strip_prefix("name = ") {
                current_name = Some(rest.trim_matches('"').to_string());
            } else if let Some(rest) = trimmed.strip_prefix("version = ") {
                current_version = Some(rest.trim_matches('"').to_string());
            }
        }
    }
    // Catch the final package table (no trailing section header).
    if current_name.as_deref() == Some("org.jetbrains:annotations")
        && current_version.as_deref() == Some("13.0")
    {
        found_annotations = true;
    }
    assert!(
        found_annotations,
        "lockfile should contain [[package]] for org.jetbrains:annotations 13.0; got:\n{lock_text}"
    );

    // 5. Determinism: re-running install should produce a byte-identical lockfile.
    let before = std::fs::read(&lock_path).expect("read lockfile before re-install");
    run_kargo(&app, &["install"]);
    let after = std::fs::read(&lock_path).expect("read lockfile after re-install");
    assert_eq!(
        before, after,
        "kargo.lock must be byte-identical across repeated `kargo install` runs"
    );
}
