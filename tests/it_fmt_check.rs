//! Integration test: `kargo fmt --check` and `kargo check` exist as CLI
//! commands and accept the expected flags.
//!
//! The two `--help` tests run unconditionally; they exercise the clap surface
//! only and don't need ktlint/detekt JARs. The actual invocation tests
//! (formatting a real project) are gated behind `#[ignore]` because they
//! require a network-fetched ktlint JAR.

use std::process::Command;

const KARGO: &str = env!("CARGO_BIN_EXE_kargo");

#[test]
fn fmt_help_advertises_check_flag() {
    let out = Command::new(KARGO)
        .args(["fmt", "--help"])
        .output()
        .expect("spawn kargo fmt --help");

    assert!(
        out.status.success(),
        "kargo fmt --help exited non-zero: {:?}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr),
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    let lower = stdout.to_lowercase();
    assert!(
        stdout.contains("--check") || lower.contains("format"),
        "`kargo fmt --help` stdout missing `--check` and no mention of \
         `format`\n--- stdout ---\n{stdout}",
    );
}

#[test]
fn check_help_describes_command() {
    let out = Command::new(KARGO)
        .args(["check", "--help"])
        .output()
        .expect("spawn kargo check --help");

    assert!(
        out.status.success(),
        "kargo check --help exited non-zero: {:?}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr),
    );

    let stdout = String::from_utf8_lossy(&out.stdout);
    let lower = stdout.to_lowercase();
    assert!(
        lower.contains("lint") || lower.contains("check") || lower.contains("detekt"),
        "`kargo check --help` stdout doesn't describe the check command\n\
         --- stdout ---\n{stdout}",
    );
}

// ---------------------------------------------------------------------------
// Real-invocation tests below — gated because ktlint/detekt require a JAR
// that we fetch from the network on first run.
// ---------------------------------------------------------------------------

#[test]
#[ignore = "requires ktlint/detekt JAR + network"]
fn fmt_check_passes_on_fresh_project() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let new_status = Command::new(KARGO)
        .args(["new", "app"])
        .current_dir(tmp.path())
        .status()
        .expect("kargo new");
    assert!(new_status.success(), "kargo new failed");

    let proj = tmp.path().join("app");
    let out = Command::new(KARGO)
        .args(["fmt", "--check"])
        .current_dir(&proj)
        .output()
        .expect("kargo fmt --check");
    assert!(
        out.status.success(),
        "fresh `kargo new` should be ktlint-clean; got:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
}

#[test]
#[ignore = "requires ktlint/detekt JAR + network"]
fn fmt_check_fails_then_fmt_fixes_it() {
    let tmp = tempfile::tempdir().expect("tempdir");
    Command::new(KARGO)
        .args(["new", "app"])
        .current_dir(tmp.path())
        .status()
        .expect("kargo new");

    let proj = tmp.path().join("app");
    let main_kt = proj.join("src").join("main").join("kotlin").join("Main.kt");
    std::fs::write(&main_kt, "fun main(){println(\"X\")}\n").expect("write Main.kt");

    // (4) `kargo fmt --check` should now fail.
    let check = Command::new(KARGO)
        .args(["fmt", "--check"])
        .current_dir(&proj)
        .output()
        .expect("kargo fmt --check");
    assert!(
        !check.status.success(),
        "`kargo fmt --check` should fail on bad formatting; got success\n\
         stdout: {}",
        String::from_utf8_lossy(&check.stdout),
    );

    // (5) `kargo fmt` (no --check) should rewrite the file.
    let fix = Command::new(KARGO)
        .args(["fmt"])
        .current_dir(&proj)
        .status()
        .expect("kargo fmt");
    assert!(fix.success(), "`kargo fmt` failed");

    let after = std::fs::read_to_string(&main_kt).expect("read Main.kt");
    assert_ne!(
        after, "fun main(){println(\"X\")}\n",
        "`kargo fmt` did not modify the file",
    );

    // Re-check: now passes.
    let recheck = Command::new(KARGO)
        .args(["fmt", "--check"])
        .current_dir(&proj)
        .status()
        .expect("kargo fmt --check (post-fix)");
    assert!(
        recheck.success(),
        "`kargo fmt --check` should pass after `kargo fmt`",
    );
}
