# scripts

Helper scripts for distributing and installing kargo.

## `install.sh`

End-user installer that downloads the latest prebuilt `kargo` binary from the
[GitHub Releases page](https://github.com/nktkt/kargo/releases) and drops it
into `$HOME/.local/bin` (or `$KARGO_INSTALL_DIR`).

It detects the host OS (Darwin / Linux) and architecture (x86_64 / aarch64),
fetches the matching `kargo-<target>.tar.gz` asset, verifies the SHA256 if a
`.sha256` sidecar is published, and installs the binary.

### One-liner install

```sh
curl -fsSL https://raw.githubusercontent.com/nktkt/kargo/main/scripts/install.sh | sh
```

Pin a version with `KARGO_VERSION=v0.1.2` or override the install dir with
`KARGO_INSTALL_DIR=/usr/local/bin`. Windows users should grab a release archive
manually until a native installer ships.
