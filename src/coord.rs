use anyhow::{anyhow, bail, Result};
use once_cell::sync::Lazy;
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::fmt;

// Maven coordinate component validation. Defends against POM-driven path
// traversal: a malicious POM declaring groupId="../../etc" would otherwise
// escape ~/.kargo/cache/maven/ via Coord::relative_path → Path::join.
static GROUP_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z0-9_-]([A-Za-z0-9_.-]*[A-Za-z0-9_-])?$").unwrap());
static ARTIFACT_ID_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z0-9_][A-Za-z0-9_.-]*$").unwrap());
static VERSION_RE: Lazy<Regex> =
    Lazy::new(|| Regex::new(r"^[A-Za-z0-9_.+][A-Za-z0-9_.+-]*$").unwrap());

pub fn validate_component(field: &str, value: &str) -> Result<()> {
    if value.is_empty() {
        bail!("{field} must not be empty");
    }
    if value.len() > 256 {
        bail!("{field} exceeds 256 chars");
    }
    if value.contains("..") {
        bail!("{field} contains forbidden sequence `..`: {value:?}");
    }
    if value.contains('/') || value.contains('\\') || value.contains('\0') {
        bail!("{field} contains path separator or NUL: {value:?}");
    }
    let re = match field {
        "groupId" => &*GROUP_ID_RE,
        "artifactId" => &*ARTIFACT_ID_RE,
        "version" => &*VERSION_RE,
        other => bail!("unknown coord field: {other}"),
    };
    if !re.is_match(value) {
        bail!("{field} {value:?} is not a valid Maven coordinate component");
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd)]
pub struct GroupArtifact {
    pub group: String,
    pub artifact: String,
}

impl GroupArtifact {
    pub fn new(group: impl Into<String>, artifact: impl Into<String>) -> Self {
        Self {
            group: group.into(),
            artifact: artifact.into(),
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        let (g, a) = s
            .split_once(':')
            .ok_or_else(|| anyhow!("expected `group:artifact`, got `{s}`"))?;
        if g.is_empty() || a.is_empty() {
            return Err(anyhow!("empty group or artifact in `{s}`"));
        }
        Ok(Self::new(g, a))
    }
}

impl fmt::Display for GroupArtifact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.group, self.artifact)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Ord, PartialOrd, Serialize, Deserialize)]
pub struct Coord {
    pub group: String,
    pub artifact: String,
    pub version: String,
}

impl Coord {
    pub fn new(
        group: impl Into<String>,
        artifact: impl Into<String>,
        version: impl Into<String>,
    ) -> Self {
        Self {
            group: group.into(),
            artifact: artifact.into(),
            version: version.into(),
        }
    }

    pub fn ga(&self) -> GroupArtifact {
        GroupArtifact::new(self.group.clone(), self.artifact.clone())
    }

    /// Parse `group:artifact@version` (lockfile) or `group:artifact:version` (CLI).
    pub fn parse(s: &str) -> Result<Self> {
        if let Some((ga, v)) = s.rsplit_once('@') {
            let ga = GroupArtifact::parse(ga)?;
            return Ok(Self::new(ga.group, ga.artifact, v));
        }
        let parts: Vec<&str> = s.splitn(3, ':').collect();
        if parts.len() != 3 {
            return Err(anyhow!(
                "expected `group:artifact:version` or `group:artifact@version`, got `{s}`"
            ));
        }
        Ok(Self::new(parts[0], parts[1], parts[2]))
    }

    /// Validate every component is a safe Maven coordinate (no `..`, no path sep).
    pub fn validate(&self) -> Result<()> {
        validate_component("groupId", &self.group)?;
        validate_component("artifactId", &self.artifact)?;
        validate_component("version", &self.version)?;
        Ok(())
    }

    /// Maven Central path: org/example/foo/1.0/foo-1.0.jar.
    /// Validates components first; returns an error on malicious input.
    pub fn relative_path(&self, extension: &str, classifier: Option<&str>) -> Result<String> {
        self.validate()?;
        if let Some(c) = classifier {
            validate_component("artifactId", c)?;
        }
        let group_path = self.group.replace('.', "/");
        let suffix = match classifier {
            Some(c) => format!("-{c}"),
            None => String::new(),
        };
        Ok(format!(
            "{group_path}/{artifact}/{version}/{artifact}-{version}{suffix}.{extension}",
            artifact = self.artifact,
            version = self.version,
            suffix = suffix,
        ))
    }

    pub fn lock_ref(&self) -> String {
        format!("{}:{}@{}", self.group, self.artifact, self.version)
    }
}

impl fmt::Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}:{}", self.group, self.artifact, self.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_colon_form() {
        let c = Coord::parse("io.ktor:ktor-server-core:2.3.12").unwrap();
        assert_eq!(c.group, "io.ktor");
        assert_eq!(c.artifact, "ktor-server-core");
        assert_eq!(c.version, "2.3.12");
    }

    #[test]
    fn parse_at_form() {
        let c = Coord::parse("io.ktor:ktor-server-core@2.3.12").unwrap();
        assert_eq!(c.version, "2.3.12");
    }

    #[test]
    fn relative_path_basic() {
        let c = Coord::new("io.ktor", "ktor-server-core", "2.3.12");
        assert_eq!(
            c.relative_path("jar", None).unwrap(),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12.jar"
        );
        assert_eq!(
            c.relative_path("pom", None).unwrap(),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12.pom"
        );
        assert_eq!(
            c.relative_path("jar", Some("sources")).unwrap(),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12-sources.jar"
        );
    }

    #[test]
    fn lock_ref() {
        let c = Coord::new("a", "b", "1.0");
        assert_eq!(c.lock_ref(), "a:b@1.0");
    }

    #[test]
    fn rejects_path_traversal_in_group() {
        let c = Coord::new("../../etc", "x", "1.0");
        assert!(c.relative_path("jar", None).is_err());
    }

    #[test]
    fn rejects_path_traversal_in_artifact() {
        let c = Coord::new("a", "../etc/passwd", "1.0");
        assert!(c.relative_path("jar", None).is_err());
    }

    #[test]
    fn rejects_path_traversal_in_version() {
        let c = Coord::new("a", "b", "../../1.0");
        assert!(c.relative_path("jar", None).is_err());
    }

    #[test]
    fn rejects_slash_in_group() {
        let c = Coord::new("a/b", "x", "1.0");
        assert!(c.relative_path("jar", None).is_err());
    }

    #[test]
    fn accepts_real_world_underscored_artifact() {
        // org.scala-lang:scala-library_2.13:2.13.12 — must not be rejected.
        let c = Coord::new("org.scala-lang", "scala-library_2.13", "2.13.12");
        assert!(c.relative_path("jar", None).is_ok());
    }

    #[test]
    fn accepts_snapshot_version() {
        let c = Coord::new("a", "b", "1.0-SNAPSHOT");
        assert!(c.relative_path("jar", None).is_ok());
    }
}
