//! Integration test for the advisory cache lock used by `kargo install`.
//!
//! Two concurrent `kargo install` invocations that share a single
//! `KARGO_HOME` (and therefore the same on-disk Maven cache) must serialize
//! their cache mutations through an advisory file lock — neither lockfile
//! should be corrupted, and one of the two processes must observably wait
//! for the other (we look for a "waiting for cache lock" diagnostic on
//! stderr to confirm serialization actually happened).
//!
//! Hits the network and exercises real file locking — opt in with:
//!
//!     cargo test --test it_concurrent_install_lock -- --ignored

use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run_kargo(cwd: &Path, args: &[&str], kargo_home: &Path) -> Output {
    Command::new(KARGO_BIN)
        .args(args)
        .current_dir(cwd)
        .env("KARGO_HOME", kargo_home)
        .output()
        .expect("failed to spawn kargo binary")
}

fn run_kargo_ok(cwd: &Path, args: &[&str], kargo_home: &Path) {
    let output = run_kargo(cwd, args, kargo_home);
    assert!(
        output.status.success(),
        "kargo {:?} failed (status={})\nstdout:\n{}\nstderr:\n{}",
        args,
        output.status,
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn install_in_thread(app_dir: PathBuf, kargo_home: PathBuf) -> thread::JoinHandle<Output> {
    thread::spawn(move || run_kargo(&app_dir, &["install"], &kargo_home))
}

fn assert_valid_lockfile(lock_path: &Path) {
    assert!(
        lock_path.is_file(),
        "kargo.lock missing at {}",
        lock_path.display()
    );
    let text = std::fs::read_to_string(lock_path).expect("read kargo.lock");
    let parsed: toml::Value = toml::from_str(&text)
        .unwrap_or_else(|e| panic!("kargo.lock did not parse as TOML: {e}\n---\n{text}"));
    let pkgs = parsed
        .get("package")
        .and_then(|p| p.as_array())
        .unwrap_or_else(|| panic!("kargo.lock missing [[package]] array:\n{text}"));
    assert!(
        !pkgs.is_empty(),
        "kargo.lock should list >=1 [[package]]; got:\n{text}"
    );
}

#[test]
#[ignore = "hits real Maven Central, takes 60-90s, needs file lock impl"]
fn concurrent_installs_serialize_via_cache_lock() {
    // ONE shared KARGO_HOME for both projects — this is the whole point.
    let shared_home = TempDir::new().expect("create shared KARGO_HOME tempdir");
    let kargo_home = shared_home.path().to_path_buf();

    // Two project dirs, each scaffolded by `kargo new`.
    let proj_a = TempDir::new().expect("create proj A tempdir");
    run_kargo_ok(proj_a.path(), &["new", "app1"], &kargo_home);
    let app1 = proj_a.path().join("app1");
    assert!(app1.is_dir(), "kargo new app1 should create the directory");

    let proj_b = TempDir::new().expect("create proj B tempdir");
    run_kargo_ok(proj_b.path(), &["new", "app2"], &kargo_home);
    let app2 = proj_b.path().join("app2");
    assert!(app2.is_dir(), "kargo new app2 should create the directory");

    // Spawn both installs in parallel against the SHARED KARGO_HOME.
    let h1 = install_in_thread(app1.clone(), kargo_home.clone());
    let h2 = install_in_thread(app2.clone(), kargo_home.clone());

    let out1 = h1.join().expect("install thread for app1 panicked");
    let out2 = h2.join().expect("install thread for app2 panicked");

    // Both must succeed.
    assert!(
        out1.status.success(),
        "install for app1 failed (status={})\nstdout:\n{}\nstderr:\n{}",
        out1.status,
        String::from_utf8_lossy(&out1.stdout),
        String::from_utf8_lossy(&out1.stderr),
    );
    assert!(
        out2.status.success(),
        "install for app2 failed (status={})\nstdout:\n{}\nstderr:\n{}",
        out2.status,
        String::from_utf8_lossy(&out2.stdout),
        String::from_utf8_lossy(&out2.stderr),
    );

    // Both lockfiles must exist and parse cleanly.
    assert_valid_lockfile(&app1.join("kargo.lock"));
    assert_valid_lockfile(&app2.join("kargo.lock"));

    // At least one process must have observed contention on the cache lock.
    // We accept a few phrasings to give the implementation some leeway.
    let stderr1 = String::from_utf8_lossy(&out1.stderr).to_lowercase();
    let stderr2 = String::from_utf8_lossy(&out2.stderr).to_lowercase();
    let mentions_lock_wait = |s: &str| {
        s.contains("waiting for cache lock")
            || s.contains("waiting for lock")
            || s.contains("blocking on cache lock")
            || s.contains("cache lock held")
    };
    assert!(
        mentions_lock_wait(&stderr1) || mentions_lock_wait(&stderr2),
        "expected one of the concurrent installs to log a 'waiting for cache lock' \
         diagnostic confirming serialization\n--- app1 stderr ---\n{}\n--- app2 stderr ---\n{}",
        String::from_utf8_lossy(&out1.stderr),
        String::from_utf8_lossy(&out2.stderr),
    );
}
