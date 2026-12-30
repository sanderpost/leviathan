#!/usr/bin/env bash
set -euo pipefail

version="${1:?Expected a version like 0.2.0}"
dpkg --validate-version "$version"
[[ "$(dpkg --print-architecture)" == amd64 ]]
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/leviathan-desktop"
install -Dm755 desktop/target/release/leviathan-desktop "$pkg/usr/bin/leviathan-desktop"
install -Dm644 LICENSE "$pkg/usr/share/doc/leviathan-desktop/copyright"
install -Dm644 assets/icon.svg "$pkg/usr/share/icons/hicolor/scalable/apps/leviathan-desktop.svg"
install -Dm644 packaging/leviathan-desktop.desktop "$pkg/usr/share/applications/leviathan-desktop.desktop"

# Infer versioned ELF dependencies, then add Git and libraries loaded at runtime.
mkdir -p "$stage/debian" "$pkg/DEBIAN" build/desktop
: > "$stage/debian/control"
deps=$(cd "$stage" && dpkg-shlibdeps -O leviathan-desktop/usr/bin/leviathan-desktop)
cat > "$pkg/DEBIAN/control" <<EOF
Package: leviathan-desktop
Version: $version
Architecture: amd64
Maintainer: Leviathan <sanderpost@users.noreply.github.com>
Depends: ${deps#shlibs:Depends=}, git, xdg-utils, libfontconfig1, libvulkan1, libwayland-client0, libxcb1
Description: Leviathan Git client (experimental)
EOF
dpkg-deb --root-owner-group --build "$pkg" "build/desktop/leviathan-desktop_${version}_amd64.deb"
