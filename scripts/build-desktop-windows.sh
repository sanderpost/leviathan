#!/usr/bin/env bash
# Cross-compile the Windows desktop client and pack it with Velopack.
# Usage: scripts/build-desktop-windows.sh
# Output: build/desktop/ and build/velopack/
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

command -v cargo >/dev/null || { echo "Rust is required." >&2; exit 1; }
command -v clang >/dev/null || { echo "clang is required for cargo-xwin." >&2; exit 1; }
command -v lld-link >/dev/null || command -v lld >/dev/null || { echo "lld is required for cargo-xwin." >&2; exit 1; }

rustup target add x86_64-pc-windows-msvc
if ! command -v cargo-xwin >/dev/null; then
  cargo install cargo-xwin --locked
fi

export XWIN_ACCEPT_LICENSE="${XWIN_ACCEPT_LICENSE:-1}"
cargo xwin build --release --locked --manifest-path desktop/Cargo.toml --bin leviathan-desktop --target x86_64-pc-windows-msvc

exe="desktop/target/x86_64-pc-windows-msvc/release/leviathan-desktop.exe"
[[ -f "$exe" ]] || { echo "Missing $exe" >&2; exit 1; }

if ! command -v vpk >/dev/null; then
  echo "vpk is required to pack the Windows build. Install it with: dotnet tool install -g vpk --version 1.3.39-g8d2844f" >&2
  exit 1
fi

version="$(sed -n 's/^version = "\(.*\)"/\1/p' desktop/Cargo.toml | head -1)"
pack="$(mktemp -d)"
trap 'rm -rf "$pack"' EXIT
cp "$exe" "$pack/leviathan-desktop.exe"
notes="$(mktemp)"
printf 'Leviathan %s\n' "$version" > "$notes"
mkdir -p build/velopack build/desktop
# The [win] directive is required to pack a Windows app from macOS or Linux.
vpk [win] pack -u dev.leviathan.desktop -v "$version" -p "$pack" -e leviathan-desktop.exe \
  --packTitle Leviathan --packAuthors "Rico &amp; Sander" --channel win --runtime win-x64 \
  --releaseNotes "$notes" -o build/velopack
cp -a build/velopack/. build/desktop/
rm -f "$notes"
echo "Windows packages are in build/desktop/"
