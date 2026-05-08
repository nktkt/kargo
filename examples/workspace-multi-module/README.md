# workspace-multi-module

A minimal kargo v0.4 workspace containing two members:

- `greeter-lib` — a library exposing a `greet(name)` function.
- `greeter-app` — an application with a `main` entry point.

## Layout

```
workspace-multi-module/
├── kargo.toml          # [workspace] members = ["greeter-lib", "greeter-app"]
├── greeter-lib/
│   ├── kargo.toml
│   └── src/main/kotlin/Greeter.kt
└── greeter-app/
    ├── kargo.toml
    └── src/main/kotlin/Main.kt
```

## Building

Run `kargo build` at the workspace root. Kargo discovers each member listed
under `[workspace].members` and builds them in declaration order
(`greeter-lib` first, then `greeter-app`). Each member produces its own
`target/` output directory.

## v0.4 limitations

- **No path-based inter-member dependencies yet.** In v0.4, members cannot
  declare each other as dependencies via `path = "../greeter-lib"`. Each
  member compiles in isolation; `greeter-app` cannot call `greet()` from
  `greeter-lib` in this release. Path dependencies are planned for v0.5.
- **No shared workspace lockfile.** v0.4 resolves dependencies per-member.
  A single shared `kargo.lock` at the workspace root is also planned for v0.5.
