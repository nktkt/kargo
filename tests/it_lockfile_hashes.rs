//! Integration test: `kargo install` populates `sha256` fields in `kargo.lock`.
//!
//! Hits real Maven Central, so it is gated behind `#[ignore]`. Opt in with:
//!
//!     cargo test --test it_lockfile_hashes -- --ignored

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;
use toml::Value;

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

fn is_64_hex(s: &str) -> bool {
    s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit())
}

#[test]
#[ignore = "hits real Maven Central"]
fn install_populates_sha256_hashes() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // 1. Scaffold a fresh project, then install (auto-injects kotlin-stdlib 2.0.20).
    run_kargo(root, &["new", "app"]);
    let app = root.join("app");
    assert!(app.is_dir(), "kargo new should create the app directory");

    run_kargo(&app, &["install"]);

    // 2. Read kargo.lock and parse as TOML.
    let lock_path = app.join("kargo.lock");
    let lock_text = std::fs::read_to_string(&lock_path).expect("read kargo.lock");
    let parsed: Value = lock_text.parse().expect("parse kargo.lock as TOML");

    let packages = parsed
        .get("package")
        .and_then(Value::as_array)
        .expect("kargo.lock should have a [[package]] array");
    assert!(
        !packages.is_empty(),
        "kargo.lock should contain at least one [[package]] entry; got:\n{lock_text}"
    );

    // 3. At least one [[package]] entry has a sha256 of exactly 64 hex chars.
    let any_valid_sha256 = packages.iter().any(|pkg| {
        pkg.get("sha256")
            .and_then(Value::as_str)
            .is_some_and(is_64_hex)
    });
    assert!(
        any_valid_sha256,
        "expected at least one [[package]] entry with a 64-hex-char sha256; got:\n{lock_text}"
    );

    // 4. kotlin-stdlib 2.0.20's sha256 must match the verified-real value.
    const STDLIB_NAME: &str = "org.jetbrains.kotlin:kotlin-stdlib";
    const STDLIB_VERSION: &str = "2.0.20";
    const STDLIB_SHA256: &str = "fb169596659a518357c4b2c16f43dc75ab1c4980565ed4b4a317a050e5e39006";

    let stdlib = packages
        .iter()
        .find(|pkg| {
            pkg.get("name").and_then(Value::as_str) == Some(STDLIB_NAME)
                && pkg.get("version").and_then(Value::as_str) == Some(STDLIB_VERSION)
        })
        .unwrap_or_else(|| {
            panic!("expected [[package]] for {STDLIB_NAME} {STDLIB_VERSION} in:\n{lock_text}")
        });

    let stdlib_sha = stdlib
        .get("sha256")
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("{STDLIB_NAME} entry missing sha256 in:\n{lock_text}"));
    assert_eq!(
        stdlib_sha, STDLIB_SHA256,
        "{STDLIB_NAME} {STDLIB_VERSION} sha256 mismatch"
    );
}
