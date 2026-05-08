# `kargo.toml` Manifest Specification (v0.1)

This document describes the `kargo.toml` manifest format consumed by Kargo. The
schema is defined in [`src/manifest.rs`](../src/manifest.rs) and parsed with
`serde` + `toml`.

## Top-level structure

A `kargo.toml` manifest is a TOML document with the following tables:

| Table                | Required | Kind        | Purpose                                           |
| -------------------- | -------- | ----------- | ------------------------------------------------- |
| `[package]`          | yes      | table       | Project metadata and toolchain selection.         |
| `[dependencies]`     | no       | table       | Runtime / compile dependencies.                   |
| `[dev-dependencies]` | no       | table       | Dependencies only needed for tests / dev builds.  |
| `[[repositories]]`   | no       | array table | Extra Maven repositories to resolve against.      |

Unknown top-level tables and unknown fields are not part of the v0.1 schema.

## `[package]`

The `[package]` table is mandatory. It carries the identity of the project and
the Kotlin toolchain it should be built with.

| Field        | Type     | Required | Default    | Description                                                    |
| ------------ | -------- | -------- | ---------- | -------------------------------------------------------------- |
| `name`       | string   | yes      | —          | Project name. Used as the artifact id for publishing / output. |
| `version`    | string   | yes      | —          | Project version (e.g. `"0.1.0"`).                              |
| `kotlin`     | string   | no       | `"2.0.20"` | Kotlin compiler version to use.                                |
| `jvm_target` | string   | no       | unset      | JVM bytecode target (e.g. `"17"`, `"21"`).                     |
| `edition`    | string   | no       | unset      | Reserved for future edition gating.                            |

### Example

```toml
[package]
name       = "hello"
version    = "0.1.0"
kotlin     = "2.0.20"
jvm_target = "21"
```

## `[dependencies]` and `[dev-dependencies]`

Both tables share the same shape: a flat map of Maven coordinates to version
strings.

### Syntax

```
"group:artifact" = "version"
```

- The key is the Maven `groupId:artifactId` pair, quoted (TOML keys with colons
  must be quoted).
- The value is a single version string. **v0.1 only supports soft (single
  version) requirements** — there is no support for ranges, `^`, `~`, `*`,
  git/path sources, classifiers, or per-dependency tables.
- Order is not significant; entries are stored in a `BTreeMap` and serialized
  alphabetically when the manifest is rewritten.

### Example

```toml
[dependencies]
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"
"com.squareup.okhttp3:okhttp"                   = "4.12.0"

[dev-dependencies]
"org.jetbrains.kotlin:kotlin-test"  = "2.0.20"
"io.kotest:kotest-runner-junit5"    = "5.9.1"
```

## `[[repositories]]`

An optional array of additional Maven repositories. Maven Central is always
implicitly available; entries here are added on top.

| Field  | Type   | Required | Description                       |
| ------ | ------ | -------- | --------------------------------- |
| `name` | string | yes      | Local identifier for the repo.    |
| `url`  | string | yes      | Base URL of the Maven repository. |

### Example

```toml
[[repositories]]
name = "jitpack"
url  = "https://jitpack.io"

[[repositories]]
name = "sonatype-snapshots"
url  = "https://s01.oss.sonatype.org/content/repositories/snapshots/"
```

## Complete annotated example

```toml
# Project identity and toolchain.
[package]
name       = "hello"          # required: artifact id
version    = "0.1.0"          # required: semver string
kotlin     = "2.0.20"         # optional: defaults to "2.0.20"
jvm_target = "21"             # optional: JVM bytecode target
# edition  = "2025"           # optional: reserved, not yet consumed

# Compile / runtime dependencies. Keys are "group:artifact",
# values are single version strings (soft requirements only in v0.1).
[dependencies]
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"
"com.squareup.okhttp3:okhttp"                   = "4.12.0"

# Test-only dependencies. Same syntax as [dependencies].
[dev-dependencies]
"org.jetbrains.kotlin:kotlin-test" = "2.0.20"
"io.kotest:kotest-runner-junit5"   = "5.9.1"

# Extra Maven repositories. Maven Central is always implicit.
[[repositories]]
name = "jitpack"
url  = "https://jitpack.io"
```

## v0.1 limitations

The current schema is intentionally minimal. The following are **not**
supported in v0.1:

- Version ranges, carets (`^`), tildes (`~`), wildcards (`*`), or pinned
  prereleases — only a single literal version string per dependency.
- Per-dependency tables (`{ version = "...", features = [...], optional = true }`).
- Git, path, or local file dependency sources.
- Classifiers, types, or exclusions on dependencies.
- Build / target / profile / workspace tables.
- Feature flags.
- Repository authentication fields (only `name` and `url` are read).
- The `edition` field is parsed but not yet acted upon.

Any keys not listed in this spec are not part of v0.1 and may be rejected or
ignored depending on the parser.

## Comparison to `Cargo.toml`

| Concern                | `Cargo.toml`                                  | `kargo.toml` (v0.1)                       |
| ---------------------- | --------------------------------------------- | ----------------------------------------- |
| Identity table         | `[package]` with `name`, `version`, `edition` | `[package]` with `name`, `version`, `edition` (parsed only) |
| Toolchain selection    | `rust-version`                                | `kotlin`, `jvm_target`                    |
| Dep key                | crate name                                    | `"group:artifact"` Maven coordinate       |
| Dep value              | version req or table                          | single soft version string only           |
| Version requirements   | `^`, `~`, `=`, `*`, ranges                    | exact string only                         |
| Dev dependencies       | `[dev-dependencies]`                          | `[dev-dependencies]` (same name)          |
| Extra registries       | `[registries]` + `registry =`                 | `[[repositories]]` (Maven repos)          |
| Features / workspaces  | supported                                     | not in v0.1                               |
