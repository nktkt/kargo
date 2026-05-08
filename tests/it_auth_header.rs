//! Integration test for `[[repositories]]` auth header injection.
//!
//! Verifies that when a repository entry declares `auth = "env:VAR"`, kargo
//! attaches an `Authorization: Bearer <value>` header to every request it
//! sends to that repo's URL.
//!
//! We spin up a tiny hand-rolled HTTP server on 127.0.0.1:0, point kargo at
//! it, and inspect the bytes the server received. The install is expected to
//! fail (the server only ever replies 404) — we only care about the headers.
//!
//! Gated behind `#[ignore]` because it requires the v0.4 auth-header impl.
//!
//!     cargo test --test it_auth_header -- --ignored

use std::io::{Read, Write};
use std::net::TcpListener;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use tempfile::TempDir;

const KARGO_BIN: &str = env!("CARGO_BIN_EXE_kargo");

/// Accept connections on `listener`, read each request's headers into a
/// String, reply with a minimal 404, and forward every captured header blob
/// over `tx`. Returns when the listener is dropped or kargo disconnects.
fn serve_and_capture(listener: TcpListener, tx: mpsc::Sender<String>) {
    listener
        .set_nonblocking(false)
        .expect("set listener blocking");
    for incoming in listener.incoming() {
        let mut stream = match incoming {
            Ok(s) => s,
            Err(_) => break,
        };
        stream.set_read_timeout(Some(Duration::from_secs(2))).ok();

        // Read until we see the end-of-headers marker (\r\n\r\n).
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
        let request = String::from_utf8_lossy(&buf).to_string();
        let _ = tx.send(request);

        let body = b"not found";
        let response = format!(
            "HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        let _ = stream.write_all(response.as_bytes());
        let _ = stream.write_all(body);
        let _ = stream.flush();
    }
}

#[test]
#[ignore = "requires v0.4 auth header impl"]
fn install_sends_authorization_header_from_env_var() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind ephemeral port");
    let port = listener.local_addr().expect("local_addr").port();

    let (tx, rx) = mpsc::channel::<String>();
    let server_thread = thread::spawn(move || serve_and_capture(listener, tx));

    let tmp = TempDir::new().expect("create tempdir");
    let project = tmp.path().join("app");
    std::fs::create_dir_all(project.join("src/main/kotlin")).expect("mkdir project");

    let manifest = format!(
        r#"
[package]
name = "app"
version = "0.1.0"

[[repositories]]
name = "local-fake"
url  = "http://127.0.0.1:{port}/"
auth = "env:KARGO_AUTH_TOKEN"

[dependencies]
"com.example.fake:widget" = {{ version = "1.0.0", repository = "local-fake" }}
"#
    );
    std::fs::write(project.join("kargo.toml"), manifest).expect("write kargo.toml");

    let out = Command::new(KARGO_BIN)
        .args(["install"])
        .current_dir(&project)
        .env("KARGO_AUTH_TOKEN", "test-secret-token")
        .output()
        .expect("failed to spawn kargo binary");

    // We expect failure (server only ever responds 404), but the test does
    // not depend on the exit code — only on what the server saw.
    assert!(
        !out.status.success(),
        "install should fail against a 404-only server; stdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    drop(server_thread); // detach; listener is closed when the kargo process exits

    // Drain whatever the server captured before kargo gave up.
    let mut captured = Vec::new();
    while let Ok(req) = rx.recv_timeout(Duration::from_millis(500)) {
        captured.push(req);
    }

    assert!(
        !captured.is_empty(),
        "server received no requests; kargo never hit the configured URL",
    );

    let saw_bearer = captured
        .iter()
        .any(|req| req.contains("Authorization: Bearer test-secret-token"));
    assert!(
        saw_bearer,
        "no request carried `Authorization: Bearer test-secret-token`; captured requests:\n{}",
        captured.join("\n----\n"),
    );
}
