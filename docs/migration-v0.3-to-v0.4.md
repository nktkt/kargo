# Migrating from kargo v0.3 to v0.4

This guide covers what changes (and what doesn't) when moving from kargo
v0.3 to v0.4. As with prior point releases, the short version: nothing
should break.

## Compatibility summary

- **`kargo.toml` syntax: BACKWARDS-COMPATIBLE.** The schema is purely
  additive. Every manifest that parsed under v0.3 parses identically
  under v0.4. No existing keys have been renamed, removed, or had their
  semantics changed.
- **`kargo.lock` format: unchanged.** Locks written by v0.3 are read
  as-is.

You should not need to edit any project files when upgrading.

## New optional tables

All three are optional. Omitting them yields v0.3 behavior.

- **`[publish]`** — coordinates, POM metadata, and target repository
  for `kargo publish`. See `docs/publish-prep.md`.
- **`[workspace]`** — declares a multi-module build with a `members`
  list. See `docs/workspace.md`.
- **`[tools]`** — pins the Kotlin compiler version and other toolchain
  knobs.

## New CLI commands

- **`kargo fmt`** — formats sources via the bundled ktlint/ktfmt
  driver. See `docs/fmt-and-check.md`.
- **`kargo check`** — type-checks without producing class files.
- **`kargo build --release`** — emits an optimized JAR alongside the
  sources JAR under `target/release/`.

All v0.3 commands (`build`, `run`, `test`, `install`, `import`, the
`--watch` flag, etc.) are unchanged.

## New behaviors on existing keys

- **`[[repositories]] auth = ...`** is now actually attached to outgoing
  requests. v0.3 parsed the field but never sent the credential; v0.4
  sends `Authorization: Basic ...` (or token, per `docs/auth.md`).
- **`[[repositories]] snapshots = true`** now activates SNAPSHOT
  resolution against that repository. v0.3 only resolved snapshots on
  repositories whose URL matched a hardcoded list.
- **`kargo import`** now reads Gradle version catalogs
  (`gradle/libs.versions.toml`) in addition to `build.gradle[.kts]`.
  See `docs/import.md`.

## Removed or changed behavior

None. v0.4 is purely additive over v0.3.

## What's still not in v0.4

These remain on the roadmap but are pushed to v0.5:

- **GPG signing of published artifacts.** `kargo publish` produces
  unsigned artifacts only.
- **Maven Central upload.** Publish to a self-hosted or internal
  repository in v0.4; the OSSRH/Central Portal flow lands in v0.5.
- **Javadoc JAR.** Sources JAR only.
- **Workspace path dependencies.** Workspace members can share
  `[tools]` and dependency versions, but cannot yet depend on each
  other by path.
- **Compiler daemon.** Still deferred. Each `kargo build` spins up a
  fresh `kotlinc` process.

## How to upgrade

If you installed via cargo:

```sh
cargo install --git https://github.com/<org>/kargo --tag v0.4.0 --force
```

Or grab the new prebuilt binary from the GitHub Releases page (macOS
arm64/x86_64, Linux x86_64).

Verify the upgrade:

```sh
kargo --version    # kargo 0.4.0
kargo check        # quick smoke test on an existing project
```

That's it. Your existing `kargo.toml` and `kargo.lock` are ready to go.
