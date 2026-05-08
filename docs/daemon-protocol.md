# kargo compiler daemon protocol (v0.2 reserved)

This document specifies the line-delimited JSON protocol kargo will use to
drive a long-lived Kotlin compiler subprocess. It is a design reservation:
**no code in `src/` implements this yet** as of v0.1, and v0.2 may slip the
implementation to v0.3. If shipped code disagrees with this doc, the code
wins — file a PR against this file.

## 1. Motivation

Every `kargo build` today does `Command::new("kotlinc").spawn()`, paying the
full JVM cold-start cost on each invocation: ~900ms–1500ms of class loading,
JIT warm-up, and stdlib resolution before a single line of user code is
parsed. On a trivially-edited single-file project, observed wall time is
dominated by this constant. `kargo --watch` and an interactive `kargo shell`
(planned v0.3) hit it on every keystroke-triggered rebuild, which makes them
feel unusable.

The fix is to keep the JVM hot between builds within one kargo session.
Subsequent compiles reuse the warm JIT and the already-loaded
`kotlin-compiler-embeddable` classes, dropping the per-build floor to the
~50–200ms range that K2JVMCompiler itself needs.

## 2. Status

**Not yet implemented.** v0.1 ships subprocess-per-build via `kotlinc.rs`.
This document reserves the design so v0.2 can land without bikeshedding,
and so the v0.1 `kotlinc.rs` API can be shaped to swap in the daemon
backend behind the same trait. If v0.2 ships without it, the work moves
to v0.3 unchanged.

## 3. Architecture

Chosen approach: **in-session JVM child via stdin JSON**.

- kargo spawns one JVM subprocess at the start of a `--watch` loop or an
  interactive shell session. Plain one-shot `kargo build` invocations on
  the command line keep using the v0.1 subprocess path — a single build
  cannot amortize startup.
- The JVM child runs a tiny Kotlin script (§8) that loads
  `org.jetbrains.kotlin.cli.jvm.K2JVMCompiler` from the embeddable jar
  already on kargo's resolved classpath, and enters a read-respond loop
  on stdin.
- kargo writes one JSON request per line to the child's stdin; the child
  writes exactly one JSON response per line to stdout. stderr is reserved
  for unstructured diagnostics, teed to kargo's debug log. Newlines inside
  JSON values are forbidden — both sides emit compact, single-line JSON.

The child is not a server: no socket, no port, no auth. It is owned by
exactly one kargo process, communicates only over inherited pipes, and
dies with its parent.

## 4. Request schema

```
{"op":"compile","sources":["src/Main.kt"],"classpath":["~/.kargo/cache/maven/.../foo.jar"],"output":"target/app.jar","include_runtime":true,"jvm_target":"17","module_name":"app"}
```

- `op` (required) — currently only `"compile"`. Future: `"shutdown"`, `"ping"`.
- `sources` (required) — absolute or kargo-cwd-relative paths; kargo
  expands globs before sending.
- `classpath` (required) — fully-resolved jar paths from `lockfile.rs`.
  The daemon does not touch the resolver.
- `output` (required) — output jar path.
- `include_runtime` (default true) — passes `-include-runtime`.
- `jvm_target` (default `"17"`) — JVM bytecode target.
- `module_name` (optional) — passed as `-module-name`.

## 5. Response schema

Success:

```
{"ok":true,"output":"target/app.jar","duration_ms":1234,"warnings":[{"file":"src/Main.kt","line":12,"column":5,"message":"unused parameter"}]}
```

Failure:

```
{"ok":false,"errors":[{"file":"src/Main.kt","line":7,"column":1,"message":"unresolved reference: foo"}]}
```

`duration_ms` measures only the K2JVMCompiler call, not protocol overhead.
A response with `ok:false` and an empty `errors` array signals an internal
helper failure (e.g. compiler crash) and triggers the restart logic in §9.

## 6. Lifecycle

- **Spawn** lazily on the first `compile` op of a session — never up
  front, since `kargo --watch` may exit before the first edit.
- **Reuse** for every subsequent build in the same kargo invocation.
  Requests are strictly serialized; no request ID, no concurrent builds.
- **Kill** on kargo exit: SIGTERM, then SIGKILL after a 2s grace. Both
  the watch-loop signal handler and the normal exit path must call this;
  a leaked daemon would pin the embeddable jar's class loader.

## 7. v0.3+ extensions

Out of scope for v0.2; listed so the v0.2 protocol does not paint itself
into a corner.

- **System-wide daemon** with a PID file at `~/.kargo/daemon.pid` and a
  unix socket at `~/.kargo/daemon.sock`, shared across kargo invocations.
  Requires socket perms 0600 and a shutdown-on-idle timer.
- **Multi-version support**: one daemon per Kotlin compiler version, keyed
  by the resolved `kotlin-compiler-embeddable` coordinate. The PID file
  becomes a directory of `<version>.pid` files.

## 8. The Kotlin helper script

The daemon body is a ~30-line Kotlin script, not a separately-built jar.
Keeping it as source means kargo doesn't need a build step for itself, and
the user can read what's running on their machine.

It is embedded in the kargo binary at compile time via
`include_str!("helpers/compile-helper.kt")` and extracted on first use to
`~/.kargo/helpers/compile-helper.kt`. The extracted file is content-addressed
by SHA-256 of the embedded bytes; mismatches are overwritten. The JVM is
launched as:

```
java -cp <kotlin-compiler-embeddable.jar> \
     org.jetbrains.kotlin.cli.jvm.K2JVMCompiler \
     -script ~/.kargo/helpers/compile-helper.kt
```

The script's job is exactly: read a line from stdin, parse JSON (using the
`org.json` classes already on the embeddable classpath), translate to
`K2JVMCompilerArguments`, invoke `K2JVMCompiler().exec(...)`, collect the
`MessageCollector` output, write one JSON line to stdout, loop.

## 9. Failure modes

- **Child crash** (non-zero exit, broken pipe, unparseable response).
  kargo restarts the daemon up to 3 times per session with no backoff —
  the JVM is either healthy or it isn't, sleeping doesn't help. On the
  4th failure kargo logs a warning, falls back to one-shot `kotlinc` for
  the rest of the session, and suppresses further restart attempts.
- **Hang** (no response within 60s, configurable via `KARGO_DAEMON_TIMEOUT`).
  SIGTERM the child; counts as a crash for the restart budget.
- **Protocol mismatch**. Counts as a crash. An old kargo talking to a
  new helper script must not silently succeed.
