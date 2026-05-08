//! v0.4 POM rendering: `kargo build --release` must emit a pom.xml whose
//! coordinates and `[publish]` metadata (license URL, developers, …) are
//! faithfully transcribed alongside a `-sources.jar` for publishing.
//!
//! Ignored by default: requires `kotlinc` + network for dependency resolution.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn kargo(cwd: &Path, kargo_home: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .env("KARGO_HOME", kargo_home)
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("invoke kargo")
}

const PUBLISH_BLOCK: &str = r#"
[publish]
group = "com.example"
description = "An example app for POM-render verification"
url = "https://example.com/app"
license = "MIT"
scm = "https://github.com/example/app"
developers = [
    { name = "Ada Lovelace", email = "ada@example.com" },
]
"#;

#[test]
#[ignore = "requires kotlinc + network"]
fn build_release_renders_pom_metadata() {
    let tmp = TempDir::new().expect("tempdir");
    let kargo_home = tmp.path().join("home");
    std::fs::create_dir_all(&kargo_home).expect("mkdir KARGO_HOME");
    let work = tmp.path().join("work");
    std::fs::create_dir_all(&work).expect("mkdir work");

    // 1. `kargo new app` inside the isolated workspace.
    let out = kargo(&work, &kargo_home, &["new", "app"]);
    assert!(
        out.status.success(),
        "kargo new failed: stdout={} stderr={}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );
    let project = work.join("app");
    assert!(project.is_dir(), "scaffolded project missing");

    // 2. Append a [publish] block to kargo.toml.
    let manifest_path = project.join("kargo.toml");
    let mut manifest = std::fs::read_to_string(&manifest_path).expect("read kargo.toml");
    manifest.push_str(PUBLISH_BLOCK);
    std::fs::write(&manifest_path, &manifest).expect("write kargo.toml");

    // 3. `kargo build --release` — assert exit 0.
    let out = kargo(&project, &kargo_home, &["build", "--release"]);
    assert!(
        out.status.success(),
        "kargo build --release failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    // 4. POM should be at target/release/app-0.1.0.pom.
    let release = project.join("target").join("release");
    let pom_path = release.join("app-0.1.0.pom");
    assert!(
        pom_path.is_file(),
        "expected POM at {}; target/release contents: {}",
        pom_path.display(),
        list_dir(&release),
    );

    // 5. Spot-check the rendered POM.
    let xml = std::fs::read_to_string(&pom_path).expect("read .pom");
    for needle in [
        "<groupId>com.example</groupId>",
        "opensource.org/licenses/MIT",
        "Ada Lovelace",
    ] {
        assert!(
            xml.contains(needle),
            "POM missing {needle:?}; full POM:\n{xml}",
        );
    }

    // 6. Sources JAR must be emitted alongside the POM.
    let sources_jar = release.join("app-0.1.0-sources.jar");
    assert!(
        sources_jar.is_file(),
        "expected sources jar at {}; target/release contents: {}",
        sources_jar.display(),
        list_dir(&release),
    );
}

fn list_dir(p: &Path) -> String {
    std::fs::read_dir(p)
        .map(|it| {
            it.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_else(|_| format!("<{} missing>", p.display()))
}
