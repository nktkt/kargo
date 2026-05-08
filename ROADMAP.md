# Roadmap

This document tracks the phased plan for kargo. Dates are aspirational; correctness and ergonomics come first.

Legend: ✅ done · 🚧 in progress · 🔮 planned · ❓ under discussion

---

## v0.1 — "It builds Kotlin"

**Theme:** the smallest end-to-end loop that earns the name *build tool*.

| Area | Item | Status |
|---|---|---|
| CLI | `new`, `init`, `add`, `remove`, `clean` subcommands | ✅ |
| Manifest | `kargo.toml` schema (package, dependencies, repositories) | ✅ |
| Resolver | Maven Central HTTP client, POM parsing, transitive closure | 🚧 |
| Resolver | Lockfile (`kargo.lock`) with content hashes | 🔮 |
| Cache | Content-addressed cache at `~/.kargo/cache` | 🔮 |
| Build | Invoke `kotlinc` (one-shot, no daemon) and produce a JAR | 🔮 |
| Build | `kargo run` for binary targets | 🔮 |
| DX | Friendly error messages with file/line context | 🔮 |

**Exit criteria:** a fresh user can `kargo new`, add a Maven dependency, `kargo run`, and see "Hello, world" — on macOS and Linux.

---

## v0.2 — "It builds fast"

**Theme:** make iteration speed competitive with `bun` for JS.

| Area | Item | Status |
|---|---|---|
| Build | Incremental rebuild via mtime check | ✅ |
| Build | Kotlin compiler daemon (deferred — design doc at `docs/daemon-protocol.md`) | 🔮 |
| Build | True per-file incremental compilation (still whole-package) | 🔮 |
| Cache | Atomic writes for cache files | ✅ |
| Cache | Lockfile sha256 population | ✅ |
| Resolver | SNAPSHOT version parsing (resolution best-effort) | ✅ |
| Resolver | Stdlib classpath dedup | ✅ |
| Resolver | Resolver mediation fixes | ✅ |
| Security | Path-traversal hardening | ✅ |
| Test | `kargo test <pattern>` regex filter | 🔮 |
| Test | JUnit 5 advanced filters (`--include-tag`, `--method`) | 🔮 |
| Distrib | Prebuilt binaries via GitHub Actions release workflow (workflow ready, activates on tag) | ✅ |
| Distrib | Homebrew formula template | ✅ |
| DX | `--watch` mode (notify-debouncer-mini) | ✅ |
| DX | Watch mode `--clear` flag | 🔮 |
| Perf | criterion benchmark suite (`parser_bench`, `resolver_bench`) | ✅ |

**Exit criteria:** a small library rebuilds incrementally in under 500 ms; full clean build beats Gradle on a no-cache run.

---

## v0.3 — "It speaks the ecosystem"

**Theme:** stop being an island.

| Area | Item | Status |
|---|---|---|
| Import | `kargo import` reads `build.gradle.kts` (single-string + triple-arg forms) | ✅ |
| DX | v0.2 review fixes: `--force` flag, source-deletion detection (fingerprint), watch storm prevention, miette diagnostics, file-locked install | ✅ |
| Test | Test filters: pattern, `--tag`, `--exclude-tag`, `--method` | ✅ |
| Registry | Custom registry schema in `kargo.toml` (auth field parsed) | ✅ |
| Registry | Custom registries with auth — schema parsed, header injection in v0.4 | 🚧 |
| Resolver | SNAPSHOT `maven-metadata` resolution — design doc + fixtures, parser in v0.4 | 🚧 |
| Build | Compiler daemon — design doc only | 🚧 |
| Build | Per-file fingerprint (still whole-package) | 🔮 |
| Multiplatform | JVM + Kotlin/Native targets (KMP, Native) | 🔮 |
| Multiplatform | Source-set hierarchy in `kargo.toml` (`[targets.jvm]`, `[targets.native]`) | 🔮 |
| Import | Read Gradle version catalogs (`libs.versions.toml`) | 🔮 |
| Android | ❓ Investigate AGP interop — likely deferred to v0.5+ | ❓ |

**Exit criteria:** an existing single-module Gradle library can be imported and built by kargo without manual editing.

---

## v0.4 — "It finishes the ecosystem story, then publishes"

**Theme:** finish the v0.3 partials, then close the loop — produce artifacts the rest of the JVM world can consume.

| Area | Item | Status |
|---|---|---|
| Registry | Custom registry auth header injection (`env:VAR`, `basic:user:pass`) | ✅ |
| Resolver | SNAPSHOT `maven-metadata.xml` resolution | ✅ |
| Import | Gradle version catalog (`libs.versions.toml`) reading in `kargo import` | ✅ |
| Quality | `kargo fmt` (ktlint integration) | ✅ |
| Quality | `kargo check` (detekt integration) | ✅ |
| Publish | `kargo build --release` produces sources JAR and `pom.xml` | ✅ |
| Publish | `[publish]` table in `kargo.toml` (description, url, license, scm, developers) | ✅ |
| Workspaces | `[workspace]` table — multi-module detection (build serially, no shared lock) | ✅ |
| Plugin API | `docs/plugins.md` (design only) | ✅ |
| Publish | Sign artifacts (GPG) | 🔮 |
| Publish | Upload to Maven Central via Sonatype | 🔮 |
| Publish | Javadoc JAR (needs dokka) | 🔮 |
| Workspaces | Workspace shared lockfile | 🔮 |
| Workspaces | Path dependencies between workspace members | 🔮 |
| Build | Compiler daemon (live impl) | 🔮 |
| Build | Per-source-file content fingerprint | 🔮 |
| Multiplatform | KMP / Native (deferred) | 🔮 |

**Exit criteria:** a real Kotlin library can be authored, tested, formatted, linted, and packaged (with sources JAR + POM) using only kargo. Maven Central upload lands in v0.5.

---

## v0.5 — "It publishes for real, and compiles fast"

**Theme:** ship the deferred v0.4 publish and performance items.

| Area | Item | Status |
|---|---|---|
| Build | Compiler daemon (live) | 🔮 |
| Publish | Maven Central upload (sign + stage + close) | 🔮 |
| Publish | Javadoc JAR via dokka | 🔮 |
| Workspaces | Workspace path deps + shared lockfile | 🔮 |
| Build | Per-source-file fingerprint | 🔮 |

**Exit criteria:** a real Kotlin library can be published to Maven Central end-to-end with `kargo publish`, and incremental rebuilds use a live compiler daemon.

---

## v1.0 — "It's boring"

**Theme:** stable, documented, trustworthy.

| Area | Item | Status |
|---|---|---|
| Stability | Frozen `kargo.toml` schema with versioned `edition` field | 🔮 |
| Stability | Compatibility guarantees for the CLI surface | 🔮 |
| Docs | Full reference manual at kargo-lang.org (or similar) | 🔮 |
| Docs | "Migrating from Gradle" guide | 🔮 |
| Test coverage | E2E tests across macOS, Linux, Windows | 🔮 |
| Adoption | Used in production by ≥3 unrelated open-source projects | 🔮 |

**Exit criteria:** kargo is the obvious default for new pure-Kotlin libraries and small services.

---

## Beyond v1.0 (under discussion)

- ❓ **Plugin ecosystem.** WASM plugins for build-time codegen, custom packagers, etc.
- ❓ **Android first-class support.** Probably requires a partnership with AGP or a custom resource pipeline.
- ❓ **Remote build cache.** Bazel-style content-addressed remote cache.
- ❓ **Workspace-aware monorepo features.** Affected-package detection, parallel test sharding.
- ❓ **Kotlin/Wasm and Kotlin/JS.** Once the multiplatform story stabilizes upstream.

## How to influence this roadmap

Open an issue describing your use case. We weigh roadmap items by:

1. Does it unblock real users from adopting kargo?
2. Is it foundational (resolver, lockfile) or additive (a nice-to-have)?
3. Can it be done well, or only badly? If only badly, defer.
