//! Verifies that a malformed `kargo.toml` produces a Cargo-style miette
//! diagnostic with file + line info — not just a plain toml parse dump.
//!
//! Tests are run with stderr piped (no TTY), so miette's "fancy" handler
//! degrades gracefully. We assert on the textual file mention and a line
//! marker that survives non-TTY rendering.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        // Force stable, locale-independent rendering.
        .env("NO_COLOR", "1")
        .env("CLICOLOR", "0")
        .output()
        .expect("failed to invoke kargo binary")
}

#[test]
fn malformed_manifest_shows_file_and_line() {
    let tmp = TempDir::new().expect("create tempdir");
    let project = tmp.path();

    // Missing `]` on line 1 — toml parser will report a span on line 1.
    let bad = "[package\nname = \"broken\"\n";
    std::fs::write(project.join("kargo.toml"), bad).expect("write kargo.toml");

    let out = run(project, &["install"]);

    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    let combined = format!("{stderr}\n---\n{stdout}");

    assert!(
        !out.status.success(),
        "expected non-zero exit; got success.\n{combined}"
    );

    // 1) The diagnostic must mention the manifest filename so the user knows
    //    *which* file blew up. (`kargo.toml` is the canonical name.)
    assert!(
        combined.contains("kargo.toml"),
        "expected stderr to mention `kargo.toml`; got:\n{combined}"
    );

    // 2) The diagnostic must point at a specific line. miette can render the
    //    location in several flavors depending on TTY / handler:
    //      - inline gutter: "1 |" or "1 │"
    //      - textual:        "line 1"
    //      - position-style: ":1:" (file:line:col)
    //    Accept any of these so the test stays robust across miette versions
    //    and TTY/no-TTY environments.
    let has_gutter = combined.contains("1 |") || combined.contains("1 │");
    let has_word = combined.contains("line 1");
    let has_pos = combined.contains(":1:");
    assert!(
        has_gutter || has_word || has_pos,
        "expected a line-1 marker (gutter `1 |`/`1 │`, `line 1`, or `:1:`).\n\
         stderr+stdout was:\n{combined}"
    );

    // 3) Sanity: this should not be a bare anyhow chain that only says
    //    "failed to parse" with no location info — that was the pre-fix
    //    behavior we are guarding against.
    let only_parse_dump =
        combined.contains("failed to parse") && !(has_gutter || has_word || has_pos);
    assert!(
        !only_parse_dump,
        "diagnostic looks like a generic parse dump without location:\n{combined}"
    );
}
