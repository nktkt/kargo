# kargo compiler daemon implementation (v0.3)

Companion to `daemon-protocol.md`. That doc reserves the design; this one
pins down what v0.3 actually ships and how it differs from the eventual
v0.4 cross-session daemon.

## 1. Chosen approach for v0.3

In-session JVM child driven via `kotlinc -script compile-helper.kts`.
The daemon is owned by exactly one kargo process, lives only inside a
single `kargo --watch` invocation, and is killed when the watcher exits.
Cross-session reuse is **deferred to v0.4**.

- A `--watch` session spawns at most one daemon, lazily on the first
  rebuild (not at watcher startup — the user may quit before editing).
- The same daemon answers every subsequent rebuild in that session.
- One-shot `kargo build` does **not** start a daemon. The JVM cold-start
  it would amortize is the only cost in that path, so spawning a helper
  just to use it once is strictly slower.
- On watcher exit (clean, Ctrl-C, or panic) the daemon receives SIGTERM,
  then SIGKILL after a 2s grace, via `Drop` on `DaemonHandle`.

This buys ~1–2s per save in `--watch` and adds zero risk to
`kargo build`, which is still the v0.1 subprocess path.

## 2. The `compile-helper.kts` script

The daemon body is a Kotlin script — not a separately built jar — for
the same reasons listed in `daemon-protocol.md` §8: kargo has no build
step of its own, and the user can read what runs on their machine.

Embedding and extraction:

- `compile-helper.kts` lives in `src/daemon/compile-helper.kts`.
- It is embedded via `include_str!("compile-helper.kts")` into a
  `pub const HELPER_SRC: &str` in `src/daemon/mod.rs`.
- On first use, the bytes are written to
  `~/.kargo/helpers/<sha256>/compile-helper.kts`, where `<sha256>` is
  the hex digest of `HELPER_SRC`. Content addressing means a kargo
  upgrade that bumps the helper writes a fresh path; old paths are
  left for a future `kargo cache clean` to GC.
- If the path already exists, kargo skips the write. The hash in the
  directory name is the integrity check; we do not re-hash on read.

Invocation: `kotlinc -script ~/.kargo/helpers/<sha256>/compile-helper.kts`.
`kotlinc` is resolved the same way as the v0.1 build path
(`KARGO_KOTLINC` env, then `PATH`). The daemon does **not** try to
launch `java -cp kotlin-compiler-embeddable.jar` directly — using
`kotlinc -script` lets the user's toolchain handle the classpath,
which is the only thing that has reliably worked across the JDK /
Kotlin combos we test against.

## 3. Wire protocol

Line-delimited JSON, one request per line in, one response per line
out. Both sides emit compact single-line JSON; embedded newlines are
forbidden. This v0.3 framing adds a request `id` to the v0.2 schema so
that a hung response can be correlated to the request that caused it
when we add pipelining in v0.4.

Request (kargo → daemon):

```
{"id":"r1","sources":["src/Main.kt"],"classpath":["/home/u/.kargo/cache/maven/.../foo.jar"],"output":"target/app.jar","includeRuntime":true,"jvmTarget":"17","moduleName":"app"}
```

Success response (daemon → kargo):

```
{"id":"r1","ok":true,"durationMs":120,"diagnostics":[{"severity":"warning","file":"src/Main.kt","line":12,"col":5,"message":"unused parameter"}]}
```

Failure response:

```
{"id":"r1","ok":false,"errors":[{"file":"src/Main.kt","line":7,"col":1,"message":"unresolved reference: foo"}]}
```

`durationMs` covers the `K2JVMCompiler.exec` call only. `diagnostics`
on success carries warnings and infos; `errors` on failure is never
empty (an empty array signals an internal helper failure, same as
v0.2 §5).

v0.3 still serializes requests — `id` is currently always echoed back
on the matching response, but kargo never has more than one in flight.

## 4. Failure modes

| Condition | Action |
|---|---|
| No response within 60s (`KARGO_DAEMON_TIMEOUT` overrides) | SIGTERM the child, fall back to one-shot `kotlinc` for *this* compile, count as a crash. |
| Daemon exits non-zero, broken pipe, or unparseable response | Count as a crash. Respawn up to 3 times per watcher session, no backoff. |
| 4th crash in one session | Log a warning, mark daemon permanently disabled for the rest of this watcher session, fall back to one-shot `kotlinc` for every subsequent rebuild. |
| kargo watcher exit (clean or signal) | `Drop` on `DaemonHandle` SIGTERMs the child, waits up to 2s, then SIGKILLs. |

`DaemonHandle` owns the `Child`, the stdin/stdout pipes, a mutex
around the request channel, and the restart counter. Its `Drop` impl
is the single source of truth for shutdown.

## 5. Scope: v0.3 vs v0.4

v0.3 ships:

- `--watch` reuses one daemon per session (this doc).
- `kargo build` is unchanged from v0.1 (no daemon).
- Helper script extraction at `~/.kargo/helpers/<sha256>/`.
- `DaemonHandle` with restart-up-to-3 and on-drop teardown.

v0.3 explicitly defers:

- Cross-invocation daemon: PID file at `~/.kargo/daemon.pid` plus a
  unix socket at `~/.kargo/daemon.sock`, shared across kargo
  invocations including one-shot `kargo build` (v0.4).
- Multi-version daemons keyed by `kotlin-compiler-embeddable`
  coordinate (v0.4, see `daemon-protocol.md` §7).
- Pipelined / concurrent compiles. Out of scope until v0.4.
- GC of stale `~/.kargo/helpers/<sha256>/` directories.

## 6. Helper script contract

Entry point: top-level script body of `compile-helper.kts`. There is no
`main` function — `kotlinc -script` runs the file's top level.

Behavior, in order:

1. Open `System.`​`in` as a buffered line reader, `System.out` as a
   line writer (auto-flushed after each line).
2. Loop: read one line. EOF → exit 0. Blank line → ignore.
3. Parse the line as JSON against the request schema in §3. Parse
   failure → write `{"id":null,"ok":false,"errors":[{"message":"bad request: <reason>"}]}` and continue.
4. Translate to `K2JVMCompilerArguments`:
   - `freeArgs` ← `sources`
   - `classpath` ← `classpath` joined by `File.pathSeparator`
   - `destination` ← `output`
   - `includeRuntime` ← `includeRuntime` (default true)
   - `jvmTarget` ← `jvmTarget` (default `"17"`)
   - `moduleName` ← `moduleName` if present
5. Invoke `K2JVMCompiler().exec(messageCollector, Services.EMPTY, args)`.
6. Drain the message collector. Map `CompilerMessageSeverity.ERROR` to
   the response's `errors` array, everything else to `diagnostics`
   with `severity` ∈ `{"warning","info","logging"}`.
7. Write one response line. Echo `id` from the request unchanged.
   `durationMs` = elapsed millis around the `exec` call only.
8. Loop.

Error semantics:

- Compiler returned a non-OK `ExitCode` **and** the collector has at
  least one error → `ok:false`, `errors` populated.
- Compiler returned non-OK but the collector is empty → `ok:false`,
  `errors:[{"message":"compiler exited <code> with no diagnostics"}]`.
  This is the "internal helper failure" case from §3 / protocol §5;
  kargo will count it as a crash.
- Any uncaught exception in the helper → print the stack to stderr,
  exit 1. kargo treats this as a crash via the broken-pipe path.

stderr is reserved for unstructured noise (JVM warnings, the
exception path) and is teed to kargo's debug log only.

## 7. Testing

`tests/it_daemon.rs`, marked `#[ignore]` because it requires a real
`kotlinc` on `PATH` and is too slow for the default `cargo test` run.
CI invokes it with `cargo test -- --ignored --test it_daemon`.

The test:

1. Writes `compile-helper.kts` to a tempdir (using `kargo`'s own
   `HELPER_SRC` const so the test can't drift from the binary).
2. Spawns `kotlinc -script <path>` directly, capturing stdin/stdout.
3. Sends a request to compile a one-file fixture under the tempdir;
   asserts a single response line with `ok:true` and that the named
   `output` jar exists on disk.
4. Sends a second request that intentionally fails to compile (a
   syntax error); asserts `ok:false` and at least one entry in
   `errors` with the expected `line` number.
5. Closes stdin; asserts the child exits 0 within 5s.

The test deliberately does **not** go through the full `DaemonHandle`
path — that's covered by `--watch` end-to-end tests. Its sole job is
to pin the wire protocol and helper script behavior so a v0.4 daemon
refactor can't break the contract silently.
