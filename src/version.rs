use anyhow::{bail, Result};

/// Maven version requirement. v0.1 supports only "soft" requirements
/// (a recommended exact version). Brackets/parens trigger
/// [`VersionReqError::UnsupportedRange`].
#[derive(Debug, Clone)]
pub enum VersionReq {
    Soft(String),
}

impl VersionReq {
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            bail!("empty version requirement");
        }
        if trimmed.starts_with('[') || trimmed.starts_with('(') || trimmed.contains(',') {
            bail!(
                "version ranges are not supported in v0.1 (got `{raw}`); \
                use a single version like `1.2.3`"
            );
        }
        Ok(Self::Soft(trimmed.to_string()))
    }

    pub fn version(&self) -> &str {
        match self {
            Self::Soft(v) => v,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_ok() {
        let v = VersionReq::parse("1.2.3").unwrap();
        assert_eq!(v.version(), "1.2.3");
    }

    #[test]
    fn range_rejected() {
        assert!(VersionReq::parse("[1.0,2.0)").is_err());
        assert!(VersionReq::parse("(,2.0]").is_err());
        assert!(VersionReq::parse("1.0,2.0").is_err());
    }

    #[test]
    fn empty_rejected() {
        assert!(VersionReq::parse("").is_err());
        assert!(VersionReq::parse("   ").is_err());
    }
}
