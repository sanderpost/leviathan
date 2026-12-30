#!/usr/bin/env bash
# Build the Linux desktop packages: tarball, AppImage, and .deb.
set -euo pipefail

version="${1:?Expected a version like 0.2.0}"
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

bin="desktop/target/release/leviathan-desktop"
[[ -x "$bin" ]] || { echo "Missing $bin; build the desktop client first." >&2; exit 1; }

out="build/desktop"
mkdir -p "$out"
stage="$(mktemp -d)"
trap 'rm -rf "$stage"' EXIT

# Portable tarball.
tar_root="$stage/leviathan-desktop-${version}-linux-x86_64"
mkdir -p "$tar_root"
install -m755 "$bin" "$tar_root/leviathan-desktop"
install -m644 LICENSE "$tar_root/LICENSE"
tar -C "$stage" -czf "$out/leviathan-desktop-${version}-linux-x86_64.tar.gz" "leviathan-desktop-${version}-linux-x86_64"

# AppImage. Runtime libraries stay on the host, matching the .deb dependencies.
appdir="$stage/Leviathan.AppDir"
mkdir -p "$appdir/usr/bin" "$appdir/usr/share/applications" "$appdir/usr/share/icons/hicolor/scalable/apps"
install -m755 "$bin" "$appdir/usr/bin/leviathan-desktop"
install -m644 packaging/leviathan-desktop.desktop "$appdir/usr/share/applications/leviathan-desktop.desktop"
install -m644 packaging/leviathan-desktop.desktop "$appdir/leviathan-desktop.desktop"
install -m644 assets/icon.svg "$appdir/usr/share/icons/hicolor/scalable/apps/leviathan-desktop.svg"
install -m644 assets/icon.svg "$appdir/leviathan-desktop.svg"
cat > "$appdir/AppRun" <<'EOF'
#!/bin/sh
here="$(dirname "$(readlink -f "$0")")"
exec "$here/usr/bin/leviathan-desktop" "$@"
EOF
chmod +x "$appdir/AppRun"

tool="${APPIMAGETOOL:-}"
if [[ -z "$tool" ]]; then
  tool="$stage/appimagetool"
  curl -fsSL -o "$tool" https://github.com/AppImage/appimagetool/releases/download/continuous/appimagetool-x86_64.AppImage
  chmod +x "$tool"
fi
ARCH=x86_64 "$tool" --appimage-extract-and-run "$appdir" "$root/$out/Leviathan-${version}-x86_64.AppImage"

bash packaging/deb.sh "$version"

# Velopack feed, full package, and delta package for in-app updates.
if command -v vpk >/dev/null 2>&1; then
  pack="$stage/velopack-pack"
  mkdir -p "$pack" "$root/build/velopack"
  install -m755 "$bin" "$pack/leviathan-desktop"
  notes="$stage/notes.md"
  printf 'Leviathan %s\n' "$version" > "$notes"
  vpk pack -u dev.leviathan.desktop -v "$version" -p "$pack" -e leviathan-desktop \
    --packTitle Leviathan --packAuthors "Rico &amp; Sander" --channel linux \
    --releaseNotes "$notes" -o "$root/build/velopack"
  cp -a "$root/build/velopack/." "$out/"
else
  echo "vpk is not installed; skipped Velopack Linux packages." >&2
fi
