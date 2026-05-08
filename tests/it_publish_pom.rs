//! v0.4 POM `<licenses>` rendering, exercised end-to-end via
//! `kargo build --release`. Each test runs `kargo new <name> --lib`,
//! appends a `[publish]` block (or omits it), then asserts the emitted
//! POM at `target/release/<name>-0.1.0.pom` carries the right license URL.
//!
//! Ignored by default: kotlinc + network are required to actually build.
//! `cargo test --test it_publish_pom -- --ignored` to opt in.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");
const APACHE_URL: &str = "https://www.apache.org/licenses/LICENSE-2.0.txt";
const MIT_URL: &str = "https://opensource.org/licenses/MIT";

/// Run `kargo` with `args` in `cwd`, returning the captured Output.
fn kargo(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("invoke kargo")
}

/// `kargo new <name> --lib` inside `parent`, returning the project dir.
fn new_lib(parent: &Path, name: &str) -> PathBuf {
    let out = kargo(parent, &["new", name, "--lib"]);
    assert!(
        out.status.success(),
        "kargo new failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    parent.join(name)
}

/// Append `extra` to the project's kargo.toml.
fn append_manifest(project: &Path, extra: &str) {
    let path = project.join("kargo.toml");
    let mut current = fs::read_to_string(&path).expect("read kargo.toml");
    if !current.ends_with('\n') {
        current.push('\n');
    }
    current.push_str(extra);
    fs::write(&path, current).expect("write kargo.toml");
}

/// `kargo build --release` and return the produced POM contents.
fn build_and_read_pom(project: &Path, name: &str) -> String {
    let out = kargo(project, &["build", "--release"]);
    assert!(
        out.status.success(),
        "kargo build --release failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let pom_path = project
        .join("target")
        .join("release")
        .join(format!("{name}-0.1.0.pom"));
    assert!(
        pom_path.is_file(),
        "expected POM at {}",
        pom_path.display(),
    );
    fs::read_to_string(&pom_path).expect("read POM")
}

#[test]
#[ignore = "requires kotlinc + network"]
fn pom_apache_license_url() {
    let tmp = TempDir::new().expect("tempdir");
    let project = new_lib(tmp.path(), "apachelib");
    append_manifest(
        &project,
        "\n[publish]\ngroup = \"com.example\"\nlicense = \"Apache-2.0\"\n",
    );
    let xml = build_and_read_pom(&project, "apachelib");
    assert!(
        xml.contains(APACHE_URL),
        "Apache POM missing {APACHE_URL}:\n{xml}"
    );
    assert!(
        !xml.contains(MIT_URL),
        "Apache POM should not carry MIT URL:\n{xml}"
    );
}

#[test]
#[ignore = "requires kotlinc + network"]
fn pom_mit_license_url() {
    let tmp = TempDir::new().expect("tempdir");
    let project = new_lib(tmp.path(), "mitlib");
    append_manifest(
        &project,
        "\n[publish]\ngroup = \"com.example\"\nlicense = \"MIT\"\n",
    );
    let xml = build_and_read_pom(&project, "mitlib");
    assert!(xml.contains(MIT_URL), "MIT POM missing {MIT_URL}:\n{xml}");
    assert!(
        !xml.contains(APACHE_URL),
        "MIT POM should not carry Apache URL:\n{xml}"
    );
}

#[test]
#[ignore = "requires kotlinc + network"]
fn pom_default_license_when_no_publish_block() {
    // No [publish] section at all: render_pom defaults to Apache-2.0.
    let tmp = TempDir::new().expect("tempdir");
    let project = new_lib(tmp.path(), "defaultlib");
    let xml = build_and_read_pom(&project, "defaultlib");
    assert!(
        xml.contains("<artifactId>defaultlib</artifactId>"),
        "POM missing artifactId:\n{xml}"
    );
    assert!(
        xml.contains("<version>0.1.0</version>"),
        "POM missing version:\n{xml}"
    );
    assert!(
        xml.contains(APACHE_URL),
        "default-license POM missing Apache URL:\n{xml}"
    );
}
