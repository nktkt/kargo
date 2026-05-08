//! Integration test: verify the v0.4 CLI surface advertises the new flags.

use std::process::Command;

fn run(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_kargo"))
        .args(args)
        .output()
        .unwrap_or_else(|e| panic!("spawn kargo {args:?}: {e}"));
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn fmt_help_mentions_check() {
    let (ok, stdout, stderr) = run(&["fmt", "--help"]);
    assert!(ok, "kargo fmt --help failed\nstderr: {stderr}");
    assert!(
        stdout.contains("--check"),
        "fmt --help missing --check\n{stdout}"
    );
}

#[test]
fn check_help_mentions_warnings_as_errors() {
    let (ok, stdout, stderr) = run(&["check", "--help"]);
    assert!(ok, "kargo check --help failed\nstderr: {stderr}");
    assert!(
        stdout.contains("--warnings-as-errors") || stdout.contains("-W"),
        "check --help missing --warnings-as-errors / -W\n{stdout}"
    );
}

#[test]
fn root_help_lists_subcommands() {
    let (ok, stdout, stderr) = run(&["--help"]);
    assert!(ok, "kargo --help failed\nstderr: {stderr}");
    for needle in ["import", "fmt", "check"] {
        assert!(
            stdout.contains(needle),
            "kargo --help missing {needle}\n{stdout}"
        );
    }
}

#[test]
fn build_help_mentions_release_watch_force() {
    let (ok, stdout, stderr) = run(&["build", "--help"]);
    assert!(ok, "kargo build --help failed\nstderr: {stderr}");
    for needle in ["--release", "--watch", "--force"] {
        assert!(
            stdout.contains(needle),
            "build --help missing {needle}\n{stdout}"
        );
    }
}

#[test]
fn version_is_0_4_0() {
    let (ok, stdout, stderr) = run(&["--version"]);
    assert!(ok, "kargo --version failed\nstderr: {stderr}");
    assert!(
        stdout.trim() == "kargo 0.4.0",
        "expected `kargo 0.4.0`, got {stdout:?}"
    );
}
