# kargo architecture (v0.1)

This document describes the internal layout of the kargo binary as it exists
today. It is meant to be read alongside the source: every claim here points to
a real symbol in `src/`. If something in this doc disagrees with the code, the
code wins — please file a PR.

## 1. Module graph

kargo is a single binary crate. `src/main.rs` parses the CLI with `clap` and
dispatches into `src/commands/*.rs`. The command modules are the only callers
of the lower-level building blocks; the building blocks call each other in a
strict layered fashion (no cycles).

```
                          src/main.rs
                              │
                              ▼
                       src/commands/*.rs
        ┌──────────┬──────────┬──────────┬──────────┬─────────┐
        │          │          │          │          │         │
        ▼          ▼          ▼          ▼          ▼         ▼
     install     build      test      add/remove  new/init  clean
        │       run.rs        │       publish     fmt/check
        │          │          │          │
        ▼          ▼          ▼          ▼
   ┌─────────────────────────────────────────────┐
   │  resolver.rs   lockfile.rs   kotlinc.rs     │
   └─────────────────────────────────────────────┘
        │              │              (subprocess)
        ▼              ▼
   ┌──────────────────────────┐
   │    registry.rs           │  ── HTTP (reqwest) ──> Maven Central
   │       │                  │
   │       ▼                  │
   │    cache.rs              │  ── filesystem ──> ~/.kargo/cache/maven
   └──────────────────────────┘
        │
        ▼
   ┌──────────────────────────────────────────────┐
   │  pom.rs   coord.rs   version.rs   manifest.rs│   status.rs (leaf)
   └──────────────────────────────────────────────┘
```

Concretely, `mod` declarations live in `src/main.rs`:

```rust
mod cache;     mod commands;  mod coord;    mod kotlinc;  mod lockfile;
mod manifest;  mod pom;       mod registry; mod resolver; mod status;
mod version;
```

`commands/mod.rs` re-exports the per-command files. There are no other module
files; in particular there is no `lib.rs`, no `error.rs`, no `config.rs`.

## 2. Module responsibilities

**`main.rs`** — Defines the `Cli` and `Command` enums via `clap::Parser` and
dispatches each subcommand to the matching `commands::*::run` function. It
holds no logic of its own. The crate-level `#![allow(dead_code)]` lives here
because some `pom::ManagedDep::exclusions`-style fields are populated for v0.2
wiring but not yet consumed.

**`manifest.rs`** — Reads and writes `kargo.toml`. Defines the `Manifest`,
`Package`, and `Repository` structs that mirror the on-disk TOML. Uses
`serde` + `toml` and `BTreeMap<String, String>` for dependencies (so iteration
is sorted by `group:artifact` key). Default Kotlin version is `2.0.20`. The
manifest filename constant is `MANIFEST_FILE = "kargo.toml"`.

**`pom.rs`** — Parses Maven `pom.xml` files (`quick_xml::de`) into
`RawProject`, then merges a parent chain into an `EffectivePom`. Owns the
`Packaging` and `Scope` enums and the `Dependency` / `ManagedDep` structs.
Implements `<dependencyManagement>` lookup and bounded `${...}` property
expansion (max 16 passes). Also injects synthetic `project.groupId`,
`project.version`, etc. properties.

**`coord.rs`** — `GroupArtifact` and `Coord` value types. `Coord::parse`
accepts both `group:artifact:version` (the CLI form) and `group:artifact@version`
(the lockfile form, produced by `Coord::lock_ref`). `Coord::relative_path`
produces the Maven-Central-shaped path (`io/ktor/ktor-server-core/2.3.12/
ktor-server-core-2.3.12.jar`) used by both the cache and the registry URL
builder.

**`version.rs`** — `VersionReq` for Maven version specifiers. v0.1 only
supports "soft" requirements (a single recommended version). Strings starting
with `[` or `(`, or containing `,`, are explicitly rejected — there is no
range solver yet.

**`registry.rs`** — Wraps a `reqwest::Client` and a `base_url`
(default `https://repo1.maven.org/maven2`, exported as `DEFAULT_REPO`).
Exposes `fetch_pom` and `fetch_jar`, both of which check the local cache
first and fall back to HTTP. Each network fetch is followed by a SHA-1 sidecar
check (`{url}.sha1`); a missing sidecar is non-fatal but a mismatch is.
Also exports the standalone helpers `sha1_hex`, `sha256_hex`,
`parse_sha1_sidecar`, `verify_sha1`.

**`cache.rs`** — Owns the on-disk layout under `$KARGO_HOME` (default
`~/.kargo`). `maven_dir()` returns `~/.kargo/cache/maven`. `artifact_path`
combines `cache::maven_dir()` with `Coord::relative_path` to produce a fully
qualified cache path. `ensure_dir` is the only async helper here — the rest
is pure path arithmetic.

**`resolver.rs`** — The dependency solver. Maintains a `pom_cache:
Arc<Mutex<HashMap<Coord, Arc<EffectivePom>>>>` and walks dependencies in
breadth-first layers. For each layer, it spins up a `FuturesUnordered` of
`effective_pom` fetches, then picks transitive children via the
`transitive_kept` / `transitive_scope` helpers. Selection rule is **nearest
wins**: at the same depth, the lower declaration order wins. Cycles are
guarded by a depth-64 limit on the BFS frontier and a depth-16 limit on the
parent chain. Honours `<exclusions>` accumulated along each path.
Best-effort BOM (`type=pom scope=import`) handling is in place for top-level
roots.

**`lockfile.rs`** — `kargo.lock` reader/writer. Exposes `Lockfile::from_resolved`
to convert a `Vec<Resolved>` into the on-disk shape: each `LockedPackage`
records `name = "group:artifact"`, `version`, optional `sha1` / `sha256`,
the resolved `url`, and a sorted-deduped list of direct dependencies in
`group:artifact@version` form. The full package list is sorted by
`(name, version)` before being written, and the file is prefixed with a
`# Auto-generated` header. Schema version constant is `SCHEMA_VERSION = 1`.

**`kotlinc.rs`** — Drives the `kotlinc` compiler as a subprocess.
`discover()` honours `$KARGO_KOTLINC` then falls back to `which kotlinc` /
`which kotlinc-jvm`. `CompileSpec` is the single struct passed to `compile()`,
which builds the argv (`-classpath`, `-d`, `-include-runtime`, `-jvm-target`,
`-module-name`, `-no-stdlib`, `-no-reflect`) and runs it synchronously.
`collect_kt_sources` recursively walks a directory and returns every `.kt`
file. `join_classpath` uses `;` on Windows and `:` everywhere else.

**`status.rs`** — Cargo-style coloured status line printer (`console` crate).
Right-aligns 12-character verbs (`Updating`, `Downloading`, `Compiling`,
`Finished`, `Running`, plus `warn` / `error`). Pure I/O; no state. Used by
the resolver and command modules; never imported by lower-level building
blocks.

**`commands/`** — Twelve thin command files. `install.rs`, `build.rs`,
`run.rs`, `test.rs` are real implementations. `add.rs` and `remove.rs` mutate
the manifest in-place. `new.rs` and `init.rs` scaffold a project. `clean.rs`
deletes `target/` and `.kargo/`. `check.rs`, `fmt.rs`, and `publish.rs` are
explicit stubs that print a "not yet implemented" message and return `Ok`.

## 3. `kargo install` data flow

Entry point: `commands::install::run` (synchronous) which builds a multi-thread
`tokio::runtime::Runtime` and calls `install_async`.

```
kargo install
   │
   ▼  ── manifest.rs
Manifest::load(cwd)                         reads  ./kargo.toml
   │
   ▼  build ResolveRequest list
       ├─ org.jetbrains.kotlin:kotlin-stdlib @ manifest.package.kotlin   (Compile)
       ├─ each [dependencies] entry parsed via VersionReq::parse         (Compile)
       └─ each [dev-dependencies] entry parsed via VersionReq::parse     (Test)
   │
   ▼  ── resolver.rs
Resolver::resolve(requests).await
   │
   │   BFS loop, layer by layer:
   │     for each unvisited node:
   │       Resolver::effective_pom(coord)
   │         ├─ check Arc<Mutex<HashMap<Coord, Arc<EffectivePom>>>>
   │         ├─ Resolver::fetch_pom_chain → Registry::fetch_pom (parent walk)
   │         └─ pom::build_effective(chain)
   │       update `selected` map (nearest-wins by (depth, order))
   │       merge top-level dependencyManagement into root_managed
   │       enqueue children filtered by transitive_kept / exclusions
   │
   ▼  Vec<Resolved> { coord, packaging, scope, direct_dependencies }
   │
   ▼  Filter to packaging.has_jar() and dedup
   │
   ▼  ── futures::stream + registry.rs (concurrency = 6)
buffer_unordered(6) of Registry::fetch_jar
   │     ├─ if cache::artifact_path exists → return path
   │     ├─ HTTP GET via reqwest
   │     ├─ verify SHA-1 sidecar (best-effort)
   │     └─ tokio::fs::write to ~/.kargo/cache/maven/<rel-path>
   │
   ▼  ── lockfile.rs
Lockfile::from_resolved(&resolved, DEFAULT_REPO)
   │     - sort by (name, version)
   │     - per-package: sort+dedup direct deps in group:artifact@version form
Lockfile::save(cwd)                          writes ./kargo.lock
   │
   ▼
status::finished("N packages locked")
```

Note: `Lockfile::from_resolved` currently writes `sha1: None` and
`sha256: None`. The hashes are stored in the on-disk JAR via SHA-1 verification
during fetch but are not yet plumbed back into the lockfile rows.

## 4. `kargo build` data flow

Entry point: `commands::build::run(release: bool)` (fully synchronous —
the resolver only runs if `kargo.lock` is missing).

```
kargo build [--release]
   │
   ▼  ── manifest.rs
Manifest::load(cwd)                          reads  ./kargo.toml
   │
   ▼  ── lockfile.rs / commands/build.rs::ensure_lock
Lockfile::load(cwd)
   ├─ Some(lock) → use it
   └─ None       → recurse into commands::install::run (full resolve+download)
                   then re-load
   │
   ▼  ── kotlinc.rs::collect_kt_sources
walk ./src/main/kotlin/**.kt   (bail if empty)
   │
   ▼  ── commands/build.rs::jar_classpath_from_lock
for each LockedPackage:
   parse "group:artifact" + version → Coord
   ask cache::artifact_path(coord, "jar", None)
   include only if path exists
   │
   ▼  ── kotlinc.rs::compile (subprocess)
CompileSpec {
   sources, classpath,
   output         = ./target/<dev|release>/<package-name>.jar,
   include_runtime = true,    // self-contained JAR (Cargo-style default)
   jvm_target     = manifest.package.jvm_target,
   module_name    = Some(manifest.package.name),
   no_stdlib      = false, no_reflect = false,
}
   │
   ▼
status::finished("`<profile>` profile target(s) in N.NNs")
eprintln!("        Output: ./target/<profile>/<package>.jar")
```

`kargo run` calls `commands::build::run(false)` then `Command::new("java")
.arg("-jar").arg(jar)` with the user's trailing args. `kargo test` reuses
`build::ensure_lock` and `build::jar_classpath_from_lock`, compiles
`src/main/kotlin` and `src/test/kotlin` into separate `target/test/{main,test}`
directories, ensures the JUnit Platform Console Standalone JAR is in the
cache, and invokes `java -jar <junit> --scan-class-path`.

## 5. Concurrency model

kargo is a synchronous CLI that reaches for tokio only inside two leaf
command paths.

- **`commands::install::run`** — Builds a full multi-thread runtime
  (`tokio::runtime::Builder::new_multi_thread().enable_all().build()`)
  and `block_on`s `install_async`.
- **`commands::test::run`** — Same pattern, but only when the JUnit runner
  JAR is missing from the cache; the runtime is built ad-hoc, used to call
  `Registry::fetch_jar` once, and dropped.

Inside `install_async`:

- POM fetches inside a single BFS layer use `FuturesUnordered`. There is no
  explicit cap — concurrency is bounded by the size of the layer. Cross-layer
  fetches are sequential (the next layer cannot start until the current one
  finishes).
- JAR downloads are bounded explicitly via
  `futures::stream::iter(..).buffer_unordered(6)`, i.e. at most six
  in-flight HTTP requests.
- Shared state is a single `Arc<Mutex<HashMap<Coord, Arc<EffectivePom>>>>`
  (the POM cache). The lock is held only across `HashMap::get`/`insert`;
  no awaits happen while holding it.

Where blocking happens:

- `kotlinc.rs::compile` uses `std::process::Command` and **blocks the calling
  thread** for the full duration of the subprocess. It is only ever called
  from synchronous command code (`build`, `test`).
- `manifest.rs` and `lockfile.rs` use `std::fs` (sync) for their `load` /
  `save` methods — they are called from the synchronous outer command
  functions, never from inside a tokio task.
- `cache.rs::ensure_dir` and the registry's `tokio::fs::read/write` calls are
  the only async filesystem touches. They live exclusively inside the
  install flow.
- `kotlinc::discover` shells out to `which` synchronously.

## 6. Key invariants

1. **Lockfile ordering is deterministic.** `Lockfile::from_resolved` calls
   `package.sort_by(|a, b| (&a.name, &a.version).cmp(...))` and each row's
   `dependencies` list is `sort()`ed and `dedup()`ed before write. Two
   `kargo install` runs over the same `kargo.toml` produce byte-identical
   `kargo.lock` files.
2. **Cache layout is a 1:1 mirror of Maven Central.** Every artifact lives at
   `~/.kargo/cache/maven/<group-as-path>/<artifact>/<version>/<artifact>-<version>.<ext>`
   — the same path you'd see at `https://repo1.maven.org/maven2/...`.
   `Coord::relative_path` is the single function that constructs both.
3. **Resolver selection rule.** Nearest-wins: minimal `depth`, breaking ties
   by minimal declaration `order` within the parent POM. Identical
   `(group, artifact)` pairs at different versions collapse to one entry.
4. **Cycle/depth ceilings.** BFS frontier is rejected past depth 64; a single
   POM's parent chain is rejected past 16. Both produce a hard error rather
   than a silent truncation.
5. **Version requirements are exact.** `VersionReq::parse` rejects any input
   containing `[`, `(`, or `,`. There is one supported variant: `Soft(String)`.
6. **POM cache uniqueness.** A given `Coord` is parsed at most once per
   `Resolver` instance. The `pom_cache` mutex is the gate.
7. **SHA-1 is verified when available.** Both `Registry::fetch_pom` and
   `Registry::fetch_jar` call `verify_sha1` against the `.sha1` sidecar when
   the sidecar fetch succeeds; a missing sidecar is intentionally not fatal,
   but a mismatch is.
8. **`-include-runtime` is on for `kargo build`.** v0.1 ships fat JARs as
   the default so `kargo run` works without classpath gymnastics. The
   transitive classpath from the lockfile is still passed at compile time.
9. **Manifest dependency keys are `group:artifact`.** `Manifest::dependencies`
   is a `BTreeMap`, so iteration order (and therefore both the resolver
   request order and the lockfile diff) is stable across runs.
10. **`KARGO_HOME` overrides cache root.** Set this env var to relocate the
    cache; otherwise `dirs::home_dir().join(".kargo")` is used. There is no
    project-local cache.

## 7. Known limitations

There is no dedicated "v0.1 limitations" heading in the README yet — the
closest equivalent is the [Status](../README.md#status) section, which lists
which subcommands are real today (`new`/`init`, `add`/`remove`, `clean`,
`install`, `build`, `run`, `test`) and which are stubs (`check`, `fmt`,
`publish`). Beyond the stub commands, the limitations that fall out of the
code in this document are:

- Only soft version requirements are supported (`version.rs`).
- The resolver does not implement true Maven conflict resolution beyond
  nearest-wins, and BOM imports are best-effort at the root layer only.
- Lockfile rows have `sha1`/`sha256` fields but the install path leaves them
  `None`; integrity is enforced at fetch time, not lockfile-verify time.
- `kotlinc` is invoked per build; there is no daemon, no incremental
  compilation, and no module/source-set graph.
- `check`, `fmt`, and `publish` are placeholders.
- Only Maven Central is wired; the `[[repositories]]` array in `kargo.toml`
  is parsed but the registry always uses `DEFAULT_REPO`.
- No multiplatform support; the build path assumes a single JVM target.

The phased plan for closing these gaps lives in
[ROADMAP.md](../ROADMAP.md).
