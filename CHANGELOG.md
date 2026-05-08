# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.4.0] - 2026-05-08

### Added

- `kargo fmt` / `kargo fmt --check` — runs ktlint (auto-fetched from Maven
  Central, pinned 1.5.0).
- `kargo check` / `kargo check -W` — runs detekt (pinned 1.23.7), `-W`
  enables `--build-upon-default-config --fail-fast`.
- Custom registry auth: `[[repositories]] auth = "env:VAR"` /
  `"basic:user:pass"` / `"none"` actually injected into `reqwest` now
  (Bearer/Basic).
- SNAPSHOT resolution via `maven-metadata.xml` — for
  `[[repositories]] snapshots = true`, kargo fetches metadata and rewrites
  the URL to the timestamped uniqueVersion.
- `[publish]` table in `kargo.toml`: group, description, url, license
  (SPDX), scm, developers.
- `kargo build --release` produces three artifacts:
  `<name>-<version>.jar`, `<name>-<version>-sources.jar`,
  `<name>-<version>.pom` (Maven-compatible).
- `[workspace]` table for multi-module projects: `kargo build` and
  `kargo install` recurse through `members`.
- Gradle version catalog (`libs.versions.toml`) reading in `kargo import`
  — resolves `libs.foo.bar` to `(group, artifact, version)`.
- New `[tools]` table in `kargo.toml` (parsed; not yet used to override
  ktlint/detekt versions).
- **Examples**: `with-publish`, `workspace-multi-module`.
- **Docs**: `docs/v0.4-features.md`, `docs/publish-prep.md`,
  `docs/workspace.md`, `docs/fmt-and-check.md`,
  `docs/snapshot-resolution.md`, `docs/plugins.md` (design only).
- **Test fixtures**: `tests/fixtures/gradle/{simple-jvm-app, library,
  mixed-comments, with-version-catalog}`,
  `tests/fixtures/version-catalog/`.

### Changed

- **API**: `Manifest`, `Package` now derive `Default` (workspace roots have
  no `[package]`).
- **API**: `Registry::new_with_auth(base_url, Credential, serves_snapshots)`
  replaces the single-arg constructor's role; `Registry::new` still builds
  a no-auth Central client.
- Add `zip` crate dep (was previously dev-dep only via criterion); used
  for sources JAR.
- **API**: `commands::fmt::run(check: bool)` now accepts the `--check`
  flag.
- **API**: `commands::check::run(warnings_as_errors: bool)` accepts `-W`.

### Known limitations

These are tracked for future releases and are explicitly out of scope for
0.4 (deferred to 0.5):

- No GPG signing of release artifacts.
- No automatic upload to Maven Central / Sonatype OSSRH.
- No javadoc JAR (needs Dokka integration).
- Workspace members: no path dependencies, no shared lockfile.
- Compiler daemon: still designed but not implemented.
- Per-source-file fingerprint: still whole-package.
- KMP / Native targets.
- The `[tools]` table is parsed but ktlint/detekt versions aren't yet
  pinned per-project.

## [0.3.0] - 2026-05-08

### Added

- `kargo build --force` / `-f` flag to bypass incremental skip.
- `kargo import [path]` command — extracts dependencies from Gradle's
  `build.gradle.kts`, writes `kargo.toml`. Supports `implementation`, `api`,
  `compileOnly`, `runtimeOnly`, `testImplementation`, single-string and
  three-arg coord forms; warns on `libs.*` version catalog and
  `kotlin("stdlib")`.
- `kargo test` advanced filters: positional pattern (regex-escaped, FQCN
  substring), `--tag` (repeatable), `--exclude-tag`, `--method FQCN#method`
  (repeatable).
- Fingerprint stamp at `target/<profile>/.fingerprint` — catches source
  deletion, `kotlinc` edition / `jvm_target` changes, and classpath swaps
  that v0.2's mtime check missed.
- Custom registry auth: `[[repositories]]` now accepts `auth = "env:VAR"` /
  `"basic:user:pass"` / `"none"` and a `snapshots` flag (parsed; full
  enforcement v0.4).
- Advisory file lock at `~/.kargo/cache/.install.lock` (`fd-lock` crate) —
  concurrent `kargo install` invocations against a shared cache serialise.
- `miette` diagnostics for `kargo.toml` parse errors (file/line/column with
  caret).
- Watch storm prevention: `kargo.lock` removed from watched files; events
  arriving during build are drained (`Arc<AtomicBool>` gate).
- **Examples**: `with-snapshot`, `with-custom-registry`.
- **Docs**: `docs/daemon-implementation.md`, `docs/auth.md`,
  `docs/import.md`, `docs/test-filters.md`.
- **Test fixtures**: `tests/fixtures/gradle/*` (six `build.gradle.kts`
  variants), `tests/fixtures/snapshot/*`.

### Changed

- **API**: `Manifest::load` returns `miette` diagnostics with source spans
  on parse error.
- **API**: `Repository` struct now has `auth: Option<String>` and
  `snapshots: bool` fields (both default).
- **API**: `commands::test` exposes
  `run_filtered(pattern, tags, exclude_tags, methods)` for the new filter
  flags.

### Fixed

- **Watch**: Rebuild storm caused by `kargo.lock` writes triggering the
  watcher.
- **Build**: Source deletion not detected by mtime-only incremental check.

### Known limitations

These are tracked for future releases and are explicitly out of scope for
0.3 (deferred to 0.4):

- Kotlin compiler daemon: design at `docs/daemon-implementation.md` but not
  yet wired (one-shot `kotlinc` per compile remains).
- `-SNAPSHOT` `maven-metadata.xml` resolution: schema researched, parser
  not yet integrated.
- Custom registry auth: `kargo.toml` fields parsed, but auth headers not
  yet sent to `reqwest`.
- KMP / Native targets.
- Gradle version catalog (`libs.versions.toml`) reading.

## [0.2.0] - 2026-05-08

Second release: kargo gains a developer feedback loop with `--watch` and
incremental rebuilds, hardens the lockfile and cache against tampering and
crashes, and ships the first prebuilt binaries and Homebrew formula.

### Added

- **CLI**: `--watch` flag for `kargo build`, `kargo run`, and `kargo test`
  re-runs the command on source changes.
- **Build**: Incremental rebuild with a Fresh short-circuit that skips
  `kotlinc` invocation when inputs and outputs are unchanged.
- **Resolver**: `-SNAPSHOT` version support (resolved against the configured
  repository; see Known limitations).
- **Lockfile**: `sha256` of every resolved artifact is now persisted in
  `kargo.lock`.
- **Security**: Path-traversal validation on every `Coord` -> filesystem
  conversion; rejects components containing `..` or absolute paths.
- **Cache**: Atomic writes (write-to-temp + rename) for all cache entries to
  survive interrupted downloads.
- **Build**: Stdlib classpath dedup eliminates duplicate-class warnings from
  `kotlinc` when stdlib is pulled in transitively.
- **Bench**: Criterion benchmark suite covering resolver, lockfile, and
  build hot paths.
- **Release**: GitHub Actions workflow producing prebuilt binaries for
  macOS and Linux on tag push.
- **Release**: Homebrew formula template (`kargo.rb`) auto-updated by the
  release workflow.
- **Examples**: `examples/ktor-server` and `examples/multi-file`.
- **Docs**: `architecture.md`, `manifest-spec.md`, `lockfile-spec.md`,
  `watch-mode.md`, `incremental.md`, `daemon-protocol.md`, and
  `migration-v0.1-to-v0.2.md`.

### Changed

- **API**: `Coord::relative_path` now returns `Result` and validates each
  path component (breaking).
- **API**: `Lockfile::from_resolved` now takes a `HashMap` of artifact
  hashes and returns `Result` (breaking).
- **API**: `Registry::fetch_jar` now returns `(PathBuf, sha256)` instead of
  just `PathBuf` (breaking).
- **Resolver**: Layer dedup avoids re-walking already-visited subgraphs.
- **Resolver**: Queue-on-loss skip — when a coordinate loses version
  mediation, its transitive queue is dropped instead of being re-walked.
- **Resolver**: BOM imports are now honored only at the root manifest, not
  transitively.

### Fixed

- **Build**: Duplicate-class warnings from `kotlinc` when the Kotlin stdlib
  appears multiple times on the classpath (stdlib filter).
- **Resolver**: Version mediation could lose branches when a coordinate was
  re-queued after losing — those branches are now correctly skipped.

### Known limitations

These are tracked for future releases and are explicitly out of scope for 0.2:

- No Kotlin compiler daemon yet (deferred to a later release); each build
  still spawns a fresh `kotlinc` process.
- `-SNAPSHOT` resolution does not yet read `maven-metadata.xml`; the literal
  `-SNAPSHOT` artifact is fetched directly.
- No Windows support — macOS and Linux only.
- Incremental rebuild operates at whole-package granularity, not per-file.
- No `--force` flag to bypass the Fresh short-circuit; use `kargo clean`.

## [0.1.0] - 2026-05-08

First end-to-end release: kargo can now take a fresh project from `kargo new`
through `kargo run` and `kargo test` against real Maven Central dependencies.
This closes the v0.1 "It builds Kotlin" milestone from the roadmap.

### Added

- **CLI**: `kargo new`, `kargo init`, `kargo add`, `kargo remove`, and
  `kargo clean` subcommands for project lifecycle management.
- **Manifest**: `kargo.toml` schema covering `[package]`, `[dependencies]`,
  and `[repositories]` tables.
- **Resolver**: Maven Central HTTP client with POM parsing and full
  transitive closure.
- **Resolver**: Maven-style nearest-wins version mediation for conflicting
  transitive dependencies.
- **Lockfile**: `kargo install` resolves the dependency graph and writes a
  deterministic `kargo.lock`.
- **Cache**: Maven-mirror-layout cache at `~/.kargo/cache`, shared across
  projects.
- **Build**: `kargo build` invokes `kotlinc` (one-shot, no daemon) with
  `-include-runtime` and produces an executable JAR under `target/`.
- **Run**: `kargo run` launches the produced JAR via `java`.
- **Test**: `kargo test` compiles the `tests/` source set and executes it
  with the JUnit 5 console launcher.
- **DX**: Cargo-style status output (`Compiling`, `Resolving`, `Finished`,
  etc.) with aligned green verbs.

### Known limitations

These are tracked for future releases and are explicitly out of scope for 0.1:

- No Maven version ranges (`[1.0,2.0)`); only exact versions are accepted.
- No `-SNAPSHOT` resolution.
- `provided`, `system`, and `import` Maven scopes are handled best-effort
  and may not match Maven's behavior exactly.
- No incremental rebuild; every `kargo build` is a clean build.
- `sha1`/`sha256` checksums are downloaded and verified at install time but
  not yet persisted in `kargo.lock`.
- No Windows support — macOS and Linux only.
- No prebuilt binaries; install from source via `cargo install --path .`.

## [0.0.1] - 2026-05-08

### Added

- Initial project scaffold.
- CLI skeleton (argument parsing, subcommand dispatch, no real behavior yet).
- `README.md` with project pitch and quickstart.
- `ROADMAP.md` outlining the v0.1 through v1.0 milestones.
- Dual MIT / Apache-2.0 license.

[Unreleased]: https://github.com/nktkt/kargo/compare/v0.4.0...HEAD
[0.4.0]: https://github.com/nktkt/kargo/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/nktkt/kargo/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/nktkt/kargo/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/nktkt/kargo/compare/v0.0.1...v0.1.0
[0.0.1]: https://github.com/nktkt/kargo/releases/tag/v0.0.1
