//! Integration test for `kargo build --force` (kargo v0.3).
//!
//! Verifies that `--force` (and short `-f`) bypasses the incremental "Fresh"
//! short-circuit in `commands::build`, forcing a recompile even when sources
//! are unchanged. NOTE: `--force` does not yet exist — this test will fail at
//! runtime until v0.3 lands the flag. `#[ignore]`d so it builds today.

use std::process::Command;
use tempfile::tempdir;

fn kargo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kargo"))
}

fn have_tool(name: &str) -> bool {
    Command::new(name)
        .arg("-version")
        .output()
        .map(|o| o.status.success() || !o.stderr.is_empty() || !o.stdout.is_empty())
        .unwrap_or(false)
}

#[test]
#[ignore = "requires kotlinc + java + network"]
fn force_flag_skips_fresh_short_circuit() {
    if !have_tool("kotlinc") || !have_tool("java") {
        eprintln!("skipping: kotlinc/java not on PATH");
        return;
    }

    // Isolate kargo's cache from the user's real ~/.kargo.
    let kargo_home = tempdir().expect("kargo_home tempdir");
    let work = tempdir().expect("work tempdir");

    // 1. kargo new app
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(work.path())
        .args(["new", "app"])
        .output()
        .expect("spawn kargo new");
    assert!(
        out.status.success(),
        "kargo new failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let proj = work.path().join("app");

    // 2. First build — populates target/.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("build")
        .output()
        .expect("spawn kargo build #1");
    assert!(
        out.status.success(),
        "first kargo build failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    // 3. Second build — must short-circuit as Fresh.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("build")
        .output()
        .expect("spawn kargo build #2");
    assert!(out.status.success(), "second kargo build failed");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Fresh"),
        "expected second build to be Fresh; stderr=\n{stderr}"
    );

    // 4. `kargo build --force` — must recompile even though sources unchanged.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .args(["build", "--force"])
        .output()
        .expect("spawn kargo build --force");
    assert!(out.status.success(), "kargo build --force failed");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Compiling") && !stderr.contains("Fresh"),
        "expected --force to recompile (Compiling, not Fresh); stderr=\n{stderr}"
    );

    // 5. `kargo build -f` (short form) — same expectation.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .args(["build", "-f"])
        .output()
        .expect("spawn kargo build -f");
    assert!(out.status.success(), "kargo build -f failed");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("Compiling") && !stderr.contains("Fresh"),
        "expected -f to recompile (Compiling, not Fresh); stderr=\n{stderr}"
    );
}
