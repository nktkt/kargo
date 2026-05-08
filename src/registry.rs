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

pub struct Registry {
    pub base_url: String,
    pub client: Client,
}

impl Registry {
    pub fn new(base_url: impl Into<String>) -> Result<Self> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .context("failed to build HTTP client")?;
        Ok(Self {
            base_url: base_url.into().trim_end_matches('/').to_string(),
            client,
        })
    }

    pub fn central() -> Result<Self> {
        Self::new(DEFAULT_REPO)
    }

    fn url(&self, coord: &Coord, ext: &str, classifier: Option<&str>) -> String {
        format!("{}/{}", self.base_url, coord.relative_path(ext, classifier))
    }

    /// Fetch a POM file. Cached locally; verified by SHA-1 sidecar when present.
    pub async fn fetch_pom(&self, coord: &Coord) -> Result<String> {
        let path = cache::artifact_path(coord, "pom", None)?;
        if let Ok(s) = tokio::fs::read_to_string(&path).await {
            return Ok(s);
        }
        if let Some(parent) = path.parent() {
            cache::ensure_dir(parent).await?;
        }
        let url = self.url(coord, "pom", None);
        let body = self.fetch_text(&url).await?;
        // Verify sha1 if available; non-fatal if sidecar missing.
        if let Ok(expected) = self.fetch_sha1(coord, "pom", None).await {
            verify_sha1(&expected, body.as_bytes())
                .with_context(|| format!("sha1 mismatch for {url}"))?;
        }
        tokio::fs::write(&path, &body).await?;
        Ok(body)
    }

    pub async fn fetch_jar(&self, coord: &Coord) -> Result<std::path::PathBuf> {
        let path = cache::artifact_path(coord, "jar", None)?;
        if path.exists() {
            return Ok(path);
        }
        if let Some(parent) = path.parent() {
            cache::ensure_dir(parent).await?;
        }
        let url = self.url(coord, "jar", None);
        let bytes = self.fetch_bytes(&url).await?;
        if let Ok(expected) = self.fetch_sha1(coord, "jar", None).await {
            verify_sha1(&expected, &bytes).with_context(|| format!("sha1 mismatch for {url}"))?;
        }
        tokio::fs::write(&path, &bytes).await?;
        Ok(path)
    }

    pub async fn fetch_sha1(
        &self,
        coord: &Coord,
        ext: &str,
        classifier: Option<&str>,
    ) -> Result<String> {
        let url = format!("{}.sha1", self.url(coord, ext, classifier));
        let raw = self.fetch_text(&url).await?;
        Ok(parse_sha1_sidecar(&raw))
    }

    async fn fetch_text(&self, url: &str) -> Result<String> {
        let resp = self
            .client
            .get(url)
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
            .client
            .get(url)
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
