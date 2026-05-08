# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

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

[Unreleased]: https://github.com/nktkt/kargo/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/nktkt/kargo/compare/v0.0.1...v0.1.0
[0.0.1]: https://github.com/nktkt/kargo/releases/tag/v0.0.1
