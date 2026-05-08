//! Criterion benchmark for POM XML parsing.
//!
//! `kargo` is a binary-only crate, so we can't import its internal
//! `parse_raw` from a benchmark. Instead, we measure `quick_xml`
//! deserialization speed directly on the fixture POMs, using a
//! minimal mirror of the fields kargo cares about.

use criterion::{black_box, criterion_group, criterion_main, Criterion};
use serde::Deserialize;

/// Minimal mirror of kargo's raw POM project shape — just enough
/// to exercise `quick_xml`'s deserializer end-to-end.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawProject {
    #[allow(dead_code)]
    group_id: Option<String>,
    #[allow(dead_code)]
    artifact_id: Option<String>,
    #[allow(dead_code)]
    version: Option<String>,
}

const SIMPLE: &str = include_str!("../tests/fixtures/poms/simple.xml");
const WITH_BOM: &str = include_str!("../tests/fixtures/poms/with-bom.xml");
const WITH_DEPS: &str = include_str!("../tests/fixtures/poms/with-deps.xml");
const WITH_MANAGEMENT: &str = include_str!("../tests/fixtures/poms/with-management.xml");
const WITH_PARENT: &str = include_str!("../tests/fixtures/poms/with-parent.xml");
const WITH_PROPERTIES: &str = include_str!("../tests/fixtures/poms/with-properties.xml");
const POM_PACKAGING: &str = include_str!("../tests/fixtures/poms/pom-packaging.xml");

const FIXTURES: &[(&str, &str)] = &[
    ("simple", SIMPLE),
    ("with-bom", WITH_BOM),
    ("with-deps", WITH_DEPS),
    ("with-management", WITH_MANAGEMENT),
    ("with-parent", WITH_PARENT),
    ("with-properties", WITH_PROPERTIES),
    ("pom-packaging", POM_PACKAGING),
];

fn parse_pom(xml: &str) -> RawProject {
    // Strip a UTF-8 BOM if present — quick_xml's deserializer does not
    // handle leading BOMs gracefully.
    let xml = xml.strip_prefix('\u{feff}').unwrap_or(xml);
    quick_xml::de::from_str(xml).expect("fixture should parse")
}

fn bench_pom_parse(c: &mut Criterion) {
    let mut group = c.benchmark_group("pom_parse");
    for (name, xml) in FIXTURES {
        group.bench_function(*name, |b| {
            b.iter(|| parse_pom(black_box(xml)));
        });
    }
    group.finish();
}

criterion_group!(benches, bench_pom_parse);
criterion_main!(benches);
