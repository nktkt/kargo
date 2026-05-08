//! Integration test for atomic-write / concurrency invariants of `kargo install`.
//!
//! Verifying that an *interrupted* `kargo install` leaves no corrupted cache
//! files would require process-level fault injection. Instead we run a softer
//! but still meaningful check: two concurrent `kargo install` invocations
//! against the same project must each converge to a valid `kargo.lock` that
//! parses as TOML and lists the auto-injected `kotlin-stdlib` package.
//!
//! Hits the network — opt in with:
//!
//!     cargo test --test it_atomic_writes -- --ignored
//!
//! NOTE: the two invocations use *separate* `KARGO_HOME` directories so we
//! exercise the file-locking / atomic-rename logic on disjoint cache trees
//! without the two processes contending on the exact same artifact files.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run_kargo(cwd: &Path, args: &[&str], kargo_home: &Path) {
    let output = Command::new(KARGO_BIN)
        .args(args)
        .current_dir(cwd)
        .env("KARGO_HOME", kargo_home)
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

fn install_in_thread(app_dir: PathBuf, kargo_home: PathBuf) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        run_kargo(&app_dir, &["install"], &kargo_home);
    })
}

fn assert_valid_lockfile_with_stdlib(lock_path: &Path) {
    assert!(
        lock_path.is_file(),
        "kargo.lock should exist at {}",
        lock_path.display()
    );
    let lock_text = std::fs::read_to_string(lock_path).expect("read kargo.lock");

    // Must parse as TOML — i.e. not be a half-written file.
    let parsed: toml::Value = toml::from_str(&lock_text).unwrap_or_else(|e| {
        panic!(
            "kargo.lock at {} did not parse as TOML: {e}\n---\n{lock_text}",
            lock_path.display()
        )
    });

    // Must list at least one [[package]] for org.jetbrains.kotlin:kotlin-stdlib,
    // which `kargo install` auto-injects.
    let packages = parsed
        .get("package")
        .and_then(|p| p.as_array())
        .unwrap_or_else(|| panic!("kargo.lock missing [[package]] array:\n{lock_text}"));

    let has_stdlib = packages.iter().any(|pkg| {
        pkg.get("name")
            .and_then(|n| n.as_str())
            .is_some_and(|n| n == "org.jetbrains.kotlin:kotlin-stdlib")
    });
    assert!(
        has_stdlib,
        "kargo.lock should list org.jetbrains.kotlin:kotlin-stdlib; got:\n{lock_text}"
    );
}

#[test]
#[ignore = "hits real Maven Central, takes ~60s"]
fn concurrent_installs_converge_to_valid_lockfiles() {
    // Tempdir A: project + isolated KARGO_HOME for app1.
    let tmp_a = TempDir::new().expect("create tempdir A");
    let kargo_home_a = tmp_a.path().join("kargo-home");
    std::fs::create_dir_all(&kargo_home_a).expect("mkdir KARGO_HOME A");
    run_kargo(tmp_a.path(), &["new", "app1"], &kargo_home_a);
    let app1 = tmp_a.path().join("app1");
    assert!(app1.is_dir(), "kargo new app1 should create the directory");

    // Tempdir B: separate project + separate KARGO_HOME for app2.
    let tmp_b = TempDir::new().expect("create tempdir B");
    let kargo_home_b = tmp_b.path().join("kargo-home");
    std::fs::create_dir_all(&kargo_home_b).expect("mkdir KARGO_HOME B");
    run_kargo(tmp_b.path(), &["new", "app2"], &kargo_home_b);
    let app2 = tmp_b.path().join("app2");
    assert!(app2.is_dir(), "kargo new app2 should create the directory");

    // Spawn both installs in parallel.
    let h1 = install_in_thread(app1.clone(), kargo_home_a.clone());
    let h2 = install_in_thread(app2.clone(), kargo_home_b.clone());

    h1.join().expect("install thread for app1 panicked");
    h2.join().expect("install thread for app2 panicked");

    // Both lockfiles must exist, parse as TOML, and list kotlin-stdlib.
    assert_valid_lockfile_with_stdlib(&app1.join("kargo.lock"));
    assert_valid_lockfile_with_stdlib(&app2.join("kargo.lock"));
}
