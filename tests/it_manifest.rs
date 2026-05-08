use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("failed to invoke kargo binary")
}

fn assert_ok(output: &std::process::Output, ctx: &str) {
    assert!(
        output.status.success(),
        "{ctx} failed: status={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
}

fn read_manifest(project: &Path) -> String {
    std::fs::read_to_string(project.join("kargo.toml")).expect("read kargo.toml")
}

#[test]
fn manifest_add_remove_flow() {
    let tmp = TempDir::new().expect("create tempdir");
    let root = tmp.path();

    // 1. kargo new myapp
    let out = run(root, &["new", "myapp"]);
    assert_ok(&out, "kargo new");
    let project = root.join("myapp");
    assert!(project.join("kargo.toml").is_file(), "kargo.toml missing");

    // 2. kargo add io.ktor:ktor-server-core:2.3.12
    let out = run(&project, &["add", "io.ktor:ktor-server-core:2.3.12"]);
    assert_ok(&out, "kargo add");

    // 3. Assert entry under [dependencies]
    let manifest = read_manifest(&project);
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");
    let deps = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .expect("[dependencies] table");
    assert_eq!(
        deps.get("io.ktor:ktor-server-core")
            .and_then(|v| v.as_str()),
        Some("2.3.12"),
        "expected dependency entry; manifest was:\n{manifest}",
    );
    assert!(
        manifest.contains("\"io.ktor:ktor-server-core\" = \"2.3.12\""),
        "raw manifest text missing expected line:\n{manifest}",
    );

    // 4. kargo remove io.ktor:ktor-server-core
    let out = run(&project, &["remove", "io.ktor:ktor-server-core"]);
    assert_ok(&out, "kargo remove");

    let manifest = read_manifest(&project);
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");
    let missing = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .map(|t| !t.contains_key("io.ktor:ktor-server-core"))
        .unwrap_or(true);
    assert!(missing, "entry should be gone:\n{manifest}");

    // 5. kargo add --dev org.junit.jupiter:junit-jupiter:5.10.2
    let out = run(
        &project,
        &["add", "--dev", "org.junit.jupiter:junit-jupiter:5.10.2"],
    );
    assert_ok(&out, "kargo add --dev");

    let manifest = read_manifest(&project);
    let parsed: toml::Value = toml::from_str(&manifest).expect("parse kargo.toml");
    let dev = parsed
        .get("dev-dependencies")
        .and_then(|v| v.as_table())
        .expect("[dev-dependencies] table");
    assert_eq!(
        dev.get("org.junit.jupiter:junit-jupiter")
            .and_then(|v| v.as_str()),
        Some("5.10.2"),
        "expected dev-dependency entry; manifest was:\n{manifest}",
    );
    // And it must NOT have leaked into [dependencies].
    let leaked = parsed
        .get("dependencies")
        .and_then(|v| v.as_table())
        .map(|t| t.contains_key("org.junit.jupiter:junit-jupiter"))
        .unwrap_or(false);
    assert!(!leaked, "dev dep leaked into [dependencies]:\n{manifest}");
}
