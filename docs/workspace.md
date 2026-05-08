# Workspaces and Multi-Module Projects (v0.4)

Kargo v0.4 introduces the `[workspace]` table, which lets a single repository
hold several Kargo packages (a library, a few sub-libraries, an application,
etc.) and operate on them with one command.

This guide covers the schema, what v0.4 actually does, the limitations you
should know about before adopting workspaces, and the v0.5 plan.

## Schema

A workspace is declared in a top-level `kargo.toml` that contains **only** a
`[workspace]` table — no `[package]`, no `[dependencies]`. This file is called
the *workspace root manifest*.

```toml
# ./kargo.toml  (workspace root)
[workspace]
members = ["lib-a", "lib-b", "app"]
```

`members` is a list of directory paths, relative to the workspace root. Each
listed directory must contain its own `kargo.toml` — a normal package
manifest with a `[package]` table and (optionally) dependencies.

Globs and the `exclude` key are **not** supported in v0.4. You must list
every member explicitly.

## Member manifests

Each member directory has a regular `kargo.toml` exactly as documented in
[`manifest-spec.md`](./manifest-spec.md). Workspace membership is invisible
to the manifest itself — you can take any existing single-package project,
drop it into a workspace member directory, and it will keep working.

```toml
# ./lib-a/kargo.toml
[package]
name    = "lib-a"
version = "0.1.0"
kotlin  = "2.0.20"

[dependencies]
"org.jetbrains.kotlinx:kotlinx-coroutines-core" = "1.8.1"
```

## What v0.4 does

When Kargo is invoked at the workspace root, it detects the `[workspace]`
table and dispatches per-member.

### `kargo build`

Iterates `members` in declaration order and runs `kargo build` in each
member directory. Output goes under each member's own `target/`:

```
$ kargo build
   Compiling lib-a v0.1.0 (./lib-a)
    Finished lib-a in 1.4s
   Compiling lib-b v0.1.0 (./lib-b)
    Finished lib-b in 0.9s
   Compiling app   v0.1.0 (./app)
    Finished app   in 2.1s
```

If any member fails, Kargo stops and reports the failing member; later
members are not built.

### `kargo install`

Same iteration. Each member resolves and downloads its own dependencies into
the shared Kargo cache (`~/.kargo/cache`). Members do not share a manifest
of resolved versions — see "Limitations" below.

### `kargo run`

Running has no useful default in a workspace, so it requires picking a member
explicitly:

```
$ kargo run
error: workspace has 3 members; pick one with -p <name>

$ kargo run -p app
   Compiling app v0.1.0 (./app)
    Finished app in 2.1s
     Running ./app/target/app.jar
Hello from app!
```

`-p <name>` matches the `name` field of the member's `[package]` table (not
the directory name, though they're usually the same).

`-p` also works with `kargo build` and `kargo install` if you want to act on
a single member.

## Limitations in v0.4

- **No path dependencies between members.** A member cannot depend on another
  workspace member. Each member resolves all of its dependencies from Maven
  Central (or its declared repositories). If `app` needs `lib-a`, you must
  publish `lib-a` first or vendor it.
- **No shared `kargo.lock`.** Every member writes its own lockfile in its own
  directory. Two members that depend on the same library can end up with
  different resolved versions. A shared root lockfile is planned for v0.5.
- **No `exclude` list.** Only `members` is honored. To skip a directory,
  leave it out of `members`.
- **No workspace-level `[dependencies]` inheritance.** You cannot define
  versions once at the root and reuse them. Each member repeats its own.
- **Glob patterns in `members` are not expanded.** `"crates/*"` is treated
  as a literal directory name and will fail to resolve.

## Example layout

A complete three-member workspace:

```
my-project/
  kargo.toml            # workspace root: [workspace] members = [...]
  lib-a/
    kargo.toml          # [package] name = "lib-a"
    src/main/kotlin/... # library sources
  lib-b/
    kargo.toml          # [package] name = "lib-b"
    src/main/kotlin/...
  app/
    kargo.toml          # [package] name = "app"
    src/main/kotlin/Main.kt
```

Root manifest:

```toml
[workspace]
members = ["lib-a", "lib-b", "app"]
```

From the root: `kargo build` builds all three; `kargo run -p app` runs the
binary; `cd lib-a && kargo build` still works on a single member in
isolation.

## Comparison with Cargo workspaces

If you've used Cargo, the v0.4 model will feel like a stripped-down version:

| Feature                          | Cargo | Kargo v0.4 |
| -------------------------------- | ----- | ---------- |
| `[workspace] members = [...]`    | yes   | yes        |
| `exclude = [...]`                | yes   | no         |
| Glob patterns in `members`       | yes   | no         |
| Path deps between members        | yes   | **no**     |
| Shared lockfile at root          | yes   | **no**     |
| `[workspace.dependencies]`       | yes   | no         |
| `-p <pkg>` selector              | yes   | yes        |
| Virtual manifest (no `[package]`)| yes   | yes        |

The headline difference is path deps + shared lockfile. Until v0.5 lands,
Kargo workspaces are essentially "run the same command in N directories"
with a uniform CLI — useful, but not yet a true monorepo tool.

## v0.5 plan

The v0.5 milestone targets the gaps above:

- **Shared `kargo.lock` at the workspace root.** A single resolution pass
  unifies versions across all members, matching Cargo's behavior.
- **Path dependencies between members.** `lib-b` will be able to declare
  `lib-a = { path = "../lib-a" }` and pick up local changes without
  publishing.
- **Transitive workspace dep resolution.** Building `app` will automatically
  rebuild `lib-a` and `lib-b` if their sources changed, in topological
  order.
- **`exclude` and glob support** in the `[workspace]` table.

Until then, treat v0.4 workspaces as a convenience for running commands
across loosely-coupled members, not as a substitute for a build graph.
