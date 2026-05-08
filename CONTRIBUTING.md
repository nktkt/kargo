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
├── coord.rs        # Maven coordinate parsing (group:artifact:version)
├── version.rs      # version constraints and semver-ish ordering
├── pom.rs          # POM parsing and dependency extraction
├── resolver.rs     # transitive dependency resolution
├── lockfile.rs     # kargo.lock reader/writer
├── cache.rs        # on-disk artifact cache (~/.kargo/cache)
├── kotlinc.rs      # kotlinc daemon driver
├── registry.rs     # Maven Central / remote registry client
├── status.rs       # progress reporting and TTY status lines
└── commands/
    ├── new.rs      # project scaffolding
    ├── init.rs     # initialize kargo in existing dir
    ├── add.rs      # manifest editing
    ├── remove.rs   # manifest editing
    ├── build.rs    # kotlinc invocation
    ├── run.rs      # build + run
    ├── test.rs     # test runner
    ├── clean.rs    # wipe build artifacts
    ├── install.rs  # install dependencies
    ├── import.rs   # import from existing Gradle/Maven projects
    ├── watch.rs    # rebuild on file change
    ├── fmt.rs      # source formatter
    ├── check.rs    # type-check without producing artifacts
    └── publish.rs  # publish to a registry
```

One file per subcommand; cross-cutting logic lives in the top-level modules.

## Releasing kargo

- Bump the version in `Cargo.toml`.
- Update `CHANGELOG.md` with the new release notes.
- Commit the bump and changelog together.
- Tag the commit `vX.Y.Z` (matching the Cargo.toml version).
- Push the tag — `.github/workflows/release.yml` fires automatically and builds the release artifacts.

## Running benchmarks

```bash
./scripts/bench.sh     # curated bench suite
cargo bench            # raw criterion harness
```

## Decision log

For non-trivial architectural choices we prefer a lightweight ADR in `docs/decisions/` (one markdown file per decision). This is overkill for small fixes — use judgement.

## Code of conduct

Be kind. Assume good intent. We follow the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct) until we have reason to write our own.

## License

By contributing, you agree that your contributions will be dual-licensed under MIT and Apache-2.0, matching the project's license.
