#!/usr/bin/env bash
set -euo pipefail

echo "==> Installing system dependencies via pacman..."
sudo pacman -S --needed --noconfirm rust

echo "==> Building pagekey (release)..."
cargo build --release

echo "==> Installing binary to ~/.local/bin/pagekey..."
mkdir -p "$HOME/.local/bin"
cp target/release/pagekey "$HOME/.local/bin/pagekey"
chmod +x "$HOME/.local/bin/pagekey"

echo ""
echo "Done! Make sure ~/.local/bin is in your PATH."
echo "Run 'pagekey --help' to get started."
