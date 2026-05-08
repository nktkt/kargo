//! Advanced integration tests for `kargo import` against the rich gradle
//! fixture set. Pure file-transformation: no network, no kotlinc.

use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn fixtures_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/gradle")
}

fn stage_and_import(fixture: &Path) -> (TempDir, std::process::Output, String) {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path();
    let src = std::fs::read_to_string(fixture)
        .unwrap_or_else(|e| panic!("read fixture {}: {e}", fixture.display()));
    std::fs::write(root.join("build.gradle.kts"), &src).expect("write build.gradle.kts");

    let output = Command::new(BIN)
        .arg("import")
        .current_dir(root)
        .output()
        .expect("invoke kargo");
    let manifest = std::fs::read_to_string(root.join("kargo.toml")).unwrap_or_default();
    (tmp, output, manifest)
}

fn assert_ok(name: &str, output: &std::process::Output, manifest: &str) {
    assert!(
        output.status.success(),
        "kargo import failed for {name}: status={:?}\nstdout={}\nstderr={}\nmanifest={manifest}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

#[test]
fn every_fixture_imports_to_a_valid_manifest() {
    let dir = fixtures_dir();
    let entries = std::fs::read_dir(&dir).expect("read fixtures dir");
    let mut count = 0usize;
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        let name = match path.file_name().and_then(|s| s.to_str()) {
            Some(n) => n.to_string(),
            None => continue,
        };
        if !name.ends_with(".gradle.kts") {
            continue;
        }
        count += 1;

        let (_tmp, output, manifest) = stage_and_import(&path);
        assert_ok(&name, &output, &manifest);

        assert!(!manifest.is_empty(), "kargo.toml empty for {name}");
        let parsed: toml::Value =
            toml::from_str(&manifest).unwrap_or_else(|e| panic!("parse {name}: {e}\n{manifest}"));
        assert!(
            parsed.get("package").and_then(|v| v.as_table()).is_some(),
            "[package] missing for {name}; manifest:\n{manifest}",
        );
    }
    assert!(
        count > 0,
        "no .gradle.kts fixtures found in {}",
        dir.display()
    );
}

#[test]
fn tripled_args_form_is_extracted() {
    let path = fixtures_dir().join("with-tripled-args.gradle.kts");
    let (_tmp, output, manifest) = stage_and_import(&path);
    assert_ok("with-tripled-args.gradle.kts", &output, &manifest);

    let parsed: toml::Value = toml::from_str(&manifest).expect("parse toml");
    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] missing");
    assert_eq!(
        deps.get("io.ktor:ktor-server-core")
            .and_then(|v| v.as_str()),
        Some("2.3.12"),
        "tripled-args dep not extracted; manifest:\n{manifest}",
    );
}

#[test]
fn version_catalog_warns_but_succeeds() {
    let path = fixtures_dir().join("with-version-catalog.gradle.kts");
    let (_tmp, output, manifest) = stage_and_import(&path);
    assert_ok("with-version-catalog.gradle.kts", &output, &manifest);

    // Manifest must still parse even though all deps were unsupported.
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse toml");
    assert!(
        parsed.get("package").and_then(|v| v.as_table()).is_some(),
        "[package] missing; manifest:\n{manifest}",
    );
}

#[test]
fn commented_out_dependency_is_not_emitted() {
    let path = fixtures_dir().join("mixed-comments.gradle.kts");
    let (_tmp, output, manifest) = stage_and_import(&path);
    assert_ok("mixed-comments.gradle.kts", &output, &manifest);

    assert!(
        !manifest.contains("ktor-server-cio"),
        "commented-out dep leaked into manifest:\n{manifest}",
    );

    // Sanity: live deps from the same fixture *are* present.
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse toml");
    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] missing");
    assert!(
        deps.contains_key("io.ktor:ktor-server-core"),
        "expected live dep missing; manifest:\n{manifest}",
    );
}
