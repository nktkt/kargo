use anyhow::{anyhow, Context, Result};
use reqwest::Client;
use sha1::{Digest as Sha1Digest, Sha1};
use sha2::Sha256;
use std::path::Path;

use crate::cache;
use crate::coord::Coord;

pub const DEFAULT_REPO: &str = "https://repo1.maven.org/maven2";
pub const USER_AGENT: &str = concat!(
    "kargo/",
    env!("CARGO_PKG_VERSION"),
    " (+https://github.com/nktkt/kargo)"
);

/// Authentication scheme for a `[[repositories]]` entry.
#[derive(Debug, Clone, Default)]
pub enum Credential {
    #[default]
    None,
    Bearer(String),
    Basic {
        user: String,
        pass: String,
    },
}

impl Credential {
    /// Parse the auth string from kargo.toml: `env:VAR`, `basic:user:pass`,
    /// `none`, or absent. The `repo_name` is used to derive the
    /// `KARGO_REPO_<NAME>_TOKEN` override variable name.
    pub fn parse(spec: Option<&str>, repo_name: &str) -> Result<Self> {
        // CLI override env var unconditionally wins.
        let override_key = format!(
            "KARGO_REPO_{}_TOKEN",
            repo_name.to_uppercase().replace('-', "_")
        );
        if let Ok(token) = std::env::var(&override_key) {
            return Ok(token_to_credential(&token));
        }
        match spec {
            None | Some("") | Some("none") => Ok(Credential::None),
            Some(s) if s.starts_with("env:") => {
                let var = &s[4..];
                let token = std::env::var(var).map_err(|_| {
                    anyhow!("auth env var `{var}` is not set (referenced from repo `{repo_name}`)")
                })?;
                Ok(token_to_credential(&token))
            }
            Some(s) if s.starts_with("basic:") => {
                let rest = &s[6..];
                let (u, p) = rest
                    .split_once(':')
                    .ok_or_else(|| anyhow!("basic auth must be `basic:user:pass`, got `{s}`"))?;
                Ok(Credential::Basic {
                    user: u.into(),
                    pass: p.into(),
                })
            }
            Some(other) => Err(anyhow!(
                "unknown auth scheme `{other}` — expected `env:VAR`, `basic:user:pass`, or `none`"
            )),
        }
    }
}

fn token_to_credential(value: &str) -> Credential {
    if let Some((u, p)) = value.split_once(':') {
        Credential::Basic {
            user: u.into(),
            pass: p.into(),
        }
    } else {
        Credential::Bearer(value.into())
    }
}

pub struct Registry {
    pub base_url: String,
    pub client: Client,
    pub credential: Credential,
    pub serves_snapshots: bool,
}

impl Registry {
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        Self::new_with_auth(base_url, Credential::None, false)
    }

    pub fn new_with_auth(
        base_url: impl Into<String>,
        credential: Credential,
        serves_snapshots: bool,
    ) -> Result<Self> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .context("failed to build HTTP client")?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client,
            credential,
            serves_snapshots,
        })
    }

    pub fn central() -> Result<Self> {
        Self::new(DEFAULT_REPO)
    }

    fn apply_auth(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match &self.credential {
            Credential::None => req,
            Credential::Bearer(t) => req.bearer_auth(t),
            Credential::Basic { user, pass } => req.basic_auth(user, Some(pass)),
        }
    }

    fn url(&self, coord: &Coord, ext: &str, classifier: Option<&str>) -> Result<String> {
        let rel = coord.relative_path(ext, classifier)?;
        Ok(format!("{}/{}", self.base_url, rel))
    }

    /// Fetch a POM file. Cached locally; verified by SHA-1 sidecar when present.
    /// For SNAPSHOT versions on a snapshots-enabled repo, resolves via
    /// maven-metadata.xml first.
    pub async fn fetch_pom(&self, coord: &Coord) -> Result<String> {
        let resolved = if self.serves_snapshots && coord.version.ends_with("-SNAPSHOT") {
            self.resolve_snapshot(coord).await.unwrap_or(coord.clone())
        } else {
            coord.clone()
        };
        let path = cache::artifact_path(&resolved, "pom", None)?;
        if let Ok(s) = tokio::fs::read_to_string(&path).await {
            return Ok(s);
        }
        let url = self.url(&resolved, "pom", None)?;
        let body = self.fetch_text(&url).await?;
        // Verify sha1 if available; non-fatal if sidecar missing.
        if let Ok(expected) = self.fetch_sha1(&resolved, "pom", None).await {
            verify_sha1(&expected, body.as_bytes())
                .with_context(|| format!("sha1 mismatch for {url}"))?;
        }
        cache::atomic_write(&path, body.clone().into_bytes()).await?;
        Ok(body)
    }

    /// Fetch a JAR. Returns (path, sha256) — the sha256 is computed locally
    /// over the verified bytes and surfaced to lockfile generation.
    pub async fn fetch_jar(&self, coord: &Coord) -> Result<(std::path::PathBuf, String)> {
        self.fetch_jar_classified(coord, None).await
    }

    /// Fetch a JAR with optional classifier (e.g. "all" for fat JARs, "sources").
    pub async fn fetch_jar_classified(
        &self,
        coord: &Coord,
        classifier: Option<&str>,
    ) -> Result<(std::path::PathBuf, String)> {
        let resolved = if self.serves_snapshots && coord.version.ends_with("-SNAPSHOT") {
            self.resolve_snapshot(coord).await.unwrap_or(coord.clone())
        } else {
            coord.clone()
        };
        let path = cache::artifact_path(&resolved, "jar", classifier)?;
        if path.exists() {
            let bytes = tokio::fs::read(&path).await?;
            return Ok((path, sha256_hex(&bytes)));
        }
        let url = self.url(&resolved, "jar", classifier)?;
        let bytes = self.fetch_bytes(&url).await?;
        if let Ok(expected) = self.fetch_sha1(&resolved, "jar", classifier).await {
            verify_sha1(&expected, &bytes).with_context(|| format!("sha1 mismatch for {url}"))?;
        }
        let sha = sha256_hex(&bytes);
        cache::atomic_write(&path, bytes).await?;
        Ok((path, sha))
    }

    /// Resolve a `-SNAPSHOT` coord to its timestamped uniqueVersion by fetching
    /// `maven-metadata.xml`. On 404 or parse failure, returns the original coord
    /// (some private repos serve snapshots at the literal path).
    pub async fn resolve_snapshot(&self, coord: &Coord) -> Result<Coord> {
        if !coord.version.ends_with("-SNAPSHOT") {
            return Ok(coord.clone());
        }
        let group_path = coord.group.replace('.', "/");
        let url = format!(
            "{}/{}/{}/{}/maven-metadata.xml",
            self.base_url, group_path, coord.artifact, coord.version
        );
        let xml = match self.fetch_text(&url).await {
            Ok(s) => s,
            Err(_) => return Ok(coord.clone()),
        };
        let resolved = parse_snapshot_metadata(&xml).unwrap_or_else(|| coord.version.clone());
        Ok(Coord::new(
            coord.group.clone(),
            coord.artifact.clone(),
            resolved,
        ))
    }

    pub async fn fetch_sha1(
        &self,
        coord: &Coord,
        ext: &str,
        classifier: Option<&str>,
    ) -> Result<String> {
        let url = format!("{}.sha1", self.url(coord, ext, classifier)?);
        let raw = self.fetch_text(&url).await?;
        Ok(parse_sha1_sidecar(&raw))
    }

    async fn fetch_text(&self, url: &str) -> Result<String> {
        let resp = self
            .apply_auth(self.client.get(url))
            .send()
            .await
            .with_context(|| format!("GET {url} failed"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(anyhow!("{} returned HTTP {}", url, status));
        }
        Ok(resp.text().await?)
    }

    async fn fetch_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self
            .apply_auth(self.client.get(url))
            .send()
            .await
            .with_context(|| format!("GET {url} failed"))?;
        let status = resp.status();
        if !status.is_success() {
            return Err(anyhow!("{} returned HTTP {}", url, status));
        }
        Ok(resp.bytes().await?.to_vec())
    }
}

/// Parse Maven `maven-metadata.xml` for SNAPSHOT resolution. Returns the
/// resolved timestamped version (e.g. "1.0-20240115.123045-3") or None if
/// the XML doesn't carry a snapshotVersions block.
fn parse_snapshot_metadata(xml: &str) -> Option<String> {
    use serde::Deserialize;
    #[derive(Deserialize)]
    struct Metadata {
        versioning: Versioning,
    }
    #[derive(Deserialize)]
    struct Versioning {
        #[serde(default, rename = "snapshotVersions")]
        snapshot_versions: SnapshotVersions,
    }
    #[derive(Deserialize, Default)]
    struct SnapshotVersions {
        #[serde(default, rename = "snapshotVersion")]
        entries: Vec<SnapshotVersion>,
    }
    #[derive(Deserialize)]
    struct SnapshotVersion {
        #[serde(default)]
        extension: Option<String>,
        value: String,
    }
    let parsed: Metadata = quick_xml::de::from_str(xml).ok()?;
    parsed
        .versioning
        .snapshot_versions
        .entries
        .into_iter()
        .find(|s| s.extension.as_deref() == Some("jar"))
        .map(|s| s.value)
}

pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    hex::encode(h.finalize())
}

pub fn parse_sha1_sidecar(raw: &str) -> String {
    // Sidecars are usually a bare 40-char hex; sometimes "<hex>  <filename>".
    raw.split_whitespace().next().unwrap_or("").to_lowercase()
}

pub fn verify_sha1(expected: &str, bytes: &[u8]) -> Result<()> {
    let actual = sha1_hex(bytes);
    if expected.eq_ignore_ascii_case(&actual) {
        Ok(())
    } else {
        Err(anyhow!("sha1 mismatch: expected {expected}, got {actual}"))
    }
}

pub async fn read_or_hash_file(path: &Path) -> Result<(Vec<u8>, String)> {
    let bytes = tokio::fs::read(path).await?;
    let sha = sha256_hex(&bytes);
    Ok((bytes, sha))
}
