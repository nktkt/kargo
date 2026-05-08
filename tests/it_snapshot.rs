//! CLI integration test: SNAPSHOT versions in `kargo.toml` must PARSE,
//! even though Maven Central will then reject the resolution.
//!
//! kargo is a binary-only crate, so we drive this through the CLI: write a
//! manifest with `1.0-SNAPSHOT`, run `kargo install`, and assert the failure
//! is a download/HTTP error (404), NOT the v0.2 parser bailing out with the
//! "version range not supported" / "metaversion" messages from `version.rs`.
//!
//! Marked `#[ignore]` because it hits the real Maven Central network.

use std::process::Command;
use tempfile::tempdir;

#[test]
#[ignore = "uses real network calls"]
fn install_accepts_snapshot_version() {
    let tmp = tempdir().expect("tempdir");
    let proj = tmp.path().join("snap");
    std::fs::create_dir_all(proj.join("src/main/kotlin")).expect("mkdir src tree");

    // Minimal valid manifest with a SNAPSHOT-versioned dependency on a
    // coordinate that doesn't exist on Maven Central.
    let manifest = r#"[package]
name = "snap"
version = "0.1.0"
kotlin = "2.0.20"

[dependencies]
"some.org:fake-pkg" = "1.0-SNAPSHOT"
"#;
    std::fs::write(proj.join("kargo.toml"), manifest).expect("write kargo.toml");

    let out = Command::new(env!("CARGO_BIN_EXE_kargo"))
        .arg("install")
        .current_dir(&proj)
        .output()
        .expect("spawn kargo install");

    // Resolution MUST fail — fake-pkg doesn't exist.
    assert!(
        !out.status.success(),
        "expected kargo install to fail for a nonexistent SNAPSHOT coord, but it succeeded"
    );

    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let combined = format!("{stderr}\n{stdout}");

    // It must NOT have failed at version-string parsing. These are the exact
    // bail messages from `VersionReq::parse` in src/version.rs.
    let parser_phrases = [
        "version ranges are not supported",
        "metaversions LATEST/RELEASE are not supported",
        "empty version requirement",
        "SNAPSHOT requires a base version",
    ];
    for phrase in parser_phrases {
        assert!(
            !combined.contains(phrase),
            "kargo install rejected `1.0-SNAPSHOT` at parse time (`{phrase}`); \
             SNAPSHOT versions must be accepted as parseable. Output:\n{combined}"
        );
    }

    // Failure should look like an HTTP / fetch problem against Maven Central.
    let network_markers = ["404", "not found", "Not Found", "fetch", "download", "http"];
    assert!(
        network_markers.iter().any(|m| combined.contains(m)),
        "expected an HTTP/network-shaped failure for missing coord, got:\n{combined}"
    );
}
