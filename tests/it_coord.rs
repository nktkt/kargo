//! CLI integration tests for the kargo binary.
//!
//! kargo is a binary-only crate, so internals (e.g. `kargo::coord`) are not
//! reachable from integration tests. We exercise the public surface — the CLI —
//! by spawning the compiled binary and asserting on its output.

use std::process::Command;
use tempfile::tempdir;

fn kargo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kargo"))
}

#[test]
fn version_prints_kargo() {
    let out = kargo().arg("--version").output().expect("spawn kargo");
    assert!(out.status.success(), "kargo --version exited non-zero");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("kargo"),
        "expected version output to mention `kargo`, got: {stdout}"
    );
}

#[test]
fn help_lists_core_subcommands() {
    let out = kargo().arg("--help").output().expect("spawn kargo");
    assert!(out.status.success(), "kargo --help exited non-zero");
    let stdout = String::from_utf8_lossy(&out.stdout);
    for sub in ["new", "build", "run", "add", "install"] {
        assert!(
            stdout.contains(sub),
            "expected --help to mention `{sub}`; got:\n{stdout}"
        );
    }
}

#[test]
fn new_creates_project_structure() {
    let tmp = tempdir().expect("tempdir");
    let out = kargo()
        .current_dir(tmp.path())
        .args(["new", "foo"])
        .output()
        .expect("spawn kargo new");
    assert!(
        out.status.success(),
        "kargo new failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    let proj = tmp.path().join("foo");
    assert!(proj.is_dir(), "project directory not created");
    assert!(proj.join("kargo.toml").is_file(), "kargo.toml missing");
    assert!(
        proj.join("src/main/kotlin").is_dir(),
        "src/main/kotlin missing"
    );
    assert!(
        proj.join("src/test/kotlin").is_dir(),
        "src/test/kotlin missing"
    );
    assert!(
        proj.join("src/main/kotlin/Main.kt").is_file(),
        "Main.kt missing"
    );
    assert!(proj.join(".gitignore").is_file(), ".gitignore missing");
}

#[test]
fn new_into_existing_directory_fails() {
    let tmp = tempdir().expect("tempdir");
    std::fs::create_dir(tmp.path().join("bar")).expect("precreate bar");

    let out = kargo()
        .current_dir(tmp.path())
        .args(["new", "bar"])
        .output()
        .expect("spawn kargo new");
    assert!(
        !out.status.success(),
        "expected failure when target dir exists, but command succeeded"
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("already exists"),
        "expected error mentioning `already exists`; got: {stderr}"
    );
}
