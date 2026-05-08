//! Integration test: `kargo build` produces a working JAR even when the
//! resolver puts kotlin-stdlib in the lockfile.
//!
//! Without classpath filtering, kotlinc would warn about duplicate classes
//! ("Pre-existing class ...") because `-include-runtime` already embeds
//! kotlin-stdlib. This test scaffolds a fresh project and runs `kargo build`
//! end-to-end, asserting kotlinc emits no such warnings and the JAR exists.
//!
//! Gated behind `#[ignore]` because it requires a working `kotlinc` on PATH
//! and live network access for the resolver/cache.
//!
//!     cargo test --test it_stdlib_filter -- --ignored

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run_kargo(cwd: &Path, kargo_home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(KARGO_BIN)
        .args(args)
        .current_dir(cwd)
        .env("KARGO_HOME", kargo_home)
        .output()
        .expect("failed to spawn kargo binary")
}

#[test]
#[ignore = "requires kotlinc + network"]
fn build_jar_has_no_duplicate_stdlib_warnings() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();
    let kargo_home = tmp.path().join(".kargo-home");
    std::fs::create_dir_all(&kargo_home).expect("create isolated KARGO_HOME");

    // 1. Scaffold a fresh project.
    let new_out = run_kargo(root, &kargo_home, &["new", "app"]);
    assert!(
        new_out.status.success(),
        "kargo new failed (status={})\nstdout:\n{}\nstderr:\n{}",
        new_out.status,
        String::from_utf8_lossy(&new_out.stdout),
        String::from_utf8_lossy(&new_out.stderr),
    );
    let app = root.join("app");
    assert!(app.is_dir(), "kargo new should create the app directory");

    // 2. Build from inside the project.
    let build_out = run_kargo(&app, &kargo_home, &["build"]);
    let stdout = String::from_utf8_lossy(&build_out.stdout);
    let stderr = String::from_utf8_lossy(&build_out.stderr);
    assert!(
        build_out.status.success(),
        "kargo build failed (status={})\nstdout:\n{stdout}\nstderr:\n{stderr}",
        build_out.status,
    );

    // 3. Neither stream should contain kotlinc's duplicate-stdlib complaints.
    let combined = format!("{stdout}\n{stderr}");
    let combined_lc = combined.to_lowercase();
    assert!(
        !combined_lc.contains("duplicate class"),
        "kargo build output mentions `duplicate class` — stdlib filter likely broken.\n\
         stdout:\n{stdout}\nstderr:\n{stderr}"
    );
    assert!(
        !combined_lc.contains("pre-existing class"),
        "kargo build output mentions `Pre-existing class` — stdlib filter likely broken.\n\
         stdout:\n{stdout}\nstderr:\n{stderr}"
    );

    // 4. The output JAR must exist at the expected path.
    let jar = app.join("target").join("dev").join("app.jar");
    assert!(
        jar.is_file(),
        "expected output JAR at {}; stdout:\n{stdout}\nstderr:\n{stderr}",
        jar.display(),
    );
}
