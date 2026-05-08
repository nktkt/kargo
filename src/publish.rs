//! POM generation and sources-JAR builder for `kargo build --release`.

use anyhow::{Context, Result};
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;
use zip::write::{FileOptions, ZipWriter};
use zip::CompressionMethod;

use crate::lockfile::Lockfile;
use crate::manifest::{Manifest, PublishMetadata};

/// Look up the canonical name and URL for an SPDX license identifier.
pub fn spdx_to_license(id: &str) -> Option<(&'static str, &'static str)> {
    Some(match id {
        "Apache-2.0" => (
            "Apache License, Version 2.0",
            "https://www.apache.org/licenses/LICENSE-2.0.txt",
        ),
        "MIT" => ("MIT License", "https://opensource.org/licenses/MIT"),
        "BSD-3-Clause" => (
            "BSD 3-Clause License",
            "https://opensource.org/licenses/BSD-3-Clause",
        ),
        "GPL-3.0" | "GPL-3.0-or-later" => (
            "GNU General Public License v3.0",
            "https://www.gnu.org/licenses/gpl-3.0.txt",
        ),
        "MPL-2.0" => (
            "Mozilla Public License 2.0",
            "https://www.mozilla.org/MPL/2.0/",
        ),
        _ => return None,
    })
}

/// Render a publishable pom.xml from kargo.toml + kargo.lock.
pub fn render_pom(manifest: &Manifest, lock: Option<&Lockfile>) -> String {
    let publish = manifest.publish.clone().unwrap_or_default();
    let group = publish
        .group
        .as_deref()
        .unwrap_or("local.kargo")
        .to_string();
    let name = manifest.package.name.clone();
    let version = manifest.package.version.clone();
    let description = publish.description.as_deref().unwrap_or(&name).to_string();
    let url = publish.url.as_deref().unwrap_or("").to_string();
    let scm = publish.scm.as_deref().unwrap_or("").to_string();

    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str("<project xmlns=\"http://maven.apache.org/POM/4.0.0\"\n");
    s.push_str("         xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\"\n");
    s.push_str("         xsi:schemaLocation=\"http://maven.apache.org/POM/4.0.0 http://maven.apache.org/xsd/maven-4.0.0.xsd\">\n");
    s.push_str("  <modelVersion>4.0.0</modelVersion>\n");
    s.push_str(&format!("  <groupId>{}</groupId>\n", xml_escape(&group)));
    s.push_str(&format!(
        "  <artifactId>{}</artifactId>\n",
        xml_escape(&name)
    ));
    s.push_str(&format!("  <version>{}</version>\n", xml_escape(&version)));
    s.push_str("  <packaging>jar</packaging>\n");
    s.push_str(&format!("  <name>{}</name>\n", xml_escape(&name)));
    s.push_str(&format!(
        "  <description>{}</description>\n",
        xml_escape(&description)
    ));
    if !url.is_empty() {
        s.push_str(&format!("  <url>{}</url>\n", xml_escape(&url)));
    }

    let license_id = publish.license.as_deref().unwrap_or("Apache-2.0");
    if let Some((lname, lurl)) = spdx_to_license(license_id) {
        s.push_str("  <licenses>\n");
        s.push_str("    <license>\n");
        s.push_str(&format!("      <name>{}</name>\n", xml_escape(lname)));
        s.push_str(&format!("      <url>{}</url>\n", xml_escape(lurl)));
        s.push_str("    </license>\n");
        s.push_str("  </licenses>\n");
    }

    if !scm.is_empty() {
        s.push_str("  <scm>\n");
        s.push_str(&format!(
            "    <connection>scm:git:{}.git</connection>\n",
            xml_escape(&scm)
        ));
        s.push_str(&format!(
            "    <developerConnection>scm:git:{}.git</developerConnection>\n",
            xml_escape(&scm)
        ));
        s.push_str(&format!("    <url>{}</url>\n", xml_escape(&scm)));
        s.push_str("  </scm>\n");
    }

    if !publish.developers.is_empty() {
        s.push_str("  <developers>\n");
        for dev in &publish.developers {
            s.push_str("    <developer>\n");
            s.push_str(&format!("      <name>{}</name>\n", xml_escape(&dev.name)));
            if let Some(email) = &dev.email {
                s.push_str(&format!("      <email>{}</email>\n", xml_escape(email)));
            }
            s.push_str("    </developer>\n");
        }
        s.push_str("  </developers>\n");
    }

    // Direct deps from manifest go into the POM. Lockfile drives transitive
    // resolution but the POM only declares direct deps (Maven convention).
    if !manifest.dependencies.is_empty() {
        s.push_str("  <dependencies>\n");
        for (key, ver) in &manifest.dependencies {
            if let Some((g, a)) = key.split_once(':') {
                s.push_str("    <dependency>\n");
                s.push_str(&format!("      <groupId>{}</groupId>\n", xml_escape(g)));
                s.push_str(&format!(
                    "      <artifactId>{}</artifactId>\n",
                    xml_escape(a)
                ));
                s.push_str(&format!("      <version>{}</version>\n", xml_escape(ver)));
                s.push_str("      <scope>compile</scope>\n");
                s.push_str("    </dependency>\n");
            }
        }
        for (key, ver) in &manifest.dev_dependencies {
            if let Some((g, a)) = key.split_once(':') {
                s.push_str("    <dependency>\n");
                s.push_str(&format!("      <groupId>{}</groupId>\n", xml_escape(g)));
                s.push_str(&format!(
                    "      <artifactId>{}</artifactId>\n",
                    xml_escape(a)
                ));
                s.push_str(&format!("      <version>{}</version>\n", xml_escape(ver)));
                s.push_str("      <scope>test</scope>\n");
                s.push_str("    </dependency>\n");
            }
        }
        s.push_str("  </dependencies>\n");
    }
    let _ = lock; // lockfile not used in v0.4 POM gen (direct deps only).
    s.push_str("</project>\n");
    s
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

/// Build a `-sources.jar` from src/main/kotlin/.
pub fn build_sources_jar(src_dir: &Path, output: &Path) -> Result<()> {
    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let file = File::create(output).with_context(|| format!("creating {}", output.display()))?;
    let mut zip = ZipWriter::new(file);
    let stored: FileOptions<()> =
        FileOptions::default().compression_method(CompressionMethod::Stored);
    let deflated: FileOptions<()> =
        FileOptions::default().compression_method(CompressionMethod::Deflated);

    zip.start_file("META-INF/MANIFEST.MF", stored)?;
    zip.write_all(b"Manifest-Version: 1.0\r\nCreated-By: kargo 0.4\r\n\r\n")?;

    if src_dir.exists() {
        for entry in WalkDir::new(src_dir).into_iter().filter_map(Result::ok) {
            let p = entry.path();
            if !p.is_file() || p.extension().and_then(|s| s.to_str()) != Some("kt") {
                continue;
            }
            let rel = p
                .strip_prefix(src_dir)?
                .to_string_lossy()
                .replace('\\', "/");
            zip.start_file(rel, deflated)?;
            let bytes = std::fs::read(p)?;
            zip.write_all(&bytes)?;
        }
    }
    zip.finish()?;
    Ok(())
}

/// Output path for the sources JAR.
pub fn sources_jar_path(target_dir: &Path, name: &str, version: &str) -> PathBuf {
    target_dir.join(format!("{name}-{version}-sources.jar"))
}

/// Output path for the POM.
pub fn pom_path(target_dir: &Path, name: &str, version: &str) -> PathBuf {
    target_dir.join(format!("{name}-{version}.pom"))
}

/// True iff there's enough metadata to make a meaningful publishable POM.
pub fn has_publish_metadata(manifest: &Manifest) -> bool {
    manifest.publish.is_some()
}

#[allow(dead_code)]
fn _unused(_: &PublishMetadata) {}
