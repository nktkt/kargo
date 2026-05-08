//! v0.4 SNAPSHOT resolver: verifies kargo fetches `maven-metadata.xml` for a
//! `1.0-SNAPSHOT` dep and rewrites the JAR URL to the timestamped
//! `<artifact>-1.0-<timestamp>-<buildNumber>.jar` form (NOT the literal
//! `<artifact>-1.0-SNAPSHOT.jar`). Spawns a localhost server, captures request
//! paths, asserts the resolver did the rewrite. Gated behind `#[ignore]`.
//!
//!     cargo test --test it_snapshot_resolve -- --ignored

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");
const TIMESTAMP: &str = "20260508.123456";
const BUILD_NUMBER: &str = "7";

/// Fake `maven-metadata.xml` (Maven 3 spec) for `com.example.fake:widget:1.0-SNAPSHOT`
/// advertising one timestamped uniqueVersion for both jar and pom.
fn fake_metadata_xml() -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<metadata>
  <groupId>com.example.fake</groupId><artifactId>widget</artifactId><version>1.0-SNAPSHOT</version>
  <versioning>
    <snapshot><timestamp>{TIMESTAMP}</timestamp><buildNumber>{BUILD_NUMBER}</buildNumber></snapshot>
    <lastUpdated>20260508123456</lastUpdated>
    <snapshotVersions>
      <snapshotVersion><extension>jar</extension><value>1.0-{TIMESTAMP}-{BUILD_NUMBER}</value><updated>20260508123456</updated></snapshotVersion>
      <snapshotVersion><extension>pom</extension><value>1.0-{TIMESTAMP}-{BUILD_NUMBER}</value><updated>20260508123456</updated></snapshotVersion>
    </snapshotVersions>
  </versioning>
</metadata>
"#
    )
}

/// Read until end-of-headers, return the request-line path. None on EOF/timeout.
fn read_request_path<S: Read>(stream: &mut S) -> Option<String> {
    let mut buf = Vec::with_capacity(1024);
    let mut chunk = [0u8; 512];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let request = String::from_utf8_lossy(&buf);
    let mut parts = request.lines().next()?.split_whitespace();
    let _method = parts.next()?;
    Some(parts.next()?.to_string())
}

/// Capture request paths, reply with metadata XML for `*maven-metadata.xml`
/// paths and empty 200 OK for everything else.
fn serve(listener: TcpListener, tx: mpsc::Sender<String>) {
    listener.set_nonblocking(false).ok();
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => break,
        };
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok();

        let path = match read_request_path(&mut stream) {
            Some(p) => p,
            None => continue,
        };
        let _ = tx.send(path.clone());

        let body = if path.ends_with("maven-metadata.xml") {
            fake_metadata_xml().into_bytes()
        } else {
            Vec::new()
        };
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(&body);
        let _ = stream.flush();
    }
}

#[test]
#[ignore = "requires v0.4 SNAPSHOT resolver impl"]
fn snapshot_resolves_to_timestamped_jar_via_metadata() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local_addr").port();

    let (tx, rx) = mpsc::channel::<String>();
    let _server = thread::spawn(move || serve(listener, tx));

    let tmp = TempDir::new().expect("create tempdir");
    let project = tmp.path().join("app");
    std::fs::create_dir_all(project.join("src/main/kotlin")).expect("mkdir project");

    let manifest = format!(
        r#"
[package]
name = "app"
version = "0.1.0"

[[repositories]]
name = "local-snap"
url  = "http://127.0.0.1:{port}/"
snapshots = true

[dependencies]
"com.example.fake:widget" = "1.0-SNAPSHOT"
"#
    );
    std::fs::write(project.join("kargo.toml"), manifest).expect("write kargo.toml");

    let out = Command::new(KARGO_BIN)
        .args(["install"])
        .current_dir(&project)
        .output()
        .expect("failed to spawn kargo binary");

    // Drain captured paths after kargo exits (success or not).
    let mut paths = Vec::new();
    while let Ok(p) = rx.recv_timeout(Duration::from_millis(500)) {
        paths.push(p);
    }

    let combined = format!(
        "exit: {}\nstdout:\n{}\nstderr:\n{}\ncaptured paths:\n{}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
        paths.join("\n"),
    );

    assert!(
        !paths.is_empty(),
        "server received no requests; kargo never hit the configured URL.\n{combined}",
    );

    let saw_metadata = paths
        .iter()
        .any(|p| p.contains("/com/example/fake/widget/1.0-SNAPSHOT/maven-metadata.xml"));
    assert!(
        saw_metadata,
        "expected a request to `maven-metadata.xml` for the SNAPSHOT.\n{combined}",
    );

    let timestamped_jar = format!("widget-1.0-{TIMESTAMP}-{BUILD_NUMBER}.jar");
    let saw_timestamped = paths.iter().any(|p| p.ends_with(&timestamped_jar));
    assert!(
        saw_timestamped,
        "expected a request to the timestamped JAR `{timestamped_jar}` after \
         resolving metadata.\n{combined}",
    );

    let saw_literal = paths.iter().any(|p| p.ends_with("widget-1.0-SNAPSHOT.jar"));
    assert!(
        !saw_literal,
        "kargo requested the literal `widget-1.0-SNAPSHOT.jar` instead of the \
         timestamped uniqueVersion; metadata resolution was skipped.\n{combined}",
    );
}
