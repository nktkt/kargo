use criterion::{black_box, criterion_group, criterion_main, Criterion};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Package {
    name: String,
    version: String,
    url: String,
    dependencies: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Lockfile {
    packages: Vec<Package>,
}

fn build_packages() -> Lockfile {
    let packages: Vec<Package> = (0..100)
        .map(|i| Package {
            name: format!("pkg-{}", i),
            version: format!("1.{}.{}", i % 10, i),
            url: format!("https://repo.example.com/pkg-{}/jar", i),
            dependencies: (0..3)
                .map(|j| format!("pkg-{}", (i + j + 1) % 100))
                .collect(),
        })
        .collect();
    Lockfile { packages }
}

fn bench_toml_serialize(c: &mut Criterion) {
    let lockfile = build_packages();
    c.bench_function("toml_serialize_100_packages", |b| {
        b.iter(|| {
            let s = toml::to_string_pretty(black_box(&lockfile)).unwrap();
            black_box(s);
        });
    });
}

fn bench_toml_deserialize(c: &mut Criterion) {
    let lockfile = build_packages();
    let serialized = toml::to_string_pretty(&lockfile).unwrap();
    c.bench_function("toml_deserialize_100_packages", |b| {
        b.iter(|| {
            let parsed: Lockfile = toml::from_str(black_box(&serialized)).unwrap();
            black_box(parsed);
        });
    });
}

criterion_group!(benches, bench_toml_serialize, bench_toml_deserialize);
criterion_main!(benches);
