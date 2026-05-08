//! Skeletal integration test for `kargo build --watch`.
//!
//! This is a best-effort smoke test that:
//!   1. Creates a fresh kargo project in a temp dir.
//!   2. Spawns `kargo build --watch` with piped stdout/stderr.
//!   3. Waits for the initial "Compiling" line on stderr.
//!   4. Modifies a source file and watches for a *second* "Compiling" line.
//!   5. Kills the watcher process.
//!
//! Marked `#[ignore]` because it requires a working `kotlinc` on PATH and
//! network access (Maven Central) for the initial dependency resolve.
//!
//! Caveats:
//!   - Timing is fragile: the debouncer sleeps ~300ms, kotlinc startup is slow,
//!     and CI machines vary wildly. The 30s overall budget is generous but
//!     not bulletproof.
//!   - We read stderr on a background thread into a shared `Vec<String>`.
//!     If the child writes faster than we drain, the OS pipe buffer (~64 KiB)
//!     could in principle fill — fine for this test's volume.
//!   - On Windows, `Child::kill` is the only signaling mechanism; on Unix we
//!     also use `kill` (SIGKILL) since we don't link `nix` here. SIGTERM via
//!     `libc::kill` would be cleaner but adds a dep just for this skeleton.
//!   - The test does NOT verify the build *succeeded* — only that the watcher
//!     reacted to the file change with a fresh compile attempt.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tempfile::TempDir;

fn kargo() -> Command {
    Command::new(env!("CARGO_BIN_EXE_kargo"))
}

/// Spawn a thread that reads `stderr` line-by-line into the returned shared vec.
fn drain_stderr(child: &mut Child) -> Arc<Mutex<Vec<String>>> {
    let stderr = child.stderr.take().expect("piped stderr");
    let lines: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
    let lines_for_thread = Arc::clone(&lines);
    thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines().map_while(Result::ok) {
            if let Ok(mut v) = lines_for_thread.lock() {
                v.push(line);
            }
        }
    });
    lines
}

/// Count how many captured stderr lines contain "Compiling".
fn compiling_count(lines: &Arc<Mutex<Vec<String>>>) -> usize {
    lines
        .lock()
        .map(|v| v.iter().filter(|l| l.contains("Compiling")).count())
        .unwrap_or(0)
    // Note: ANSI color codes wrap "Compiling", but `contains` on the raw byte
    // sequence still finds the literal substring since codes surround it.
}

/// Block (with timeout) until `pred` returns true. Polls every 100ms.
fn wait_until<F: Fn() -> bool>(timeout: Duration, pred: F) -> bool {
    let deadline = Instant::now() + timeout;
    while Instant::now() < deadline {
        if pred() {
            return true;
        }
        thread::sleep(Duration::from_millis(100));
    }
    pred()
}

#[test]
#[ignore = "requires kotlinc on PATH and network access"]
fn watch_rebuilds_on_source_change() {
    let tmp = TempDir::new().expect("tempdir");

    // 1. Create a fresh project via `kargo new`.
    let new_status = kargo()
        .current_dir(tmp.path())
        .args(["new", "watchproj"])
        .status()
        .expect("spawn kargo new");
    assert!(new_status.success(), "kargo new failed");

    let proj = tmp.path().join("watchproj");
    let main_kt = proj.join("src/main/kotlin/Main.kt");
    assert!(main_kt.is_file(), "Main.kt not created by `kargo new`");

    // 2. Spawn `kargo build --watch` with piped stdio.
    let mut child = kargo()
        .current_dir(&proj)
        .args(["build", "--watch"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn kargo build --watch");

    let stderr_lines = drain_stderr(&mut child);

    // 3. Wait up to ~20s for the initial "Compiling" line.
    let saw_initial = wait_until(Duration::from_secs(20), || {
        compiling_count(&stderr_lines) >= 1
    });

    if !saw_initial {
        let _ = child.kill();
        let captured = stderr_lines
            .lock()
            .map(|v| v.join("\n"))
            .unwrap_or_default();
        panic!("did not observe initial 'Compiling' within 20s. stderr:\n{captured}");
    }

    let initial_count = compiling_count(&stderr_lines);

    // 4. Modify Main.kt to trigger a rebuild.
    //    Use append rather than overwrite to keep the file syntactically valid.
    std::fs::write(
        &main_kt,
        "fun main() {\n    println(\"Hello from kargo (touched)!\")\n}\n",
    )
    .expect("write Main.kt");

    // 5. Wait up to 5s for a *second* "Compiling" line.
    let saw_rebuild = wait_until(Duration::from_secs(5), || {
        compiling_count(&stderr_lines) > initial_count
    });

    // 6. Tear down regardless of pass/fail so we don't leak the child.
    let _ = child.kill();
    let _ = child.wait();

    assert!(
        saw_rebuild,
        "watcher did not emit a second 'Compiling' within 5s of editing Main.kt; \
         initial_count={initial_count}, final_count={}",
        compiling_count(&stderr_lines),
    );
}
