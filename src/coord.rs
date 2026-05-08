use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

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

    /// Maven Central path: org/example/foo/1.0/foo-1.0.jar
    pub fn relative_path(&self, extension: &str, classifier: Option<&str>) -> String {
        let group_path = self.group.replace('.', "/");
        let suffix = match classifier {
            Some(c) => format!("-{c}"),
            None => String::new(),
        };
        format!(
            "{group_path}/{artifact}/{version}/{artifact}-{version}{suffix}.{extension}",
            artifact = self.artifact,
            version = self.version,
            suffix = suffix,
        )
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
            c.relative_path("jar", None),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12.jar"
        );
        assert_eq!(
            c.relative_path("pom", None),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12.pom"
        );
        assert_eq!(
            c.relative_path("jar", Some("sources")),
            "io/ktor/ktor-server-core/2.3.12/ktor-server-core-2.3.12-sources.jar"
        );
    }

    #[test]
    fn lock_ref() {
        let c = Coord::new("a", "b", "1.0");
        assert_eq!(c.lock_ref(), "a:b@1.0");
    }
}
