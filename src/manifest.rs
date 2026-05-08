use anyhow::{Context, Result};
use miette::{Diagnostic, NamedSource, SourceSpan};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use thiserror::Error;

pub const MANIFEST_FILE: &str = "kargo.toml";

/// Cargo-style diagnostic for a malformed kargo.toml — points at the exact byte
/// span returned by `toml::de::Error::span()` and renders with miette's pretty
/// reporter.
#[derive(Error, Diagnostic, Debug, Clone)]
#[error("failed to parse {path}")]
#[diagnostic(code(kargo::manifest::parse))]
pub struct ManifestParseError {
    pub path: String,
    #[source_code]
    pub src: NamedSource<String>,
    #[label("{kind}")]
    pub at: SourceSpan,
    pub kind: String,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Manifest {
    #[serde(default)]
    pub package: Package,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default, rename = "dev-dependencies")]
    pub dev_dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub repositories: Vec<Repository>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub publish: Option<PublishMetadata>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workspace: Option<Workspace>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub tools: BTreeMap<String, String>,
}

#[derive(Debug, Serialize, Deserialize, Default, Clone)]
pub struct PublishMetadata {
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    /// SPDX license identifier (Apache-2.0, MIT, BSD-3-Clause, GPL-3.0, MPL-2.0).
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub scm: Option<String>,
    #[serde(default)]
    pub developers: Vec<Developer>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Developer {
    pub name: String,
    #[serde(default)]
    pub email: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Workspace {
    pub members: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Default)]
pub struct Package {
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default = "default_kotlin")]
    pub kotlin: String,
    #[serde(default)]
    pub jvm_target: Option<String>,
    #[serde(default)]
    pub edition: Option<String>,
}

fn default_version() -> String {
    "0.0.0".into()
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Repository {
    pub name: String,
    pub url: String,
    /// Auth string: "env:VAR_NAME", "basic:user:pass", or "none" (default).
    #[serde(default)]
    pub auth: Option<String>,
    /// If true, the repo serves SNAPSHOT artifacts (resolves via maven-metadata.xml).
    #[serde(default)]
    pub snapshots: bool,
}

fn default_kotlin() -> String {
    "2.0.20".into()
}

impl Manifest {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join(MANIFEST_FILE);
        let raw = std::fs::read_to_string(&path)
            .with_context(|| format!("failed to read {}", path.display()))?;
        let path_str = path.display().to_string();
        toml::from_str::<Self>(&raw).map_err(|e| {
            let span = e.span().unwrap_or(0..0);
            let kind = e.message().to_string();
            anyhow::Error::new(ManifestParseError {
                path: path_str.clone(),
                src: NamedSource::new(path_str, raw),
                at: span.into(),
                kind,
            })
        })
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        let path = dir.join(MANIFEST_FILE);
        let raw = toml::to_string_pretty(self).context("failed to serialize manifest")?;
        std::fs::write(&path, raw)
            .with_context(|| format!("failed to write {}", path.display()))?;
        Ok(())
    }
}
