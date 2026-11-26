#!/usr/bin/env bash
# Seek — one-liner install: curl -fsSL https://raw.githubusercontent.com/clumzzy/seek/main/install.sh | bash
# Or run locally: ./install.sh [--system]

set -euo pipefail

# Colors
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
RED='\033[0;31m'
NC='\033[0m'

info() { echo -e "${GREEN}[seek]${NC} $*"; }
warn() { echo -e "${YELLOW}[seek]${NC} $*"; }
err() { echo -e "${RED}[seek]${NC} $*" >&2; }

REPO_URL="https://github.com/0xClumzzy/seek"
REPO_DIR="$HOME/.local/share/seek"

# Parse args
INSTALL_SYSTEM=false
for arg in "$@"; do
    case "$arg" in
        --system) INSTALL_SYSTEM=true ;;
        -h|--help)
            echo "Usage: ./install.sh [--system]"
            echo "  --system  Install to /usr/local/bin (requires sudo)"
            echo "  (default) Install to ~/.local/bin"
            exit 0
            ;;
        *) err "Unknown arg: $arg"; exit 1 ;;
    esac
done

# If not in a seek repo, try to clone it
if [[ ! -f "Cargo.toml" ]] || ! grep -q 'name = "seek"' Cargo.toml 2>/dev/null; then
    info "Not in seek repo. Trying to clone..."
    rm -rf "$REPO_DIR"
    if git clone --depth 1 "$REPO_URL" "$REPO_DIR" 2>/dev/null; then
        cd "$REPO_DIR"
    else
        err "Could not clone $REPO_URL. Run this script from the seek project directory,"
        err "or push the repo to GitHub first for the one-liner to work."
        exit 1
    fi
fi

# Check for Rust
if ! command -v cargo &>/dev/null; then
    info "Rust not found. Installing via rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
else
    info "Rust found: $(cargo --version)"
fi

# Check for system dependencies (Linux)
if [[ "$(uname)" == "Linux" ]]; then
    info "Checking Linux dependencies..."
    # Try to detect package manager and install deps
    if command -v apt-get &>/dev/null; then
        sudo apt-get update -qq && sudo apt-get install -y -qq \
            libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev \
            librsvg2-dev patchelf \
            2>/dev/null || warn "Some packages may have failed; build may still work"
    elif command -v dnf &>/dev/null; then
        sudo dnf install -y gtk3-devel webkit2gtk4.1-devel librsvg2-devel patchelf \
            2>/dev/null || warn "Some packages may have failed; build may still work"
    elif command -v pacman &>/dev/null; then
        sudo pacman -S --needed --noconfirm gtk3 webkit2gtk-4.1 librsvg patchelf \
            2>/dev/null || warn "Some packages may have failed; build may still work"
    elif command -v zypper &>/dev/null; then
        sudo zypper install -y gtk3-devel webkit2gtk-4_1-devel librsvg-devel patchelf \
            2>/dev/null || warn "Some packages may have failed; build may still work"
    else
        warn "Unknown package manager. Ensure gtk3, webkit2gtk, librsvg, patchelf are installed."
    fi
fi

# Build
info "Building seek (release)..."
cargo build --release

# Verify
BIN="./target/release/seek"
if [[ ! -x "$BIN" ]]; then
    err "Build failed — binary not found at $BIN"
    exit 1
fi
info "Build successful: $BIN"

# Install to PATH
if $INSTALL_SYSTEM; then
    DEST="/usr/local/bin/seek"
    info "Installing to $DEST (sudo)..."
    sudo cp "$BIN" "$DEST"
else
    DEST_DIR="$HOME/.local/bin"
    DEST="$DEST_DIR/seek"
    mkdir -p "$DEST_DIR"
    info "Installing to $DEST..."
    cp "$BIN" "$DEST"
    # Ensure ~/.local/bin is in PATH
    if [[ ":$PATH:" != *":$DEST_DIR:"* ]]; then
        warn "Add $DEST_DIR to your PATH:"
        echo '  export PATH="$HOME/.local/bin:$PATH"'
        echo "  (or re-login if already in your shell config)"
    fi
fi

info "Done! Run: seek"