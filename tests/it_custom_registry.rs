//! Integration test for `kargo install` with a custom `[[repositories]]`
//! entry whose auth resolves from an env var.
//!
//! Verifies that when `KARGO_FAKE_TOKEN` is unset, install fails with a clear
//! "missing env var" error rather than a generic HTTP/DNS error (which would
//! mean we hit the network before validating credentials).
//!
//! Gated behind `#[ignore]` because it requires the v0.3 custom-registry impl.
//!
//!     cargo test --test it_custom_registry -- --ignored

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run_kargo(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(KARGO_BIN)
        .args(args)
        .current_dir(cwd)
        .env_remove("KARGO_FAKE_TOKEN")
        .output()
        .expect("failed to spawn kargo binary")
}

#[test]
#[ignore = "requires v0.3 custom registry impl"]
fn install_fails_clearly_when_auth_env_var_missing() {
    let tmp = TempDir::new().expect("create tempdir");
    let project = tmp.path().join("app");
    std::fs::create_dir_all(project.join("src/main/kotlin")).expect("mkdir project");

    let manifest = r#"
[package]
name = "app"
version = "0.1.0"

[[repositories]]
name = "fake-internal"
url  = "https://example.invalid/maven"
auth = "env:KARGO_FAKE_TOKEN"

[dependencies]
"com.example.internal:widget" = { version = "1.0.0", repository = "fake-internal" }
"#;
    std::fs::write(project.join("kargo.toml"), manifest).expect("write kargo.toml");

    let out = run_kargo(&project, &["install"]);
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let lower = combined.to_lowercase();

    assert!(
        !out.status.success(),
        "install should fail when auth env var is missing; output:\n{combined}",
    );
    assert!(
        lower.contains("kargo_fake_token"),
        "error should name the missing env var `KARGO_FAKE_TOKEN`; got:\n{combined}",
    );
    assert!(
        lower.contains("env")
            && (lower.contains("missing") || lower.contains("not set") || lower.contains("unset")),
        "error should describe the env var as missing/unset; got:\n{combined}",
    );
    let looks_like_http = lower.contains("dns")
        || lower.contains("connection refused")
        || lower.contains("timed out")
        || lower.contains("status code")
        || lower.contains("tls handshake");
    assert!(
        !looks_like_http,
        "error should fail before hitting the network; got:\n{combined}",
    );
}
