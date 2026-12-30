#!/usr/bin/env bash
set -euo pipefail

sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  build-essential cmake pkg-config dpkg-dev file squashfs-tools zstd \
  libfontconfig1-dev libfreetype-dev libwayland-dev \
  libx11-dev libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libvulkan-dev \
  libssl-dev
