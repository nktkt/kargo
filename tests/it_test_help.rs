//! Integration test: `kargo test --help` advertises the v0.3 filter flags
//! (`--tag`, `--exclude-tag`, `--method`) plus the positional `<FILTER>`.

use std::process::Command;

#[test]
fn test_help_lists_v03_filters() {
    let out = Command::new(env!("CARGO_BIN_EXE_kargo"))
        .args(["test", "--help"])
        .output()
        .expect("spawn kargo test --help");

    assert!(
        out.status.success(),
        "kargo test --help exited non-zero: {:?}\nstderr: {}",
        out.status.code(),
        String::from_utf8_lossy(&out.stderr),
    );

    let stdout = String::from_utf8_lossy(&out.stdout);

    for needle in ["--tag", "--exclude-tag", "--method"] {
        assert!(
            stdout.contains(needle),
            "`kargo test --help` stdout missing {needle}\n--- stdout ---\n{stdout}",
        );
    }

    // Positional pattern: clap renders optional positionals as `[FILTER]`,
    // but accept the angle-bracket form too for forward-compat.
    assert!(
        stdout.contains("<FILTER>") || stdout.contains("[FILTER]"),
        "`kargo test --help` stdout missing positional FILTER argument\n--- stdout ---\n{stdout}",
    );
}
