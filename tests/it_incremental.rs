//! Integration test for the incremental-rebuild "Fresh" short-circuit.
//!
//! Verifies that `kargo build` skips work when nothing has changed (the
//! `status::fresh(...)` path in `commands::build`) and re-compiles after a
//! source touch. Status output goes to *stderr* in kargo, so we assert on
//! stderr (kept under the same hood — we also scan combined output for
//! resilience).
//!
//! Network + toolchain heavy: requires `kotlinc` and `java` on PATH and runs
//! `kargo install` implicitly via `kargo build` (Maven Central). Ignored by
//! default; run with `cargo test --test it_incremental -- --ignored`.

use std::process::Command;
use std::thread;
use std::time::Duration;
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
#[ignore = "requires kotlinc + java + network for kargo install"]
fn build_is_fresh_on_second_run_and_recompiles_after_touch() {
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
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        combined.contains("Fresh"),
        "expected second build to be Fresh; got:\n{combined}"
    );

    // 4. Touch Main.kt. Sleep first so the new mtime is strictly greater
    //    than the JAR's mtime even on coarse-grained filesystems.
    thread::sleep(Duration::from_millis(1100));
    let main_kt = proj.join("src/main/kotlin/Main.kt");
    let body = std::fs::read_to_string(&main_kt).expect("read Main.kt");
    std::fs::write(&main_kt, body).expect("write Main.kt");

    // 5. Third build — must NOT be Fresh.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("build")
        .output()
        .expect("spawn kargo build #3");
    assert!(out.status.success(), "third kargo build failed");
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    assert!(
        !combined.contains("Fresh"),
        "expected third build to recompile, but saw Fresh:\n{combined}"
    );
}
