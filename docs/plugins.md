# Plugin API Design

**Status: DESIGN ONLY — not implemented in v0.4. No code shipped.**

This document sketches the eventual plugin API for kargo. Target landing window
is v0.5+; nothing here is stable, and the WIT contract below will change.

## 1. Goals

The plugin system needs to support, at minimum:

- **Build-time codegen** — generating `.kt` source files from schemas (protobuf,
  OpenAPI, SQLDelight-style models).
- **Custom packagers** — emitting non-default artifact formats (fat JARs,
  Android AABs, native images, container layers).
- **Source generators** — synthesizing source from annotations or manifests
  (e.g. KSP-style processors that don't want to live inside kotlinc).
- **IDE / language-server hooks** — exposing plugin-derived sources and
  classpath entries to LSP-driven editors so generated code is navigable.

Non-goals for v1: dynamic compiler frontends, runtime instrumentation,
test-runner replacement.

## 2. Approach: WASM Components via wasmtime

Plugins ship as **WebAssembly Component Model** binaries and are executed by
embedding `wasmtime` inside the kargo daemon. The contract is described in WIT
(WebAssembly Interface Types) and bound through `wit-bindgen`.

Rationale:

- **Portable.** One artifact runs on macOS/Linux/Windows, x86_64/aarch64. No
  per-host build matrix.
- **Sandboxed.** The Component Model gives us capability-based imports — a
  plugin can only call host functions we explicitly hand it. No ambient FS,
  no network, no syscalls.
- **Language-agnostic.** Plugin authors can write in Rust, Kotlin/WASM, Go,
  AssemblyScript, etc. — anything with a Component Model toolchain.
- **Aligns with Cargo's direction.** Cargo's plugin discussions (build-script
  successor, RFC drafts around `cargo-script` and external subcommands)
  consistently point at WASM components. Tracking that ecosystem means we
  inherit tooling rather than inventing it.

## 3. Alternatives Considered

- **Dynamic libraries (`dlopen` / JNI).** Rejected. ABI fragility across
  rustc/kotlinc versions, no sandbox, a misbehaving plugin segfaults the
  daemon. FFI hazard with no upside over WASM once tooling exists.
- **Subprocess plugins (stdio JSON-RPC, Bazel-style).** Rejected as default.
  Per-invocation fork+exec costs dominate for fine-grained hooks (per-file
  source generators), and we'd need our own sandboxing layer (seccomp /
  sandbox-exec) to match WASM's safety story. May be retained as an *escape
  hatch* for plugins that genuinely need a host toolchain (e.g. shelling out
  to `protoc`), wrapped behind a WASM shim.
- **Kotlin compiler plugins (`KotlinCompilerPluginRegistrar`).** Rejected as
  the primary surface. Locks us to kotlinc internals — every Kotlin release
  breaks plugins, and the API is explicitly unstable. Useful for a narrow
  band of compiler-integrated work, but unfit for packagers, codegen, or
  IDE hooks.

## 4. Contract (WIT sketch)

```wit
package kargo:plugin@0.1.0;

interface plugin {
    use types.{build-context, source-file, artifact};

    name: func() -> string;
    version: func() -> string;

    pre-compile:  func(ctx: build-context) -> result<_, string>;
    post-compile: func(ctx: build-context) -> result<_, string>;

    custom-source-generator: func(ctx: build-context)
        -> result<list<source-file>, string>;

    custom-packager: func(ctx: build-context, inputs: list<artifact>)
        -> result<artifact, string>;
}

interface types {
    record build-context {
        manifest-path:   string,
        target-dir:      string,
        scratch-dir:     string,        // plugin-scoped, writable
        source-roots:    list<string>,  // read-only paths
        classpath:       list<string>,
        target-triple:   string,
        profile:         string,        // "debug" | "release"
        plugin-config:   list<tuple<string, string>>,
    }
    record source-file { path: string, contents: string }
    record artifact    { path: string, kind: string }
}

world kargo-plugin {
    import kargo:host/log@0.1.0;     // structured logging only
    import kargo:host/fs-read@0.1.0; // read-only, scoped to source-roots
    export plugin;
}
```

The `world` is the load-bearing piece: it pins exactly which host imports a
plugin sees. No `wasi:filesystem`, no `wasi:sockets`.

## 5. Discovery

Plugins are declared in `kargo.toml`:

```toml
[plugins]
"com.example:my-plugin" = "1.0.0"

[plugins."com.example:my-plugin".config]
schema-dir = "src/main/proto"
```

Coordinates are Maven-style `group:artifact`. Versions follow the same
resolution rules as regular dependencies (see `lockfile-spec.md`); plugin
versions are pinned in `kargo.lock` alongside library deps.

## 6. Distribution

Plugins are published as ordinary Maven artifacts. The artifact contains:

- `plugin.wasm` — the Component Model binary.
- `plugin.toml` — metadata: declared hooks, required host-import versions,
  minimum kargo version.
- Optional `README.md`, license files.

Reusing Maven means plugins inherit kargo's existing fetch, cache, checksum,
and signature-verification paths. No second registry.

## 7. Hooks

| Hook                      | When                              | Returns                |
| ------------------------- | --------------------------------- | ---------------------- |
| `pre-compile`             | After deps resolved, before kotlinc | unit                 |
| `post-compile`            | After kotlinc, before packaging   | unit                   |
| `custom-source-generator` | Inside compile graph, before kotlinc | list of `.kt` files |
| `custom-packager`         | After `post-compile`              | artifact path          |

Source-generator outputs are written into the plugin's scratch dir and added
to kotlinc's source roots. They participate in the incremental graph
(see `incremental.md`) keyed by plugin version + config hash + input digests.

## 8. Capabilities

Plugins receive:

- **Read-only** access to declared source roots, the resolved classpath, and
  the parsed manifest (via host-imported accessors, not raw FS).
- **Write** access only to `target/plugins/<group>/<artifact>/` — a scratch
  dir created per plugin per build. Anything written elsewhere is a hard
  error from the host side; the WASM sandbox makes "elsewhere" unreachable
  in the first place.
- Structured logging via `kargo:host/log` (mapped onto kargo's tracing
  output).

Plugins do *not* receive: network sockets, environment variables, the
user's home directory, arbitrary process spawn, or the system clock beyond
a coarse build-start timestamp.

## 9. Sandbox

Enforcement is the Component Model's import list — the only operations a
plugin can perform are the ones we name in the `world`. `wasmtime` is
configured with:

- `wasi:filesystem` **not** linked.
- `wasi:sockets` **not** linked.
- Fuel / epoch interruption set to bound CPU per hook invocation.
- Memory limit per instance (default 256 MiB, overridable in `kargo.toml`).

A misbehaving plugin can fail its hook, but it cannot exfiltrate data,
corrupt other plugins' scratch dirs, or hang the daemon indefinitely.

## 10. Implementation Milestones (v0.5+)

1. **v0.5-alpha** — wire `wasmtime` into the daemon; load a `plugin.wasm`
   exporting only `name` / `version`; prove the round-trip.
2. **v0.5** — `pre-compile` and `post-compile` hooks; scratch-dir plumbing;
   `kargo.toml [plugins]` resolution against Maven.
3. **v0.6** — `custom-source-generator`, integrated into the incremental
   compile graph and LSP source index.
4. **v0.7** — `custom-packager`; first-party reference plugin
   (`kargo-protobuf`) published end-to-end.
5. **v1.0 (post-v0.7)** — freeze WIT package version `kargo:plugin@1.0.0`
   and commit to backward compatibility.

## 11. Status

**v0.4: design only.** No `wasmtime` dependency, no `[plugins]` table in
the manifest parser, no host imports. This document exists so that
`kargo.toml`, the daemon protocol, and the incremental graph can be
shaped now to leave room for plugins later, without committing to an API
we'll regret.
