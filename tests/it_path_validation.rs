//! Path-traversal coords like `../../etc:bad:1.0` must be rejected by
//! the time `install` composes a cache path. A bypass here would let
//! a malicious POM escape `~/.kargo/cache/maven/`.

use std::path::Path;
use std::process::Output;
use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run(cwd: &Path, kargo_home: &Path, args: &[&str]) -> Output {
    std::process::Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .env("KARGO_HOME", kargo_home)
        .output()
        .expect("failed to invoke kargo binary")
}

fn assert_ok(out: &Output, ctx: &str) {
    assert!(
        out.status.success(),
        "{ctx} failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
}

#[test]
fn install_rejects_path_traversal_coord() {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path();
    let home = root.join(".kargo");

    assert_ok(&run(root, &home, &["new", "app"]), "kargo new");
    let project = root.join("app");
    assert!(project.join("kargo.toml").is_file());

    // `kargo add` may accept the string verbatim; validation must fire
    // by `install` at the latest.
    let _ = run(&project, &home, &["add", "../../etc:bad:1.0"]);

    let install = run(&project, &home, &["install"]);
    assert!(
        !install.status.success(),
        "install should reject malicious coord\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&install.stdout),
        String::from_utf8_lossy(&install.stderr),
    );
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&install.stderr).to_lowercase(),
        String::from_utf8_lossy(&install.stdout).to_lowercase(),
    );
    let mentioned = ["path separator", "invalid", "forbidden", "`..`", "groupid"]
        .iter()
        .any(|n| combined.contains(n));
    assert!(
        mentioned,
        "expected validation message, got:\nstdout={}\nstderr={}",
        String::from_utf8_lossy(&install.stdout),
        String::from_utf8_lossy(&install.stderr),
    );
}

#[test]
fn add_accepts_legitimate_coord() {
    // Sanity: a normal coord must not be over-rejected. We deliberately
    // don't `install` — that needs Maven Central network access.
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path();
    let home = root.join(".kargo");
    assert_ok(&run(root, &home, &["new", "app"]), "kargo new");
    let project = root.join("app");
    let out = run(&project, &home, &["add", "com.example:my-lib:1.0"]);
    assert_ok(&out, "kargo add com.example:my-lib:1.0");
    let toml = std::fs::read_to_string(project.join("kargo.toml")).unwrap();
    assert!(toml.contains("\"com.example:my-lib\" = \"1.0\""), "{toml}");
}
