use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::HashMap;

use crate::coord::{Coord, GroupArtifact};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Packaging {
    Jar,
    Pom,
    War,
    Aar,
    Bundle,
    Other,
}

impl Packaging {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("jar").trim() {
            "" | "jar" => Self::Jar,
            "pom" => Self::Pom,
            "war" => Self::War,
            "aar" => Self::Aar,
            "bundle" => Self::Bundle,
            _ => Self::Other,
        }
    }

    pub fn has_jar(self) -> bool {
        matches!(self, Self::Jar | Self::Bundle)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    Compile,
    Provided,
    Runtime,
    Test,
    System,
    Import,
}

impl Scope {
    pub fn parse(raw: Option<&str>) -> Self {
        match raw.unwrap_or("compile").trim() {
            "compile" | "" => Self::Compile,
            "provided" => Self::Provided,
            "runtime" => Self::Runtime,
            "test" => Self::Test,
            "system" => Self::System,
            "import" => Self::Import,
            _ => Self::Compile,
        }
    }

    /// Should this dep be on the compile classpath of the consumer?
    pub fn on_main_classpath(self) -> bool {
        matches!(self, Self::Compile | Self::Provided | Self::System)
    }

    /// Should this dep be on the runtime classpath?
    pub fn on_runtime_classpath(self) -> bool {
        matches!(self, Self::Compile | Self::Runtime)
    }

    /// Should this dep be on the test classpath?
    pub fn on_test_classpath(self) -> bool {
        !matches!(self, Self::Import)
    }
}

#[derive(Debug, Clone)]
pub struct Dependency {
    pub group: String,
    pub artifact: String,
    pub version: Option<String>,
    pub scope: Scope,
    pub optional: bool,
    pub classifier: Option<String>,
    pub r#type: Option<String>,
    pub exclusions: Vec<GroupArtifact>,
}

impl Dependency {
    pub fn ga(&self) -> GroupArtifact {
        GroupArtifact::new(self.group.clone(), self.artifact.clone())
    }
}

/// An "effective" POM: parent chain merged, properties expanded, deps collected.
#[derive(Debug, Clone)]
pub struct EffectivePom {
    pub coord: Coord,
    pub packaging: Packaging,
    pub dependencies: Vec<Dependency>,
    pub managed: HashMap<GroupArtifact, ManagedDep>,
    pub properties: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ManagedDep {
    pub version: String,
    pub scope: Scope,
    pub exclusions: Vec<GroupArtifact>,
}

// ----------------------- raw XML deserialization ----------------------------

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct RawProject {
    #[serde(default)]
    pub group_id: Option<String>,
    pub artifact_id: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub packaging: Option<String>,
    pub parent: Option<RawParent>,
    #[serde(default)]
    pub properties: HashMap<String, String>,
    #[serde(default)]
    pub dependencies: RawDependencies,
    #[serde(default)]
    pub dependency_management: Option<RawDependencyManagement>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawParent {
    pub group_id: String,
    pub artifact_id: String,
    pub version: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct RawDependencies {
    #[serde(default, rename = "dependency")]
    pub items: Vec<RawDependency>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawDependency {
    pub group_id: String,
    pub artifact_id: String,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    #[serde(default)]
    pub optional: Option<String>,
    #[serde(default)]
    pub classifier: Option<String>,
    #[serde(default, rename = "type")]
    pub r#type: Option<String>,
    #[serde(default)]
    pub exclusions: Option<RawExclusions>,
}

#[derive(Debug, Deserialize, Default)]
pub struct RawExclusions {
    #[serde(default, rename = "exclusion")]
    pub items: Vec<RawExclusion>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawExclusion {
    pub group_id: String,
    pub artifact_id: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct RawDependencyManagement {
    #[serde(default)]
    pub dependencies: RawDependencies,
}

pub fn parse_raw(xml: &str) -> Result<RawProject> {
    quick_xml::de::from_str::<RawProject>(xml).context("failed to parse POM XML")
}

// --------------------------- merge helpers ----------------------------------

/// Merge parent chain (root-most first → child last) into an EffectivePom.
/// Each child overrides parent's same-key properties / managed deps; deps
/// accumulate (deduped by GA, child wins).
pub fn build_effective(chain: Vec<RawProject>) -> Result<EffectivePom> {
    if chain.is_empty() {
        anyhow::bail!("empty POM chain");
    }

    let mut properties: HashMap<String, String> = HashMap::new();
    let mut managed: HashMap<GroupArtifact, ManagedDep> = HashMap::new();
    let mut deps_by_ga: HashMap<GroupArtifact, Dependency> = HashMap::new();
    let mut deps_order: Vec<GroupArtifact> = Vec::new();

    for raw in chain.iter() {
        for (k, v) in &raw.properties {
            properties.insert(k.clone(), v.clone());
        }
        if let Some(dm) = &raw.dependency_management {
            for d in &dm.dependencies.items {
                managed.insert(
                    GroupArtifact::new(d.group_id.clone(), d.artifact_id.clone()),
                    ManagedDep {
                        version: d.version.clone().unwrap_or_default(),
                        scope: Scope::parse(d.scope.as_deref()),
                        exclusions: collect_exclusions(d.exclusions.as_ref()),
                    },
                );
            }
        }
        for d in &raw.dependencies.items {
            let ga = GroupArtifact::new(d.group_id.clone(), d.artifact_id.clone());
            let dep = Dependency {
                group: d.group_id.clone(),
                artifact: d.artifact_id.clone(),
                version: d.version.clone(),
                scope: Scope::parse(d.scope.as_deref()),
                optional: matches!(d.optional.as_deref(), Some("true")),
                classifier: d.classifier.clone(),
                r#type: d.r#type.clone(),
                exclusions: collect_exclusions(d.exclusions.as_ref()),
            };
            if !deps_by_ga.contains_key(&ga) {
                deps_order.push(ga.clone());
            }
            deps_by_ga.insert(ga, dep);
        }
    }

    // Effective coord comes from the leaf (last in chain).
    let leaf = chain.last().unwrap();
    let group = leaf
        .group_id
        .clone()
        .or_else(|| leaf.parent.as_ref().map(|p| p.group_id.clone()))
        .ok_or_else(|| anyhow::anyhow!("POM has no groupId and no parent"))?;
    let artifact = leaf
        .artifact_id
        .clone()
        .ok_or_else(|| anyhow::anyhow!("POM has no artifactId"))?;
    let version = leaf
        .version
        .clone()
        .or_else(|| leaf.parent.as_ref().map(|p| p.version.clone()))
        .ok_or_else(|| anyhow::anyhow!("POM has no version and no parent"))?;
    let coord = Coord::new(group.clone(), artifact.clone(), version.clone());

    // Inject built-in project.* properties (non-overriding — user props win).
    properties
        .entry("project.groupId".into())
        .or_insert(group.clone());
    properties
        .entry("project.artifactId".into())
        .or_insert(artifact);
    properties
        .entry("project.version".into())
        .or_insert(version.clone());
    properties
        .entry("pom.version".into())
        .or_insert(version.clone());
    properties.entry("version".into()).or_insert(version);
    if let Some(p) = &leaf.parent {
        properties
            .entry("project.parent.groupId".into())
            .or_insert(p.group_id.clone());
        properties
            .entry("project.parent.artifactId".into())
            .or_insert(p.artifact_id.clone());
        properties
            .entry("project.parent.version".into())
            .or_insert(p.version.clone());
    }

    let dependencies: Vec<Dependency> = deps_order
        .into_iter()
        .map(|ga| {
            let mut d = deps_by_ga.remove(&ga).unwrap();
            // Apply <dependencyManagement> for unspecified versions.
            if d.version.as_deref().unwrap_or("").is_empty() {
                if let Some(m) = managed.get(&ga) {
                    d.version = Some(m.version.clone());
                }
            }
            // Expand ${...} in version, version managed, classifier.
            if let Some(v) = &d.version {
                d.version = Some(expand(v, &properties));
            }
            d.classifier = d.classifier.map(|c| expand(&c, &properties));
            d
        })
        .collect();

    let packaging = Packaging::parse(leaf.packaging.as_deref());

    Ok(EffectivePom {
        coord,
        packaging,
        dependencies,
        managed,
        properties,
    })
}

fn collect_exclusions(raw: Option<&RawExclusions>) -> Vec<GroupArtifact> {
    raw.map(|e| {
        e.items
            .iter()
            .map(|x| GroupArtifact::new(x.group_id.clone(), x.artifact_id.clone()))
            .collect()
    })
    .unwrap_or_default()
}

/// Bounded property expansion. Unresolved `${...}` is left literal.
pub fn expand(input: &str, props: &HashMap<String, String>) -> String {
    const MAX_DEPTH: u8 = 16;
    let mut cur = input.to_string();
    for _ in 0..MAX_DEPTH {
        let mut out = String::with_capacity(cur.len());
        let mut rest = cur.as_str();
        let mut changed = false;
        while let Some(i) = rest.find("${") {
            out.push_str(&rest[..i]);
            let tail = &rest[i + 2..];
            if let Some(end) = tail.find('}') {
                let key = &tail[..end];
                match props.get(key) {
                    Some(v) => {
                        out.push_str(v);
                        changed = true;
                    }
                    None => {
                        out.push_str("${");
                        out.push_str(key);
                        out.push('}');
                    }
                }
                rest = &tail[end + 1..];
            } else {
                out.push_str("${");
                rest = tail;
                break;
            }
        }
        out.push_str(rest);
        if !changed {
            return out;
        }
        cur = out;
    }
    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_minimal_pom() {
        let xml = r#"<?xml version="1.0"?>
<project>
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0.0</version>
  <dependencies>
    <dependency>
      <groupId>org.apache.commons</groupId>
      <artifactId>commons-lang3</artifactId>
      <version>3.14.0</version>
    </dependency>
  </dependencies>
</project>"#;
        let raw = parse_raw(xml).unwrap();
        let eff = build_effective(vec![raw]).unwrap();
        assert_eq!(eff.coord.group, "com.example");
        assert_eq!(eff.coord.artifact, "app");
        assert_eq!(eff.coord.version, "1.0.0");
        assert_eq!(eff.dependencies.len(), 1);
        assert_eq!(eff.dependencies[0].artifact, "commons-lang3");
        assert_eq!(eff.dependencies[0].version.as_deref(), Some("3.14.0"));
    }

    #[test]
    fn property_expansion() {
        let mut props = HashMap::new();
        props.insert("foo.version".into(), "1.2.3".into());
        assert_eq!(expand("${foo.version}", &props), "1.2.3");
        assert_eq!(expand("v=${foo.version}-RC", &props), "v=1.2.3-RC");
        assert_eq!(expand("${unknown}", &props), "${unknown}");
    }

    #[test]
    fn parse_pom_with_unknown_sections() {
        // Mirrors org.jetbrains:annotations:13.0 — has <build>, <licenses>,
        // <properties> with dotted keys. We must ignore unknown sections and
        // still extract groupId/artifactId/version + properties.
        let xml = r#"<?xml version="1.0"?>
<project>
  <modelVersion>4.0.0</modelVersion>
  <groupId>org.jetbrains</groupId>
  <artifactId>annotations</artifactId>
  <version>13.0</version>
  <licenses><license><name>Apache 2</name></license></licenses>
  <properties>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
  <build><plugins><plugin><artifactId>x</artifactId><version>1</version></plugin></plugins></build>
</project>"#;
        let raw = parse_raw(xml).unwrap();
        assert_eq!(raw.artifact_id.as_deref(), Some("annotations"));
        assert_eq!(
            raw.properties
                .get("project.build.sourceEncoding")
                .map(String::as_str),
            Some("UTF-8")
        );
    }

    #[test]
    fn parse_real_annotations_pom() {
        let xml = std::fs::read_to_string("/tmp/annotations.pom").unwrap();
        match parse_raw(&xml) {
            Ok(p) => assert_eq!(p.artifact_id.as_deref(), Some("annotations")),
            Err(e) => panic!("annotations.pom failed to parse: {e}"),
        }
    }

    #[test]
    fn dependency_management_supplies_version() {
        let xml = r#"<?xml version="1.0"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0.0</version>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>org.apache.commons</groupId>
        <artifactId>commons-lang3</artifactId>
        <version>3.14.0</version>
      </dependency>
    </dependencies>
  </dependencyManagement>
  <dependencies>
    <dependency>
      <groupId>org.apache.commons</groupId>
      <artifactId>commons-lang3</artifactId>
    </dependency>
  </dependencies>
</project>"#;
        let raw = parse_raw(xml).unwrap();
        let eff = build_effective(vec![raw]).unwrap();
        assert_eq!(eff.dependencies[0].version.as_deref(), Some("3.14.0"));
    }

    /// Fixture-driven corpus: parse a variety of real-world-shaped POMs and
    /// assert each one parses without error. Each fixture exercises a
    /// different combination of POM features the parser must tolerate
    /// (licenses, scm, distributionManagement, build/plugins, dotted
    /// properties, nested exclusions, BOM imports, parent).
    #[test]
    fn parse_corpus_real_world_shapes() {
        // (name, xml) pairs — the name is included in panic messages so a
        // failure points at the specific fixture.
        let corpus: &[(&str, &str)] = &[
            // 1. Library POM with <licenses> + <scm> + <developers>
            //    (shape mirrors org.slf4j:slf4j-api).
            (
                "licenses_and_scm",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>org.slf4j</groupId>
  <artifactId>slf4j-api</artifactId>
  <version>2.0.13</version>
  <packaging>jar</packaging>
  <name>SLF4J API Module</name>
  <description>The slf4j API</description>
  <url>http://www.slf4j.org</url>
  <licenses>
    <license>
      <name>MIT License</name>
      <url>http://www.opensource.org/licenses/mit-license.php</url>
      <distribution>repo</distribution>
    </license>
  </licenses>
  <scm>
    <connection>scm:git:https://github.com/qos-ch/slf4j.git</connection>
    <developerConnection>scm:git:https://github.com/qos-ch/slf4j.git</developerConnection>
    <url>https://github.com/qos-ch/slf4j</url>
    <tag>v_2.0.13</tag>
  </scm>
  <developers>
    <developer>
      <id>ceki</id>
      <name>Ceki Gulcu</name>
    </developer>
  </developers>
</project>"#,
            ),
            // 2. POM with <distributionManagement> + <build><plugins> +
            //    <properties> with dotted keys.
            (
                "dist_mgmt_and_build_plugins",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example.tools</groupId>
  <artifactId>publisher</artifactId>
  <version>2.5.1</version>
  <properties>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
    <maven.compiler.source>17</maven.compiler.source>
    <maven.compiler.target>17</maven.compiler.target>
    <jackson.version>2.17.0</jackson.version>
  </properties>
  <distributionManagement>
    <repository>
      <id>ossrh</id>
      <name>OSSRH Releases</name>
      <url>https://oss.sonatype.org/service/local/staging/deploy/maven2/</url>
    </repository>
    <snapshotRepository>
      <id>ossrh</id>
      <url>https://oss.sonatype.org/content/repositories/snapshots</url>
    </snapshotRepository>
  </distributionManagement>
  <build>
    <plugins>
      <plugin>
        <groupId>org.apache.maven.plugins</groupId>
        <artifactId>maven-compiler-plugin</artifactId>
        <version>3.11.0</version>
        <configuration>
          <source>${maven.compiler.source}</source>
          <target>${maven.compiler.target}</target>
        </configuration>
      </plugin>
      <plugin>
        <groupId>org.apache.maven.plugins</groupId>
        <artifactId>maven-surefire-plugin</artifactId>
        <version>3.2.5</version>
      </plugin>
    </plugins>
  </build>
  <dependencies>
    <dependency>
      <groupId>com.fasterxml.jackson.core</groupId>
      <artifactId>jackson-databind</artifactId>
      <version>${jackson.version}</version>
    </dependency>
  </dependencies>
</project>"#,
            ),
            // 3. POM with nested <exclusions> on a transitive dep.
            (
                "nested_exclusions",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example</groupId>
  <artifactId>web-app</artifactId>
  <version>0.4.2</version>
  <dependencies>
    <dependency>
      <groupId>org.springframework.boot</groupId>
      <artifactId>spring-boot-starter-web</artifactId>
      <version>3.2.5</version>
      <exclusions>
        <exclusion>
          <groupId>org.springframework.boot</groupId>
          <artifactId>spring-boot-starter-tomcat</artifactId>
        </exclusion>
        <exclusion>
          <groupId>org.springframework.boot</groupId>
          <artifactId>spring-boot-starter-logging</artifactId>
        </exclusion>
      </exclusions>
    </dependency>
    <dependency>
      <groupId>org.springframework.boot</groupId>
      <artifactId>spring-boot-starter-jetty</artifactId>
      <version>3.2.5</version>
    </dependency>
  </dependencies>
</project>"#,
            ),
            // 4. POM that imports a BOM via <dependencyManagement> + scope=import.
            (
                "bom_import",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <groupId>com.example.bom-consumer</groupId>
  <artifactId>service</artifactId>
  <version>1.0.0</version>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>org.springframework.boot</groupId>
        <artifactId>spring-boot-dependencies</artifactId>
        <version>3.2.5</version>
        <type>pom</type>
        <scope>import</scope>
      </dependency>
      <dependency>
        <groupId>com.fasterxml.jackson</groupId>
        <artifactId>jackson-bom</artifactId>
        <version>2.17.0</version>
        <type>pom</type>
        <scope>import</scope>
      </dependency>
    </dependencies>
  </dependencyManagement>
  <dependencies>
    <dependency>
      <groupId>org.springframework.boot</groupId>
      <artifactId>spring-boot-starter</artifactId>
    </dependency>
    <dependency>
      <groupId>com.fasterxml.jackson.core</groupId>
      <artifactId>jackson-databind</artifactId>
    </dependency>
  </dependencies>
</project>"#,
            ),
            // 5. Child POM with <parent>, optional + classifier + type deps.
            (
                "parent_and_classifier",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent>
    <groupId>org.springframework.boot</groupId>
    <artifactId>spring-boot-starter-parent</artifactId>
    <version>3.2.5</version>
    <relativePath/>
  </parent>
  <groupId>com.example</groupId>
  <artifactId>child-module</artifactId>
  <version>1.0.0-SNAPSHOT</version>
  <dependencies>
    <dependency>
      <groupId>org.example</groupId>
      <artifactId>native-helper</artifactId>
      <version>1.0.0</version>
      <classifier>linux-x86_64</classifier>
      <type>so</type>
    </dependency>
    <dependency>
      <groupId>org.projectlombok</groupId>
      <artifactId>lombok</artifactId>
      <version>1.18.32</version>
      <optional>true</optional>
      <scope>provided</scope>
    </dependency>
  </dependencies>
</project>"#,
            ),
            // 6. Big shape: parent + properties (dotted) + dependencyManagement
            //    + dependencies with exclusions + build/plugins + scm +
            //    distributionManagement + licenses, all together. This is the
            //    kind of POM Spring/Quarkus modules ship.
            (
                "kitchen_sink",
                r#"<?xml version="1.0" encoding="UTF-8"?>
<project xmlns="http://maven.apache.org/POM/4.0.0">
  <modelVersion>4.0.0</modelVersion>
  <parent>
    <groupId>com.example.platform</groupId>
    <artifactId>platform-parent</artifactId>
    <version>5.0.0</version>
  </parent>
  <groupId>com.example.platform</groupId>
  <artifactId>platform-core</artifactId>
  <version>5.0.0</version>
  <packaging>jar</packaging>
  <licenses>
    <license>
      <name>Apache License, Version 2.0</name>
      <url>https://www.apache.org/licenses/LICENSE-2.0.txt</url>
    </license>
  </licenses>
  <scm>
    <url>https://github.com/example/platform</url>
    <connection>scm:git:git@github.com:example/platform.git</connection>
  </scm>
  <distributionManagement>
    <repository>
      <id>internal</id>
      <url>https://repo.example.com/releases</url>
    </repository>
  </distributionManagement>
  <properties>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
    <project.reporting.outputEncoding>UTF-8</project.reporting.outputEncoding>
    <netty.version>4.1.108.Final</netty.version>
    <guava.version>33.1.0-jre</guava.version>
  </properties>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>io.netty</groupId>
        <artifactId>netty-bom</artifactId>
        <version>${netty.version}</version>
        <type>pom</type>
        <scope>import</scope>
      </dependency>
      <dependency>
        <groupId>com.google.guava</groupId>
        <artifactId>guava</artifactId>
        <version>${guava.version}</version>
      </dependency>
    </dependencies>
  </dependencyManagement>
  <dependencies>
    <dependency>
      <groupId>com.google.guava</groupId>
      <artifactId>guava</artifactId>
      <exclusions>
        <exclusion>
          <groupId>com.google.code.findbugs</groupId>
          <artifactId>jsr305</artifactId>
        </exclusion>
      </exclusions>
    </dependency>
    <dependency>
      <groupId>io.netty</groupId>
      <artifactId>netty-handler</artifactId>
    </dependency>
  </dependencies>
  <build>
    <plugins>
      <plugin>
        <groupId>org.apache.maven.plugins</groupId>
        <artifactId>maven-jar-plugin</artifactId>
        <version>3.4.1</version>
      </plugin>
    </plugins>
  </build>
</project>"#,
            ),
        ];

        for (name, xml) in corpus {
            match parse_raw(xml) {
                Ok(_) => {}
                Err(e) => panic!("corpus fixture `{name}` failed to parse: {e}"),
            }
        }
    }

    /// Spot-check that fields from the trickier fixtures actually round-trip
    /// through `parse_raw` — a corpus that swallows everything is no test.
    #[test]
    fn parse_corpus_field_extraction() {
        // BOM import: dependencyManagement should produce a dep with
        // scope=import and type=pom.
        let bom_xml = r#"<?xml version="1.0"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>svc</artifactId>
  <version>1.0.0</version>
  <dependencyManagement>
    <dependencies>
      <dependency>
        <groupId>org.springframework.boot</groupId>
        <artifactId>spring-boot-dependencies</artifactId>
        <version>3.2.5</version>
        <type>pom</type>
        <scope>import</scope>
      </dependency>
    </dependencies>
  </dependencyManagement>
</project>"#;
        let raw = parse_raw(bom_xml).unwrap();
        let dm = raw
            .dependency_management
            .expect("dependencyManagement present");
        assert_eq!(dm.dependencies.items.len(), 1);
        let d = &dm.dependencies.items[0];
        assert_eq!(d.artifact_id, "spring-boot-dependencies");
        assert_eq!(d.scope.as_deref(), Some("import"));
        assert_eq!(d.r#type.as_deref(), Some("pom"));

        // Nested exclusions: assert both exclusions parsed.
        let excl_xml = r#"<?xml version="1.0"?>
<project>
  <groupId>com.example</groupId>
  <artifactId>app</artifactId>
  <version>1.0.0</version>
  <dependencies>
    <dependency>
      <groupId>org.springframework.boot</groupId>
      <artifactId>spring-boot-starter-web</artifactId>
      <version>3.2.5</version>
      <exclusions>
        <exclusion>
          <groupId>org.springframework.boot</groupId>
          <artifactId>spring-boot-starter-tomcat</artifactId>
        </exclusion>
        <exclusion>
          <groupId>org.springframework.boot</groupId>
          <artifactId>spring-boot-starter-logging</artifactId>
        </exclusion>
      </exclusions>
    </dependency>
  </dependencies>
</project>"#;
        let raw = parse_raw(excl_xml).unwrap();
        let dep = &raw.dependencies.items[0];
        let excl = dep.exclusions.as_ref().expect("exclusions present");
        assert_eq!(excl.items.len(), 2);
        assert_eq!(excl.items[0].artifact_id, "spring-boot-starter-tomcat");
        assert_eq!(excl.items[1].artifact_id, "spring-boot-starter-logging");

        // Parent element + dotted-key property.
        let parent_xml = r#"<?xml version="1.0"?>
<project>
  <parent>
    <groupId>org.springframework.boot</groupId>
    <artifactId>spring-boot-starter-parent</artifactId>
    <version>3.2.5</version>
  </parent>
  <artifactId>child</artifactId>
  <properties>
    <project.build.sourceEncoding>UTF-8</project.build.sourceEncoding>
  </properties>
</project>"#;
        let raw = parse_raw(parent_xml).unwrap();
        let parent = raw.parent.expect("parent present");
        assert_eq!(parent.group_id, "org.springframework.boot");
        assert_eq!(parent.artifact_id, "spring-boot-starter-parent");
        assert_eq!(parent.version, "3.2.5");
        assert_eq!(
            raw.properties
                .get("project.build.sourceEncoding")
                .map(String::as_str),
            Some("UTF-8"),
        );
    }
}
