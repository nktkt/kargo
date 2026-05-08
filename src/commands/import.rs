use anyhow::{anyhow, bail, Context, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};

use crate::manifest::{Manifest, Package, MANIFEST_FILE};
use crate::status;

// Top-level: `kotlin("jvm") version "2.0.20"` (with optional whitespace and apply false).
static KOTLIN_PLUGIN_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"kotlin\(\s*"jvm"\s*\)\s*version\s*"([^"]+)""#).unwrap());

// `version = "0.1.0"` at top level (or any line — best-effort).
static VERSION_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r#"(?m)^\s*version\s*=\s*"([^"]+)""#).unwrap());

// `jvmToolchain(17)`.
static JVM_TOOLCHAIN_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"jvmToolchain\s*\(\s*(\d+)\s*\)").unwrap());

// `<config>("group:artifact:version")` and `<config>("group", "artifact", "version")`.
static DEP_SINGLE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r#"(?m)^\s*(implementation|api|testImplementation|runtimeOnly|compileOnly)\s*\(\s*"([^:"]+):([^:"]+):([^"]+)"\s*\)"#,
    )
    .unwrap()
});
static DEP_TRIPLED_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(
        r#"(?m)^\s*(implementation|api|testImplementation|runtimeOnly|compileOnly)\s*\(\s*"([^"]+)"\s*,\s*"([^"]+)"\s*,\s*"([^"]+)"\s*\)"#,
    )
    .unwrap()
});

pub fn run(input: Option<&str>, force: bool) -> Result<()> {
    let cwd = env::current_dir()?;
    let path = match input {
        Some(p) => PathBuf::from(p),
        None => cwd.join("build.gradle.kts"),
    };
    if !path.exists() {
        bail!("not found: {}", path.display());
    }
    let target = cwd.join(MANIFEST_FILE);
    if target.exists() && !force {
        bail!(
            "{} already exists — use --force to overwrite",
            target.display()
        );
    }

    let src =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let stripped = strip_comments(&src);

    let kotlin_version = KOTLIN_PLUGIN_RE
        .captures(&stripped)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| "2.0.20".into());

    let project_version = VERSION_RE
        .captures(&stripped)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_else(|| "0.1.0".into());

    let jvm_target = JVM_TOOLCHAIN_RE
        .captures(&stripped)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str().to_string());

    let pkg_name = cwd
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("kargo-package")
        .to_string();

    let mut deps: BTreeMap<String, String> = BTreeMap::new();
    let mut dev_deps: BTreeMap<String, String> = BTreeMap::new();

    for cap in DEP_SINGLE_RE.captures_iter(&stripped) {
        record_dep(&mut deps, &mut dev_deps, &cap[1], &cap[2], &cap[3], &cap[4]);
    }
    for cap in DEP_TRIPLED_RE.captures_iter(&stripped) {
        record_dep(&mut deps, &mut dev_deps, &cap[1], &cap[2], &cap[3], &cap[4]);
    }

    // Warn on unsupported forms (libs.foo, kotlin("stdlib"), etc.).
    for line in stripped.lines() {
        let trimmed = line.trim_start();
        let starts_dep = [
            "implementation(",
            "api(",
            "testImplementation(",
            "runtimeOnly(",
            "compileOnly(",
        ]
        .iter()
        .any(|p| trimmed.starts_with(p));
        if starts_dep && !DEP_SINGLE_RE.is_match(line) && !DEP_TRIPLED_RE.is_match(line) {
            status::warn(format!("unsupported dependency form, skipped: {trimmed}"));
        }
    }

    let manifest = Manifest {
        package: Package {
            name: pkg_name.clone(),
            version: project_version,
            kotlin: kotlin_version,
            jvm_target,
            edition: Some("2024".into()),
        },
        dependencies: deps,
        dev_dependencies: dev_deps,
        repositories: Vec::new(),
    };
    manifest.save(&cwd)?;

    status::line(
        "Imported",
        console::Color::Green,
        format!(
            "{} → {} ({} deps, {} dev-deps)",
            path.display(),
            target.display(),
            manifest.dependencies.len(),
            manifest.dev_dependencies.len()
        ),
    );
    Ok(())
}

fn record_dep(
    deps: &mut BTreeMap<String, String>,
    dev_deps: &mut BTreeMap<String, String>,
    config: &str,
    group: &str,
    artifact: &str,
    version: &str,
) {
    let key = format!("{group}:{artifact}");
    let v = version.trim().to_string();
    match config {
        "testImplementation" => {
            dev_deps.insert(key, v);
        }
        // implementation, api, compileOnly, runtimeOnly all land in [dependencies]
        _ => {
            deps.insert(key, v);
        }
    }
}

/// Strip `//` line comments and `/* ... */` block comments. Imperfect
/// (won't handle strings containing `//` flawlessly) but adequate for v0.3
/// best-effort import.
fn strip_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let bytes = src.as_bytes();
    let mut i = 0;
    let mut in_string = false;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if in_string {
            out.push(c);
            if c == '\\' && i + 1 < bytes.len() {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if c == '"' {
                in_string = false;
            }
            i += 1;
            continue;
        }
        if c == '"' {
            in_string = true;
            out.push(c);
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < bytes.len() {
            let next = bytes[i + 1] as char;
            if next == '/' {
                while i < bytes.len() && bytes[i] != b'\n' {
                    i += 1;
                }
                continue;
            }
            if next == '*' {
                i += 2;
                while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
                i += 2;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

pub fn import_path(_path: &Path) -> Result<()> {
    Err(anyhow!("internal helper unused"))
}
