#!/bin/sh
# kargo installer
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/nktkt/kargo/main/scripts/install.sh | sh
#
# Environment variables:
#   KARGO_INSTALL_DIR  Override install dir (default: $HOME/.local/bin)
#   KARGO_VERSION      Pin a specific release tag (default: latest)

set -eu
# Use pipefail when supported (bash/zsh/modern dash); ignore on POSIX-only sh.
# shellcheck disable=SC3040
(set -o pipefail 2>/dev/null) && set -o pipefail

REPO="nktkt/kargo"
BIN_NAME="kargo"
INSTALL_DIR="${KARGO_INSTALL_DIR:-$HOME/.local/bin}"

info()  { printf '\033[1;34m==>\033[0m %s\n' "$*"; }
warn()  { printf '\033[1;33m==>\033[0m %s\n' "$*" >&2; }
error() { printf '\033[1;31merror:\033[0m %s\n' "$*" >&2; exit 1; }

# ---------------------------------------------------------------------------
# Pre-flight: required tools
# ---------------------------------------------------------------------------
if ! command -v curl >/dev/null 2>&1; then
    error "curl is required but not installed.
       On Debian/Ubuntu: sudo apt-get install curl
       On Fedora/RHEL:   sudo dnf install curl
       On macOS:         curl ships with the OS (try reinstalling Command Line Tools)."
fi

if ! command -v tar >/dev/null 2>&1; then
    error "tar is required but not installed."
fi

# ---------------------------------------------------------------------------
# Detect platform
# ---------------------------------------------------------------------------
OS_RAW="$(uname -s)"
ARCH_RAW="$(uname -m)"

case "$OS_RAW" in
    MINGW*|MSYS*|CYGWIN*|Windows*)
        warn "Windows detected ($OS_RAW)."
        warn "A native Windows installer is not yet available."
        warn "Track progress at https://github.com/$REPO/issues and check"
        warn "the Releases page for prebuilt .zip archives in the meantime:"
        warn "  https://github.com/$REPO/releases/latest"
        exit 1
        ;;
    Darwin) OS="apple-darwin" ;;
    Linux)  OS="unknown-linux-gnu" ;;
    *) error "unsupported operating system: $OS_RAW" ;;
esac

case "$ARCH_RAW" in
    x86_64|amd64) ARCH="x86_64" ;;
    aarch64|arm64) ARCH="aarch64" ;;
    *) error "unsupported architecture: $ARCH_RAW" ;;
esac

TARGET="${ARCH}-${OS}"
info "Detected platform: ${TARGET}"

# ---------------------------------------------------------------------------
# Resolve release tag
# ---------------------------------------------------------------------------
if [ -n "${KARGO_VERSION:-}" ]; then
    TAG="$KARGO_VERSION"
    info "Using pinned version: $TAG"
else
    info "Fetching latest release tag from GitHub..."
    API_URL="https://api.github.com/repos/${REPO}/releases/latest"
    # Parse tag_name from JSON without depending on jq.
    TAG="$(curl -fsSL "$API_URL" \
        | grep -E '"tag_name"[[:space:]]*:' \
        | head -n 1 \
        | sed -E 's/.*"tag_name"[[:space:]]*:[[:space:]]*"([^"]+)".*/\1/')"
    if [ -z "$TAG" ]; then
        error "could not determine latest release tag (is $API_URL reachable?)"
    fi
    info "Latest release: $TAG"
fi

ARCHIVE_NAME="${BIN_NAME}-${TARGET}.tar.gz"
DOWNLOAD_URL="https://github.com/${REPO}/releases/download/${TAG}/${ARCHIVE_NAME}"
SHA_URL="${DOWNLOAD_URL}.sha256"

# ---------------------------------------------------------------------------
# Download + extract in a temp dir
# ---------------------------------------------------------------------------
TMPDIR="$(mktemp -d 2>/dev/null || mktemp -d -t kargo-install)"
trap 'rm -rf "$TMPDIR"' EXIT INT TERM

ARCHIVE_PATH="${TMPDIR}/${ARCHIVE_NAME}"

info "Downloading ${DOWNLOAD_URL}"
if ! curl -fsSL "$DOWNLOAD_URL" -o "$ARCHIVE_PATH"; then
    error "failed to download $DOWNLOAD_URL
       Check that release '$TAG' includes an asset named '$ARCHIVE_NAME'."
fi

# Best-effort SHA256 verification (only if sidecar exists)
SHA_PATH="${TMPDIR}/${ARCHIVE_NAME}.sha256"
if curl -fsSL "$SHA_URL" -o "$SHA_PATH" 2>/dev/null; then
    info "Verifying SHA256..."
    EXPECTED="$(awk '{print $1}' "$SHA_PATH")"
    if command -v sha256sum >/dev/null 2>&1; then
        ACTUAL="$(sha256sum "$ARCHIVE_PATH" | awk '{print $1}')"
    elif command -v shasum >/dev/null 2>&1; then
        ACTUAL="$(shasum -a 256 "$ARCHIVE_PATH" | awk '{print $1}')"
    else
        warn "no sha256sum/shasum available; skipping checksum verification"
        ACTUAL=""
        EXPECTED=""
    fi
    if [ -n "$EXPECTED" ] && [ -n "$ACTUAL" ] && [ "$EXPECTED" != "$ACTUAL" ]; then
        error "checksum mismatch!
       expected: $EXPECTED
       actual:   $ACTUAL"
    fi
    [ -n "$EXPECTED" ] && [ -n "$ACTUAL" ] && info "Checksum OK"
else
    warn "no .sha256 sidecar found at $SHA_URL (skipping verification)"
fi

info "Extracting archive..."
tar -xzf "$ARCHIVE_PATH" -C "$TMPDIR"

# Locate the extracted binary (may be at the top level or under a subdir).
if [ -f "${TMPDIR}/${BIN_NAME}" ]; then
    SRC_BIN="${TMPDIR}/${BIN_NAME}"
else
    SRC_BIN="$(find "$TMPDIR" -type f -name "$BIN_NAME" -perm -u+x 2>/dev/null | head -n 1)"
    if [ -z "$SRC_BIN" ]; then
        SRC_BIN="$(find "$TMPDIR" -type f -name "$BIN_NAME" 2>/dev/null | head -n 1)"
    fi
fi

if [ -z "${SRC_BIN:-}" ] || [ ! -f "$SRC_BIN" ]; then
    error "could not find '$BIN_NAME' binary inside $ARCHIVE_NAME"
fi

# ---------------------------------------------------------------------------
# Install
# ---------------------------------------------------------------------------
mkdir -p "$INSTALL_DIR"
DEST="${INSTALL_DIR}/${BIN_NAME}"

install -m 0755 "$SRC_BIN" "$DEST" 2>/dev/null || {
    cp "$SRC_BIN" "$DEST"
    chmod 0755 "$DEST"
}

# ---------------------------------------------------------------------------
# Success message
# ---------------------------------------------------------------------------
printf '\n'
info "kargo $TAG installed to $DEST"

case ":${PATH:-}:" in
    *":${INSTALL_DIR}:"*)
        info "Run 'kargo --help' to get started."
        ;;
    *)
        warn "$INSTALL_DIR is not on your PATH."
        warn "Add this to your shell profile (e.g. ~/.bashrc, ~/.zshrc):"
        printf '\n    export PATH="%s:$PATH"\n\n' "$INSTALL_DIR"
        warn "Then restart your shell, or run: export PATH=\"$INSTALL_DIR:\$PATH\""
        ;;
esac
