# Watch Mode (v0.2, planned)

This is a forward-looking spec. Watch mode is not yet implemented; this document
fixes the design before we write code so the CLI surface and behavior are
agreed up front.

## CLI surface

Watch mode is a `--watch` flag on the existing build-graph subcommands:

```
kargo build --watch
kargo run   --watch
kargo test  --watch
```

We considered a top-level `kargo watch <subcommand>` (the cargo-watch shape).
**Recommendation: use the flag form.** Reasons:

- `--watch` composes with all the existing flags (`--release`, `--target`,
  `-p <pkg>`) without us re-plumbing them through a wrapper subcommand.
- It keeps watch mode an attribute of the action, not a separate command,
  which mirrors how users already think about it ("rebuild on save").
- `cargo-watch` exists as a separate crate precisely because cargo itself
  refused to add `--watch`; we don't have that constraint and should learn
  from it. See "Cargo-watch comparison" below.

`-w` is reserved as a short alias. `--watch` is mutually exclusive with
`--no-default-features` style flags only insofar as the underlying subcommand
already handles them; watch mode adds no new conflicts.

## What gets watched

Recursive watches are registered on:

| Path                  | Purpose                                       |
| --------------------- | --------------------------------------------- |
| `src/main/kotlin/`    | Production source.                            |
| `src/test/kotlin/`    | Test source (watched even for `build`/`run`). |
| `kargo.toml`          | Manifest changes re-resolve dependencies.     |
| `kargo.lock`          | Lockfile drift triggers a rebuild.            |

We do **not** watch `target/`, `.git/`, or any dotfile-prefixed directory at
the workspace root. Resource directories (`src/main/resources/`) are out of
scope for v0.2 and will be added when the resource pipeline lands.

A change to `kargo.toml` causes a full re-resolve before the rebuild; a change
to a `.kt` file goes straight to the incremental compile path.

## Debounce

Filesystem events are coalesced with a **200 ms** trailing debounce: after
the last event in a burst, we wait 200 ms of quiet and then kick off one
rebuild. Events that arrive during a rebuild are queued and trigger a single
follow-up rebuild after the current one finishes (no rebuild storms, no
dropped changes).

200 ms was chosen to swallow editor save patterns that emit several events
per save (write temp + rename + chmod) without making the user wait on
single-key saves. It is not currently configurable; if real workloads need
tuning we can add `--watch-debounce <ms>` in v0.3.

## Failure handling

If a rebuild fails (compile error, manifest parse error, dependency
resolution failure), kargo:

1. Prints the error to stderr exactly as a non-watch invocation would.
2. Prints a single-line `watching for changes...` footer.
3. Continues watching. The watcher itself does not exit.

Test failures under `kargo test --watch` are likewise non-fatal to the watch
loop. Only a watcher-level error (e.g. inotify exhaustion, OS refusing to
register the watch) terminates the process, with a non-zero exit code.

## Shutdown

`Ctrl-C` (SIGINT) triggers a clean shutdown:

1. The signal handler flips an atomic `shutdown` flag.
2. Any in-flight `kargo build` is allowed to finish OR is interrupted at the
   next safe point (between compiler invocations); we do **not** kill the
   Kotlin compiler mid-call, because that leaves `target/` in a half-written
   state.
3. The notify watcher is dropped, releasing OS-level watches.
4. The process exits 0 on a graceful stop, 130 on SIGINT-during-build.

A second `Ctrl-C` within 2 seconds escalates to an immediate exit.

## Implementation notes

- Watcher: [`notify-debouncer-mini`](https://docs.rs/notify-debouncer-mini)
  (built on `notify`). Cross-platform: FSEvents on macOS, inotify on Linux,
  ReadDirectoryChangesW on Windows.
- v0.2 ships **macOS and Linux only**. Windows compiles but is not part of
  the test matrix; we'll promote it to supported in v0.3 once we have a CI
  runner.
- The watcher runs on its own thread; debounced event batches are sent over
  an `mpsc::channel` to the main loop, which owns the build invocation.
- Each rebuild is a fresh in-process call to the same code path used by
  `kargo build` (no subprocess), so we get incremental rebuild behavior for
  free — see next section.

## Interaction with incremental rebuild

v0.2 also introduces a source-mtime-keyed incremental build cache. `--watch`
intentionally does **not** know about this; it just calls `kargo build` after
each debounced batch. When no `.kt` mtime has actually advanced past the last
build's recorded snapshot (e.g. the user saved a file with no changes, or a
build tool touched a file), the build short-circuits in milliseconds and
prints `Finished (up-to-date)`. This is the desired layering: watch mode
decides *when* to rebuild, the build cache decides *whether* there is work
to do.

## Cargo-watch comparison

Inspiration is taken from [`cargo-watch`](https://github.com/watchexec/cargo-watch),
specifically:

- Trailing debounce as the default.
- Continuing to watch through build failures.
- Clearing the screen between runs (we will offer `--watch-clear`, off by
  default; cargo-watch turns it on, which we think is too aggressive when
  errors scroll off-screen).

Differences:

- We integrate `--watch` into kargo itself rather than shipping a separate
  binary, so users don't `cargo install` anything extra.
- We do not support running arbitrary post-build shell commands in v0.2.
  If demand is real we'll add `--watch-exec '<cmd>'` later; for now,
  composing with shell loops is fine.

## Sample session

```
$ kargo build --watch
   Compiling hello v0.1.0 (/Users/n/code/hello)
    Finished dev [unoptimized] target(s) in 3.41s
watching for changes...

# user edits src/main/kotlin/Main.kt, saves
   Compiling hello v0.1.0 (/Users/n/code/hello)
error: Main.kt:7:5: unresolved reference: prntln
    Finished with errors in 0.42s
watching for changes...

# user fixes the typo, saves
   Compiling hello v0.1.0 (/Users/n/code/hello)
    Finished dev [unoptimized] target(s) in 0.51s
watching for changes...

# user touches an unrelated file
    Finished (up-to-date) in 0.04s
watching for changes...

^C
shutting down...
$
```
