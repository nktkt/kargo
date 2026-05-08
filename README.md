<div align="center">

# 🦀 kargo

**A fast, modern build tool and package manager for Kotlin.**
*Inspired by [Cargo](https://doc.rust-lang.org/cargo/) and [Bun](https://bun.sh) — written in Rust.*

[![status](https://img.shields.io/badge/status-experimental-orange)](#status)
[![license](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
[![rust](https://img.shields.io/badge/built%20with-Rust-dea584)](https://www.rust-lang.org/)

</div>

---

## Why kargo?

Building Kotlin today means choosing between two giants:

- **Gradle** — extraordinarily powerful, but slow to start, complex to debug, and built on a Groovy/Kotlin DSL that conflates configuration with execution.
- **Maven** — stable and predictable, but verbose, XML-heavy, and ill-suited to modern multi-module / multi-platform workflows.

**kargo** takes a different bet: that Kotlin developers want what Rust developers already have — a single, opinionated, blazingly fast tool with a one-line manifest, a real lockfile, and zero JVM warm-up before the build even starts.

```bash
$ kargo new hello && cd hello
$ kargo add io.ktor:ktor-server-core:2.3.12
$ kargo run
```

That's it. No `settings.gradle.kts`. No `build.gradle.kts`. No wrapper scripts. No daemon you have to remember to kill.

## Goals

1. **Fast cold start.** kargo is a native binary (no JVM to boot). Distributed via Homebrew, Cargo, and prebuilt releases.
2. **Boring manifests.** A single `kargo.toml` per package. Declarative first; escape hatches second.
3. **Real lockfiles.** Reproducible, content-addressed dependency resolution against Maven Central and custom registries.
4. **Incremental by default.** Talk to the Kotlin compiler daemon directly; skip Gradle's task-graph overhead.
5. **Multiplatform-aware.** First-class support for JVM, Android, Native, and JS targets — without inventing a new universe.
6. **Interoperable.** Read existing Gradle/Maven projects well enough to import dependencies and migrate gradually.

## Non-goals

- **Replacing Gradle's plugin ecosystem on day one.** kargo aims at the 80% case (libraries, services, CLIs). Heavy customizations stay in Gradle until kargo grows up.
- **Inventing a new artifact format.** kargo publishes to Maven Central using the same POM/JAR conventions everyone already understands.
- **A general-purpose task runner.** kargo builds Kotlin. Use `make`, `just`, or your CI for everything else.

## Status

> 🚧 v0.4 — kargo fmt/check, [publish], workspaces, version catalog import.

What works today:

- ✅ `kargo new` / `kargo init` — project scaffolding with `kargo.toml` and `src/main/kotlin` layout
- ✅ `kargo add` / `kargo remove` — manifest editing
- ✅ `kargo clean` — removes `target/` and `.kargo/` caches
- ✅ `kargo install` — Maven Central resolver, BFS + nearest-wins mediation, `kargo.lock`
- ✅ `kargo build` — invokes `kotlinc`, produces an executable JAR
- ✅ `kargo run` — auto-installs on first run, builds, then `java -jar`
- ✅ `kargo test` — compiles tests, runs JUnit 5 console launcher
- ✅ `kargo build --watch` / `run --watch` / `test --watch` — file-watching rebuild loop
- ✅ Incremental rebuild — `Fresh` short-circuit skips unchanged work
- ✅ SNAPSHOT version support — resolves `-SNAPSHOT` artifacts from configured repositories
- ✅ Lockfile sha256 — content-addressed integrity checks in `kargo.lock`
- ✅ Path-traversal hardening — archive extraction rejects unsafe entry paths
- ✅ `kargo build --force` / `-f` — bypass incremental skip
- ✅ `kargo import` — convert build.gradle.kts → kargo.toml
- ✅ `kargo test <pattern> --tag <tag> --method Class#method` — advanced filters
- ✅ Fingerprint-based incremental — catches source deletion, classpath swaps
- ✅ miette diagnostics — Cargo-style file/line/column on kargo.toml errors
- ✅ Concurrent install lock — fd-lock advisory; safe shared cache
- ✅ `kargo fmt` / `kargo check` — ktlint + detekt, auto-fetched from Maven Central
- ✅ `kargo build --release` — produces JAR, sources JAR, and pom.xml for publishing
- ✅ `[publish]` and `[workspace]` tables in kargo.toml
- ✅ Custom registry auth — `auth = "env:VAR"` Bearer/Basic
- ✅ SNAPSHOT resolution via maven-metadata.xml
- ✅ Gradle version catalog (`libs.versions.toml`) in `kargo import`
- 🔮 GPG signing & Maven Central upload — planned for v0.5

## Quickstart

### Install (from source)

```bash
git clone https://github.com/nktkt/kargo.git
cd kargo
cargo install --path .
```

Prebuilt binaries and a Homebrew tap are tracked in [Roadmap → v0.2](./ROADMAP.md).

### Create a project

```bash
kargo new my-app
cd my-app
kargo run
```

This creates:

```
my-app/
├── kargo.toml
├── .gitignore
└── src/
    ├── main/kotlin/Main.kt
    └── test/kotlin/
```

### `kargo.toml` example

```toml
[package]
name = "my-app"
version = "0.1.0"
kotlin = "2.0.20"
jvm_target = "17"
edition = "2024"

[dependencies]
"io.ktor:ktor-server-core" = "2.3.12"
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"

[dev-dependencies]
"org.junit.jupiter:junit-jupiter" = "5.10.2"

[[repositories]]
name = "central"
url  = "https://repo.maven.apache.org/maven2"
```

### Quickstart — watch mode

```bash
kargo build --watch
```

### Quickstart — import from Gradle

```bash
cd existing-gradle-project/
kargo import
kargo run
```

### Quickstart — publish-ready artifacts

```bash
# Add [publish] to kargo.toml then:
kargo build --release
ls target/release/  # foo.jar  foo-0.1.0-sources.jar  foo-0.1.0.pom
```

## How it compares

| | **kargo** | Gradle | Maven |
|---|---|---|---|
| Cold start | ~10 ms (native)[^cold-start] | 2–10 s (JVM + daemon) | 1–3 s |
| Manifest format | TOML | Kotlin/Groovy DSL | XML |
| Lockfile | yes (default) | opt-in | no |
| Plugin ecosystem | minimal (by design) | huge | mature |
| Multiplatform | first-class | first-class | limited |
| Written in | Rust | Java/Groovy | Java |

[^cold-start]: incremental no-op rebuild: <100ms with `Fresh` short-circuit; first-build still pays kotlinc JVM startup until the daemon lands in v0.3.

## Roadmap

See [ROADMAP.md](./ROADMAP.md) for the phased plan:

- **v0.1** — manifest, resolver, JVM build, lockfile
- **v0.2** — incremental compilation, test runner, prebuilt binaries
- **v0.3** — multiplatform (JVM + Native), Gradle import
- **v0.4** — publish to Maven Central, plugin API sketch
- **v1.0** — production-ready for libraries and services

## Contributing

Early-stage projects need early-stage feedback. Issues, design discussions, and pull requests are all welcome — please see [CONTRIBUTING.md](./CONTRIBUTING.md). The codebase is small and approachable.

If you want to help but don't know where to start, look for issues tagged `good-first-issue` or open one describing what you'd like to build.

## License

Dual-licensed under either of:

- Apache License, Version 2.0 ([LICENSE-APACHE](./LICENSE-APACHE))
- MIT license ([LICENSE-MIT](./LICENSE-MIT))

at your option.

## Acknowledgements

kargo stands on the shoulders of giants:

- [**Cargo**](https://github.com/rust-lang/cargo) for showing how good a build tool can feel.
- [**Bun**](https://bun.sh) for proving that "fast" isn't a tradeoff.
- [**Kotlin**](https://kotlinlang.org/) for being a language worth building tools for.
