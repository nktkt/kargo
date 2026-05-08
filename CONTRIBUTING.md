# Contributing to kargo

Thanks for considering a contribution! kargo is in its earliest days, which means feedback shapes the project more than code does. This guide is intentionally short.

## Ways to help

1. **Try it.** Run `kargo new`, poke at the CLI, and tell us where it surprised you.
2. **File issues.** Bug reports, feature requests, or "I tried to use kargo for X and hit a wall" stories — all welcome.
3. **Contribute code.** See below.

## Development setup

```bash
git clone https://github.com/nktkt/kargo.git
cd kargo
cargo build
cargo test
./target/debug/kargo --help
```

You need a recent Rust toolchain (1.75+). For end-to-end testing, a JDK 17+ and Kotlin compiler are useful but not required for the resolver/manifest layers.

## Code style

- `cargo fmt` and `cargo clippy --all-targets -- -D warnings` must pass.
- Prefer small, focused PRs. A 200-line change with a clear motivation beats a 2000-line one that does five things.
- Public APIs should have doc comments. Internal helpers don't need them.

## Commit messages

Follow conventional-style summaries:

```
feat(resolver): support classifier-qualified Maven coordinates
fix(cli): exit non-zero when add fails
docs(readme): clarify v0.1 scope
```

Use the body for *why*, not *what*.

## Architecture overview

```
src/
├── main.rs         # clap-based CLI entry point
├── manifest.rs     # kargo.toml schema (serde)
└── commands/
    ├── new.rs      # project scaffolding
    ├── add.rs      # manifest editing
    ├── build.rs    # kotlinc invocation (planned)
    └── ...         # one file per subcommand
```

Future modules under discussion: `resolver/` (Maven Central client), `compile/` (kotlinc daemon driver), `lock/` (lockfile reader/writer).

## Decision log

For non-trivial architectural choices we prefer a lightweight ADR in `docs/decisions/` (one markdown file per decision). This is overkill for small fixes — use judgement.

## Code of conduct

Be kind. Assume good intent. We follow the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct) until we have reason to write our own.

## License

By contributing, you agree that your contributions will be dual-licensed under MIT and Apache-2.0, matching the project's license.
