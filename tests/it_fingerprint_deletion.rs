//! Integration test for v0.3 fingerprint source-deletion detection.
//!
//! v0.2's incremental cache only re-hashed *existing* sources, so deleting a
//! .kt file did not invalidate the build. v0.3's fingerprint records the full
//! `source_files` list, so a shrunk list is itself a cache miss. This test
//! pins that behavior. `#[ignore]`d because it shells out to kotlinc + java.

use std::fs;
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
fn fingerprint_detects_source_deletion() {
    if !have_tool("kotlinc") || !have_tool("java") {
        eprintln!("skipping: kotlinc/java not on PATH");
        return;
    }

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

    // 2. Add a second source file alongside the generated Main.kt.
    let helper = proj.join("src/main/kotlin/Helper.kt");
    fs::write(&helper, "fun helper() {}\n").expect("write Helper.kt");

    // 3. First build — both files compile.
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

    // 4. Second build — must short-circuit as Fresh (sources unchanged).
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

    // 5. Delete Helper.kt — the fingerprint's source_files list shrinks.
    fs::remove_file(&helper).expect("remove Helper.kt");

    // 6. Third build — must recompile, NOT report Fresh.
    let out = kargo()
        .env("KARGO_HOME", kargo_home.path())
        .current_dir(&proj)
        .arg("build")
        .output()
        .expect("spawn kargo build #3");
    assert!(out.status.success(), "post-deletion kargo build failed");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !stderr.contains("Fresh"),
        "expected post-deletion build to recompile, not be Fresh; stderr=\n{stderr}"
    );
    assert!(
        stderr.contains("Compiling"),
        "expected post-deletion build to log Compiling; stderr=\n{stderr}"
    );
}
