use anyhow::{anyhow, bail, Context, Result};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct CompileSpec {
    pub sources: Vec<PathBuf>,
    pub classpath: Vec<PathBuf>,
    pub output: PathBuf,
    pub include_runtime: bool,
    pub jvm_target: Option<String>,
    pub module_name: Option<String>,
    pub no_stdlib: bool,
    pub no_reflect: bool,
}

pub fn discover() -> Result<PathBuf> {
    if let Ok(custom) = std::env::var("KARGO_KOTLINC") {
        return Ok(PathBuf::from(custom));
    }
    // Look for kotlinc on PATH.
    let candidates = ["kotlinc", "kotlinc-jvm"];
    for name in candidates {
        if let Ok(out) = Command::new("which").arg(name).output() {
            if out.status.success() {
                let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !path.is_empty() {
                    return Ok(PathBuf::from(path));
                }
            }
        }
    }
    Err(anyhow!(
        "could not find kotlinc on PATH. \
         Install Kotlin (https://kotlinlang.org/docs/command-line.html) or set $KARGO_KOTLINC."
    ))
}

pub fn compile(spec: &CompileSpec) -> Result<()> {
    let kotlinc = discover()?;
    if let Some(parent) = spec.output.parent() {
        std::fs::create_dir_all(parent).ok();
    }

    let mut cmd = Command::new(&kotlinc);
    if !spec.classpath.is_empty() {
        cmd.arg("-classpath").arg(join_classpath(&spec.classpath));
    }
    cmd.arg("-d").arg(&spec.output);
    if spec.include_runtime {
        cmd.arg("-include-runtime");
    }
    if let Some(jt) = &spec.jvm_target {
        cmd.arg("-jvm-target").arg(jt);
    }
    if let Some(m) = &spec.module_name {
        cmd.arg("-module-name").arg(m);
    }
    if spec.no_stdlib {
        cmd.arg("-no-stdlib");
    }
    if spec.no_reflect {
        cmd.arg("-no-reflect");
    }
    for s in &spec.sources {
        cmd.arg(s);
    }

    let status = cmd
        .status()
        .with_context(|| format!("invoking kotlinc at {}", kotlinc.display()))?;
    if !status.success() {
        bail!("kotlinc exited with status {}", status);
    }
    Ok(())
}

pub fn join_classpath(paths: &[PathBuf]) -> String {
    let sep = if cfg!(windows) { ';' } else { ':' };
    paths
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(&sep.to_string())
}

pub fn collect_kt_sources(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if !dir.exists() {
        return Ok(out);
    }
    walk(dir, &mut out)?;
    Ok(out)
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else if path.extension().and_then(|s| s.to_str()) == Some("kt") {
            out.push(path);
        }
    }
    Ok(())
}
