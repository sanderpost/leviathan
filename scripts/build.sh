#!/usr/bin/env bash
# Builds the Rust bindings and the Swift app, then assembles build/Leviathan.app
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONFIG="${1:-release}"
# Optional env: VERSION (CFBundleShortVersionString), BUILD_NUMBER (CFBundleVersion),
# UNIVERSAL=1 to build an arm64 + x86_64 binary (used by the release workflow).
if [[ -z "${VERSION:-}" ]]; then
  tag="$(git -C "$ROOT" describe --tags --abbrev=0 --match 'v[0-9]*.[0-9]*.[0-9]*' 2>/dev/null || true)"
  if [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$ ]]; then
    VERSION="${tag#v}"
  else
    VERSION="0.1.0"
  fi
fi
BUILD_NUMBER="${BUILD_NUMBER:-1}"
UNIVERSAL="${UNIVERSAL:-0}"
export MACOSX_DEPLOYMENT_TARGET=14.0

SWIFT_ARCH_FLAGS=()
NAME="Leviathan"
BUNDLE_ID="dev.leviathan.app"
if [[ "$CONFIG" == "debug" ]]; then
  NAME="Leviathan Dev"
  BUNDLE_ID="dev.leviathan.app.debug"
  echo "==> Building Rust bindings (debug)"
  "$ROOT/scripts/generate-bindings.sh" debug
elif [[ "$UNIVERSAL" == "1" ]]; then
  echo "==> Building Rust bindings (universal)"
  # Generate Swift sources from a host build first; lipo afterwards so the
  # generator cannot overwrite the fat archive with a single-arch library.
  "$ROOT/scripts/generate-bindings.sh" release
  (cd "$ROOT/bindings" \
    && cargo build --release --target aarch64-apple-darwin \
    && cargo build --release --target x86_64-apple-darwin)
  mkdir -p "$ROOT/bindings/target/release"
  lipo -create \
    "$ROOT/bindings/target/aarch64-apple-darwin/release/libleviathan_bindings.a" \
    "$ROOT/bindings/target/x86_64-apple-darwin/release/libleviathan_bindings.a" \
    -output "$ROOT/bindings/target/release/libleviathan_bindings.a"
  SWIFT_ARCH_FLAGS=(--arch arm64 --arch x86_64)
else
  echo "==> Building Rust bindings"
  "$ROOT/scripts/generate-bindings.sh" release
fi

# UniFFI generation needs the cdylib, but Swift must link the static archive.
rm -f "$ROOT/bindings/target/debug/libleviathan_bindings.dylib" \
      "$ROOT/bindings/target/release/libleviathan_bindings.dylib"

echo "==> Building Swift app ($CONFIG)"
BIN="$(cd "$ROOT/app" && swift build -c "$CONFIG" ${SWIFT_ARCH_FLAGS[@]+"${SWIFT_ARCH_FLAGS[@]}"} --show-bin-path)/Leviathan"
# SwiftPM doesn't track changes to the external Rust archive.
if [[ "$CONFIG" == "debug" && "$ROOT/bindings/target/debug/libleviathan_bindings.a" -nt "$BIN" ]]; then
  rm -f "$BIN"
fi
(cd "$ROOT/app" && swift build -c "$CONFIG" ${SWIFT_ARCH_FLAGS[@]+"${SWIFT_ARCH_FLAGS[@]}"})

APP="$ROOT/build/$NAME.app"
SPARKLE="$ROOT/app/.build/artifacts/sparkle/Sparkle"
FRAMEWORK="$APP/Contents/Frameworks/Sparkle.framework"
echo "==> Assembling $APP"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$ROOT/assets/AppIcon.icns" "$APP/Contents/Resources/AppIcon.icns"
cp "$BIN" "$APP/Contents/MacOS/Leviathan"
ditto "$SPARKLE/Sparkle.xcframework/macos-arm64_x86_64/Sparkle.framework" "$FRAMEWORK"
cp "$SPARKLE/LICENSE" "$APP/Contents/Resources/Sparkle-LICENSE"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>$NAME</string>
    <key>CFBundleDisplayName</key><string>$NAME</string>
    <key>CFBundleIdentifier</key><string>$BUNDLE_ID</string>
    <key>CFBundleExecutable</key><string>Leviathan</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
PLIST
if [[ "$CONFIG" != "debug" ]]; then
  cat >> "$APP/Contents/Info.plist" <<PLIST
    <key>SUFeedURL</key><string>https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml</string>
    <key>SUPublicEDKey</key><string>lArjl8Uu/mQa9+tArrV9T0mM/hjMQa964bwL/2bwgDc=</string>
    <key>SUEnableAutomaticChecks</key><true/>
    <key>SURequireSignedFeed</key><true/>
    <key>SURequireFeedBundleIdentifier</key><true/>
    <key>SUVerifyUpdateBeforeExtraction</key><true/>
PLIST
fi
cat >> "$APP/Contents/Info.plist" <<PLIST
    <key>LSMinimumSystemVersion</key><string>14.0</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Folder</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.folder</string></array>
        </dict>
    </array>
</dict>
</plist>
PLIST

# Sign Sparkle from the inside out. Only local builds may fall back to ad hoc.
IDENTITY="Developer ID Application: Sander Post (T7276ASJRN)"
if [[ "$CONFIG" == "debug" ]]; then
  IDENTITY="-"
elif [[ "${GITHUB_ACTIONS:-}" != "true" ]] && ! security find-identity -v -p codesigning | grep -F "$IDENTITY" >/dev/null; then
  IDENTITY="-"
fi
echo "==> Signing with $IDENTITY"
SIGN=(codesign --force --sign "$IDENTITY")
if [[ "$CONFIG" != "debug" ]]; then SIGN+=(--options runtime); fi
if [[ "$IDENTITY" != "-" ]]; then SIGN+=(--timestamp); fi
FW="$FRAMEWORK/Versions/B"
"${SIGN[@]}" "$FW/XPCServices/Installer.xpc"
"${SIGN[@]}" --preserve-metadata=entitlements "$FW/XPCServices/Downloader.xpc"
"${SIGN[@]}" "$FW/Autoupdate"
"${SIGN[@]}" "$FW/Updater.app"
"${SIGN[@]}" "$FRAMEWORK"
"${SIGN[@]}" "$APP"
codesign --verify --deep --strict "$APP"
echo "==> Done: open \"$APP\""
