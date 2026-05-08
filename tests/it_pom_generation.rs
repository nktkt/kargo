//! v0.4 POM gen: `kargo build --release` (or `kargo pom`) must emit
//! `target/release/<name>-<version>.pom` with correct GAV + <dependencies>.
//! Ignored until POM-gen lands; probe auto-prefers a no-compile `kargo pom`.
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

const BIN: &str = env!("CARGO_BIN_EXE_kargo");

fn run(cwd: &Path, args: &[&str]) -> std::process::Output {
    Command::new(BIN)
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("invoke kargo")
}

const MANIFEST: &str = r#"
[package]
name = "app"
version = "0.1.0"
kotlin = "2.0.20"

[dependencies]
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"
"com.squareup.okio:okio" = "3.9.0"

[publish]
group = "com.example"
description = "test"
"#;

fn write_project(project: &Path) {
    let src = project.join("src/main/kotlin");
    std::fs::create_dir_all(&src).expect("mkdir src");
    std::fs::write(project.join("kargo.toml"), MANIFEST).expect("write kargo.toml");
    std::fs::write(src.join("Main.kt"), "fun main() {}\n").expect("write Main.kt");
}

#[test]
#[ignore = "requires kotlinc + network for v0.4 POM gen"]
fn build_release_emits_pom() {
    let tmp = TempDir::new().expect("create tempdir");
    let project = tmp.path().join("app");
    write_project(&project);

    // Prefer `kargo pom` (no-compile) when present; else `kargo build --release`.
    let probe = run(&project, &["pom", "--help"]);
    let out = if probe.status.success() {
        run(&project, &["pom"])
    } else {
        run(&project, &["build", "--release"])
    };
    assert!(
        out.status.success(),
        "kargo invocation failed: status={:?}\nstdout={}\nstderr={}",
        out.status.code(),
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr),
    );

    let release = project.join("target").join("release");
    let pom_path = release.join("app-0.1.0.pom");
    assert!(
        pom_path.is_file(),
        "expected POM at {}; target/release contents: {}",
        pom_path.display(),
        list_dir(&release),
    );

    let xml = std::fs::read_to_string(&pom_path).expect("read .pom");
    assert_well_formed(&xml);
    assert!(
        xml.contains("<project") && xml.contains("</project>"),
        "POM missing <project> root in:\n{xml}",
    );

    // Coordinates from [publish].group + [package] name/version.
    for needle in [
        "<groupId>com.example</groupId>",
        "<artifactId>app</artifactId>",
        "<version>0.1.0</version>",
        "<dependencies>",
        "</dependencies>",
        "<artifactId>kotlinx-coroutines-core</artifactId>",
        "<artifactId>okio</artifactId>",
    ] {
        assert!(xml.contains(needle), "missing {needle:?} in POM:\n{xml}");
    }
}

/// LIFO tag-balance check; skips `<?...?>`, `<!...>`, and `<tag/>`.
fn assert_well_formed(xml: &str) {
    let mut stack: Vec<String> = Vec::new();
    let mut rest = xml;
    while let Some(lt) = rest.find('<') {
        rest = &rest[lt + 1..];
        if rest.starts_with('?') || rest.starts_with('!') {
            rest = &rest[rest.find('>').expect("unterminated <? or <!") + 1..];
            continue;
        }
        let closing = rest.starts_with('/');
        if closing {
            rest = &rest[1..];
        }
        let gt = rest.find('>').expect("unterminated tag");
        let inner = &rest[..gt];
        rest = &rest[gt + 1..];
        let self_closing = inner.ends_with('/');
        let name_end = inner
            .find(|c: char| c.is_whitespace() || c == '/')
            .unwrap_or(inner.len());
        let name = inner[..name_end].to_string();
        if closing {
            let top = stack.pop().expect("close with empty stack");
            assert_eq!(top, name, "mismatched </{name}> (expected </{top}>)");
        } else if !self_closing {
            stack.push(name);
        }
    }
    assert!(stack.is_empty(), "unclosed tags: {stack:?}");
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
