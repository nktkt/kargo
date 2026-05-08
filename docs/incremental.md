# Incremental rebuild (v0.2)

This document specifies the incremental-rebuild behaviour landing in v0.2. It
is deliberately scoped to what fits behind the existing `kargo build` entry
point in `src/commands/build.rs`; the more invasive per-source fingerprinting
work is sketched in section 6 and deferred to v0.3.

## 1. The problem

In v0.1, `kargo build` unconditionally invokes `kotlinc` as a subprocess (see
`kotlinc::compile` in `src/kotlinc.rs`). Even when no source has changed, the
JVM still cold-starts — on a warm 2024-vintage laptop this is roughly 1–2 s
before a single byte of Kotlin is parsed. For a "no-op" rebuild that is the
entire wall-clock cost.

The `--watch` mode planned for v0.2 makes this acute: every save would
trigger a full kotlinc invocation, and noisy filesystem events (swap files,
IDE indexers) would each pay the JVM tax. Without an early-exit, watch mode
cannot meet the v0.2 exit criterion of "rebuilds incrementally in under
500 ms".

## 2. Approach: mtime-based skip

v0.2 takes the simplest possible approach that handles the common case:
compare modification times. After loading the manifest and lockfile, but
*before* calling `kotlinc::compile`, `build::run` checks whether the output
JAR is up to date.

The output JAR at `target/<profile>/<name>.jar` is considered fresh iff:

1. The JAR exists and is a regular file.
2. The JAR's mtime is strictly greater than the mtime of every `.kt` file
   returned by `kotlinc::collect_kt_sources`.
3. The JAR's mtime is strictly greater than the mtime of `kargo.toml`.
4. The JAR's mtime is strictly greater than the mtime of `kargo.lock`.
5. The fingerprint stamp (section 3) matches the current build configuration.

If all five hold, kotlinc is not invoked. Otherwise the existing v0.1 code
path runs unchanged and writes a fresh JAR plus a fresh stamp.

We use `>` rather than `>=` so that two writes within the same filesystem
tick (HFS+ has 1 s mtime granularity) err on the side of rebuilding. Cargo
makes the same choice for the same reason.

## 3. Fingerprint stamp file

mtime alone cannot detect changes to *how* we invoke kotlinc — bumping
`jvm_target` from `"17"` to `"21"` in `kargo.toml` does not retroactively
mtime any source file, but the resulting bytecode is different. To catch
those cases we write a small stamp file at:

```
target/<profile>/.fingerprint
```

The stamp is a TOML document with these fields:

```toml
kotlinc_version = "2.0.20"
edition         = "2024"
jvm_target      = "21"
classpath_hash  = "blake3:7e2a…"     # hash of sorted classpath URLs
sources_hash    = "blake3:c401…"     # hash of sorted source-set paths
```

- `kotlinc_version` is captured by running `kotlinc -version` once per build
  and parsing the first line. A mismatch (user upgraded Kotlin) forces a
  rebuild — emitted bytecode and stdlib references change between compiler
  versions.
- `edition` mirrors `package.edition` in `kargo.toml` (currently always
  unset; reserved for future language-edition gating).
- `jvm_target` mirrors `package.jvm_target`.
- `classpath_hash` is `blake3` over the newline-joined, lexically sorted
  list of absolute classpath JAR paths from `build::jar_classpath_from_lock`.
  Paths only — see limitation 5.3.
- `sources_hash` is `blake3` over the newline-joined, lexically sorted list
  of source paths from `collect_kt_sources`. Catches additions and (most)
  deletions even when no surviving file's mtime moved.

If `.fingerprint` is missing, unreadable, or any field disagrees with the
current invocation, we treat the build as not-fresh and run a full rebuild.
After a successful kotlinc invocation, we overwrite `.fingerprint`
atomically (`write` to `.fingerprint.tmp`, then `rename`).

## 4. Status output

When the skip path fires, `kargo build` prints the existing `Fresh` status
line provided by `status::fresh` in `src/status.rs`:

```
       Fresh kargo v0.1.0
```

…followed by the same `Finished` line the slow path prints, with elapsed
time on the order of milliseconds (the cost of the mtime stats and the
stamp parse). The format mirrors Cargo's `Fresh` output and reuses the cyan
colour already wired up in `status.rs`. No new status verb is introduced.

## 5. Limitations of mtime-only

These are known gaps; users who hit them can work around with `kargo clean`
(section 8). Closing them is the v0.3 work.

1. **Source deletions are not always detected.** If a `.kt` file is
   deleted, its mtime is gone; the survivors plus the JAR may still satisfy
   condition 2. The `sources_hash` field catches deletions that change the
   *set* of sources, but only because the stamp is consulted alongside.
2. **Import-only edits with no body change.** Adding `import foo.Bar`
   changes mtime, so we *do* rebuild. But adding a new public member to a
   transitively-depended-on JAR does not touch any source mtime in this
   package. v0.2 does not detect this; v0.3's content-hashed fingerprint
   will.
3. **Dependency JAR content changes.** We hash classpath URLs (paths), not
   contents. Cached Maven artifacts are immutable so path-equality implies
   content-equality — but `SNAPSHOT` versions and locally-substituted JARs
   break this. Users on `SNAPSHOT` deps should `kargo clean` between
   updates.
4. **Clock skew.** A source written by another machine (NFS, shared build
   cache, `git checkout` of a future-dated branch) can have an mtime ahead
   of the JAR's. v0.2 conservatively rebuilds — wasteful but correct.

## 6. v0.3 plan: per-source content fingerprints

v0.3 follows Cargo's `target/.fingerprint/<unit>/` layout: one fingerprint
file per compilation unit, recording a content hash of every input. On
rebuild we re-hash inputs; only units whose hash changed get recompiled.
This requires teaching kotlinc to compile a subset of sources against
previously-emitted classes, which the Kotlin compiler daemon (also v0.2
work) makes tractable. Until then, v0.2's all-or-nothing skip is a strict
improvement over v0.1's always-invoke-kotlinc.

## 7. Interaction with `--watch`

`kargo build --watch` (v0.2) wires a `notify`-based filesystem watcher
rooted at `src/main/kotlin`, `kargo.toml`, and `kargo.lock`. Every event
debounces into a call to `build::run`. With section 2's skip, the steady
state is:

- Editor writes a file → mtime moves forward → JAR is now older → kotlinc
  runs → JAR mtime moves forward.
- Editor's autosave touches a `.swp` / `.kt~` file kotlinc never sees →
  watcher fires anyway → `build::run` recomputes mtimes → JAR is still
  newer than every `.kt` → skip path fires → `Fresh` printed in <50 ms.

The skip is what makes watch mode pleasant. Without it, every spurious
filesystem event would cost a JVM startup.

## 8. Forcing a clean rebuild

Two supported escape hatches, both already exist:

- `kargo clean` (`src/commands/clean.rs`) removes `target/` and `.kargo/`,
  which incidentally removes the stamp. Next build is a full rebuild.
- `rm -rf target/` — equivalent for the build half; leaves `.kargo/`
  untouched.

There is no `kargo build --force` flag in v0.2. `kargo clean && kargo
build` is the canonical phrasing and matches Cargo precedent.

## 9. Edge cases

1. **First build in a fresh checkout.** No JAR exists, so condition 1
   fails and we take the slow path. Stamp is written on success.
2. **JAR exists but stamp is missing** (e.g. user upgraded kargo from a
   pre-stamp v0.1.x). Treated as not-fresh. Full rebuild, stamp is
   written. No warning — this is expected on first v0.2 run.
3. **`kargo.toml` touched but content unchanged** (`touch kargo.toml`).
   Condition 3 fails, full rebuild. Wasteful but rare and obviously
   user-initiated; not worth content-hashing the manifest in v0.2.
4. **Switching profile** from `dev` to `release`. The two profiles write
   to different `target/<profile>/` directories with independent stamps,
   so each is independently fresh. This is the correct behaviour and falls
   out of the design for free.
5. **Stamp present but unreadable** (truncated, corrupted, written by a
   future kargo with new fields). `toml::from_str` errors → treat as
   not-fresh → full rebuild → stamp is overwritten with a current-format
   document. We log nothing; the rebuild itself is the user-visible
   signal.
