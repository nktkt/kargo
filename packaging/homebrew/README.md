# Homebrew packaging for kargo

This directory holds the source-of-truth Homebrew formula template used to
publish kargo to the project's Homebrew tap.

## Tap repository

The published tap lives in a separate repository: **`nktkt/homebrew-kargo`**.
Homebrew taps must follow the `homebrew-<name>` naming convention, so the
formula itself is not vendored in this repo — only the template that
generates it.

## Release flow

On each tagged release (e.g. `v0.2.0`), the release workflow:

1. Builds prebuilt binary archives for the four supported targets:
   - macOS x86_64 (Intel)
   - macOS arm64 (Apple Silicon)
   - Linux x86_64
   - Linux aarch64
2. Computes the SHA-256 of each archive.
3. Reads `packaging/homebrew/kargo.rb.template` and substitutes the
   `__VERSION__`, `__URL_<TARGET>__`, and `__SHA256_<TARGET>__` placeholders
   with the new values.
4. Commits the rendered file to `nktkt/homebrew-kargo` at `Formula/kargo.rb`.

The template in this repo is therefore the canonical definition; do not edit
the rendered formula in the tap repo by hand — changes there will be
overwritten on the next release.

## Manual install

Once the tap is set up, end users install kargo with:

```sh
brew install nktkt/kargo/kargo
```

Homebrew implicitly taps `nktkt/homebrew-kargo` on first use. To upgrade
later, `brew upgrade kargo` picks up the latest tagged release.
