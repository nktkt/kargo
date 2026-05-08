# kargo benchmarks

Criterion-based microbenchmarks for kargo v0.2.

## Benches

- **parser_bench** — measures throughput of the manifest parser on a range
  of representative inputs (small/medium/large `Cargo.toml` fixtures). It
  exercises the tokenizer plus AST construction paths and is the right
  place to look when changing parser internals.
- **resolver_bench** — measures version resolution time across realistic
  dependency graphs. Useful for tracking regressions in the SAT/PubGrub
  core and the version-selection heuristics.

## Running

From the project root:

```sh
./scripts/bench.sh        # runs both benches in sequence
cargo bench               # equivalent: runs all benches
cargo bench --bench parser_bench    # one bench only
```

## Reports

Criterion writes HTML reports and raw measurements to
`target/criterion/`. Open `target/criterion/report/index.html` in a
browser to view comparisons across runs.

## Dependencies

`criterion` is declared in `[dev-dependencies]` in `Cargo.toml`, so it is
only pulled in for `cargo bench` / `cargo test` and never ships with the
library or binary.
