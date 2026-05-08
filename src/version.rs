use anyhow::{bail, Result};

/// Maven version requirement. v0.2 supports soft requirements and SNAPSHOT.
/// Brackets/parens (ranges) and metaversions (LATEST/RELEASE) are rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionReq {
    /// A literal exact-recommendation, e.g. "1.2.3".
    Soft(String),
    /// A SNAPSHOT version, e.g. "1.0-SNAPSHOT". The `base` is everything
    /// before "-SNAPSHOT" — used to compose the timestamped resolved form
    /// "1.0-<timestamp>-<buildNumber>" from a repo's maven-metadata.xml.
    Snapshot { base: String },
}

impl VersionReq {
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            bail!("empty version requirement");
        }
        if trimmed.starts_with('[') || trimmed.starts_with('(') || trimmed.contains(',') {
            bail!(
                "version ranges are not supported in v0.2 (got `{raw}`); \
                use a single version like `1.2.3` or `1.2.3-SNAPSHOT`"
            );
        }
        if matches!(trimmed, "LATEST" | "RELEASE") {
            bail!("metaversions LATEST/RELEASE are not supported (got `{raw}`)");
        }
        if let Some(base) = trimmed.strip_suffix("-SNAPSHOT") {
            if base.is_empty() {
                bail!("SNAPSHOT requires a base version, got `{raw}`");
            }
            return Ok(Self::Snapshot {
                base: base.to_string(),
            });
        }
        Ok(Self::Soft(trimmed.to_string()))
    }

    /// The version string as it appears in kargo.toml / a POM. For SNAPSHOT
    /// returns "{base}-SNAPSHOT"; this is the literal artifact version on
    /// most repos. Repos that publish timestamped uniqueVersions require an
    /// extra maven-metadata.xml lookup (planned, but not v0.2 default).
    pub fn version(&self) -> String {
        match self {
            Self::Soft(v) => v.clone(),
            Self::Snapshot { base } => format!("{base}-SNAPSHOT"),
        }
    }

    pub fn raw(&self) -> String {
        self.version()
    }

    pub fn is_snapshot(&self) -> bool {
        matches!(self, Self::Snapshot { .. })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_ok() {
        let v = VersionReq::parse("1.2.3").unwrap();
        assert_eq!(v.version(), "1.2.3");
        assert!(!v.is_snapshot());
    }

    #[test]
    fn snapshot_ok() {
        let v = VersionReq::parse("1.0-SNAPSHOT").unwrap();
        assert!(v.is_snapshot());
        assert_eq!(v.raw(), "1.0-SNAPSHOT");
        match v {
            VersionReq::Snapshot { base } => assert_eq!(base, "1.0"),
            _ => panic!("expected Snapshot"),
        }
    }

    #[test]
    fn snapshot_with_qualifier() {
        let v = VersionReq::parse("2.0.0.Final-SNAPSHOT").unwrap();
        assert!(v.is_snapshot());
    }

    #[test]
    fn snapshot_alone_rejected() {
        assert!(VersionReq::parse("-SNAPSHOT").is_err());
    }

    #[test]
    fn range_rejected() {
        assert!(VersionReq::parse("[1.0,2.0)").is_err());
        assert!(VersionReq::parse("(,2.0]").is_err());
        assert!(VersionReq::parse("1.0,2.0").is_err());
    }

    #[test]
    fn metaversion_rejected() {
        assert!(VersionReq::parse("LATEST").is_err());
        assert!(VersionReq::parse("RELEASE").is_err());
    }

    #[test]
    fn empty_rejected() {
        assert!(VersionReq::parse("").is_err());
        assert!(VersionReq::parse("   ").is_err());
    }
}
