#!/bin/sh
# Build chonk and install chonk.app into /Applications (or the folder given).
# Usage: scripts/install-macos.sh [folder]
set -eu
cd "$(dirname "$0")/.."
DEST=${1:-/Applications}
VERSION=$(grep -m1 '^version' Cargo.toml | cut -d '"' -f2)
cargo build --release --locked
scripts/macos-app.sh target/release/chonk "$VERSION" "$DEST"
echo "Installed $DEST/chonk.app ($VERSION)"
