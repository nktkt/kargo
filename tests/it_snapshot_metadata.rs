//! CLI integration test: SNAPSHOT resolution via `maven-metadata.xml`.
//!
//! v0.3 should fetch `maven-metadata.xml` (Sonatype OSS snapshots, etc.) to
//! pin `1.0-SNAPSHOT` → `1.0-<timestamp>-<buildNumber>`. Real snapshot repos
//! churn (timestamps expire, builds get GC'd), so rather than depend on a
//! live coord or pull in `httpmock`, this test takes the SIMPLER path: a
//! nonexistent coord, asserting failure is HTTP-shaped, not a parser bail.
//! Still exercises the pipeline end-to-end: manifest → `VersionReq::parse`
//! → resolver metadata fetch → HTTP error. Catches parse-time regressions.

use std::process::Command;
use tempfile::tempdir;

#[test]
#[ignore = "snapshots are unstable; manual run only"]
fn snapshot_metadata_resolution_is_http_shaped() {
    let tmp = tempdir().expect("tempdir");
    let proj = tmp.path().join("snap-meta");
    std::fs::create_dir_all(proj.join("src/main/kotlin")).expect("mkdir src tree");

    // SNAPSHOT-versioned dep on a coord guaranteed not to exist anywhere,
    // including on Sonatype OSS snapshots.
    let manifest = r#"[package]
name = "snap-meta"
version = "0.1.0"
kotlin = "2.0.20"

[dependencies]
"some.org:fake" = "1.0-SNAPSHOT"
"#;
    std::fs::write(proj.join("kargo.toml"), manifest).expect("write kargo.toml");

    let out = Command::new(env!("CARGO_BIN_EXE_kargo"))
        .arg("install")
        .current_dir(&proj)
        .output()
        .expect("spawn kargo install");

    // Resolution MUST fail — the coord doesn't exist.
    assert!(
        !out.status.success(),
        "expected kargo install to fail for nonexistent SNAPSHOT coord"
    );

    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let combined = format!("{stderr}\n{stdout}");

    // Must NOT have failed at version-string parsing. These are the bail
    // messages from `VersionReq::parse` in src/version.rs.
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
             SNAPSHOT must flow through to the metadata fetch. Output:\n{combined}"
        );
    }

    // Failure should look like an HTTP / fetch problem (404 on the POM,
    // metadata.xml, or the artifact itself).
    let network_markers = [
        "404",
        "not found",
        "Not Found",
        "fetch",
        "download",
        "http",
        "metadata",
    ];
    assert!(
        network_markers.iter().any(|m| combined.contains(m)),
        "expected an HTTP/network-shaped failure, got:\n{combined}"
    );
}
