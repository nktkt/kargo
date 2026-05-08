#!/usr/bin/env bash
# Run all criterion benchmarks for kargo.
set -euo pipefail

if ! command -v cargo >/dev/null 2>&1; then
    echo "error: cargo not found on PATH" >&2
    echo "install Rust from https://rustup.rs/ and try again" >&2
    exit 1
fi

# cd to project root (parent of scripts/)
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$SCRIPT_DIR/.."

echo "==> Running parser benchmarks"
cargo bench --bench parser_bench

echo "==> Running resolver benchmarks"
cargo bench --bench resolver_bench

echo
echo "Reports written to target/criterion/"
