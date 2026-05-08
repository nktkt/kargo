# Migrating from kargo v0.1 to v0.2

This guide covers what changes (and what doesn't) when moving from kargo
v0.1 to v0.2. The short version: nothing should break.

## Compatibility summary

- **`kargo.toml` syntax: BACKWARDS-COMPATIBLE.** No schema changes. Every
  manifest that parsed under v0.1 parses identically under v0.2.
- **`kargo.lock` format: schema `version = 1`, unchanged.** v0.2 newly
  populates the optional `sha1` and `sha256` fields on each resolved
  artifact, but locks written by v0.1 (which omit them) remain valid. The
  hashes will be filled in automatically on the next `kargo install`.

You should not need to edit any project files when upgrading.

## New in v0.2

- **`--watch` flag on `build`, `run`, and `test`.** Re-runs the command
  on source changes. Watches `src/` and `kargo.toml` by default.
- **Incremental rebuild.** Automatic, no configuration. Unchanged
  compilation units are skipped on the next build.
- **SNAPSHOT version support.** Resolves `-SNAPSHOT` versions against
  non-Central repositories declared in `[repositories]`. Maven Central
  itself still rejects snapshots, as it always has.
- **Test filtering.** `kargo test <pattern>` runs tests whose
  fully-qualified name matches the substring or glob pattern.
  `kargo test --tag <tag>` filters by JUnit 5 `@Tag`.
- **Better error messages.** `kargo.toml` parse and validation errors
  now use miette-style diagnostics with source spans, labels, and help
  text. No more bare line/column numbers.
- **Path-traversal-safe coordinate validation.** Group/artifact IDs
  containing `..`, leading `/`, or other path-escaping sequences are
  rejected before they can touch the filesystem cache.

## Removed or changed behavior

None. v0.2 is purely additive over v0.1. Any v0.1 invocation still works
the same way.

## What's still not in v0.2

These remain on the roadmap but are not shipping in v0.2:

- **Kotlin Multiplatform (KMP).** JVM-only, as in v0.1.
- **Android.** No AGP integration, no AAR handling.
- **Compiler daemon.** Deferred to v0.3. Each `kargo build` still spins
  up a fresh `kotlinc` process.
- **`kargo publish`.** Deferred to v0.4. v0.2 still consumes artifacts
  only.
- **Windows.** macOS and Linux only. Native Windows support has no ETA;
  WSL2 should work but is untested.

## How to upgrade

If you installed via cargo:

```sh
cargo install --git https://github.com/<org>/kargo --tag v0.2.0 --force
```

Or grab a prebuilt binary from the GitHub Releases page. v0.2 is the
first release to ship prebuilt binaries (macOS arm64/x86_64, Linux
x86_64); v0.1 was source-only.

Verify the upgrade:

```sh
kargo --version    # kargo 0.2.0
kargo install      # repopulates sha1/sha256 in kargo.lock
```

That's it. Your existing `kargo.toml` and `kargo.lock` are ready to go.
