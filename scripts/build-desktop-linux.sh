#!/usr/bin/env bash
# Build the Linux desktop packages inside Ubuntu 22.04.
# Usage: scripts/build-desktop-linux.sh [amd64|arm64]
# Output: build/desktop/
set -euo pipefail

arch="${1:-amd64}"
case "$arch" in
  amd64) platform=linux/amd64 ;;
  arm64) platform=linux/arm64 ;;
  *) echo "Expected amd64 or arm64" >&2; exit 1 ;;
esac

root="$(cd "$(dirname "$0")/.." && pwd)"
command -v docker >/dev/null || { echo "Docker is required." >&2; exit 1; }

docker run --rm --platform "$platform" \
  -v "$root:/src" -w /src \
  -e DEBIAN_FRONTEND=noninteractive \
  ubuntu:22.04 bash -lc '
    set -euo pipefail
    apt-get update
    apt-get install -y --no-install-recommends ca-certificates curl build-essential cmake pkg-config \
      dpkg-dev file squashfs-tools zstd libfontconfig1-dev libfreetype-dev libwayland-dev \
      libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev libssl-dev
    if ! command -v cargo >/dev/null; then
      curl --proto "=https" --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable
    fi
    . "$HOME/.cargo/env"
    if ! command -v dotnet >/dev/null; then
      curl -fsSL https://dot.net/v1/dotnet-install.sh | bash -s -- --channel 8.0
    fi
    export DOTNET_ROOT="$HOME/.dotnet"
    export PATH="$DOTNET_ROOT:$DOTNET_ROOT/tools:$PATH"
    dotnet tool update -g vpk --version 1.3.39-g8d2844f || dotnet tool install -g vpk --version 1.3.39-g8d2844f
    cargo build --release --locked --manifest-path desktop/Cargo.toml --bin leviathan-desktop
    version="$(sed -n "s/^version = \"\(.*\)\"/\1/p" desktop/Cargo.toml | head -1)"
    bash packaging/linux-packages.sh "$version"
  '
