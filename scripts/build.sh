#!/usr/bin/env bash
# Builds the Rust core and the Swift app, then assembles build/Leviathan.app
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONFIG="${1:-release}"
# Optional env: VERSION (CFBundleShortVersionString), BUILD_NUMBER (CFBundleVersion),
# UNIVERSAL=1 to build an arm64 + x86_64 binary (used by the release workflow).
VERSION="${VERSION:-0.1.0}"
BUILD_NUMBER="${BUILD_NUMBER:-1}"
UNIVERSAL="${UNIVERSAL:-0}"
export MACOSX_DEPLOYMENT_TARGET=14.0

SWIFT_ARCH_FLAGS=()
if [[ "$UNIVERSAL" == "1" ]]; then
  echo "==> Building Rust core (universal)"
  (cd "$ROOT/core" \
    && cargo build --release --target aarch64-apple-darwin \
    && cargo build --release --target x86_64-apple-darwin)
  # Package.swift links from core/target/release, so put the fat lib there.
  mkdir -p "$ROOT/core/target/release"
  lipo -create \
    "$ROOT/core/target/aarch64-apple-darwin/release/libleviathan_core.a" \
    "$ROOT/core/target/x86_64-apple-darwin/release/libleviathan_core.a" \
    -output "$ROOT/core/target/release/libleviathan_core.a"
  SWIFT_ARCH_FLAGS=(--arch arm64 --arch x86_64)
else
  echo "==> Building Rust core"
  (cd "$ROOT/core" && cargo build --release)
fi

echo "==> Building Swift app ($CONFIG)"
(cd "$ROOT/app" && swift build -c "$CONFIG" ${SWIFT_ARCH_FLAGS[@]+"${SWIFT_ARCH_FLAGS[@]}"})
BIN="$(cd "$ROOT/app" && swift build -c "$CONFIG" ${SWIFT_ARCH_FLAGS[@]+"${SWIFT_ARCH_FLAGS[@]}"} --show-bin-path)/Leviathan"

APP="$ROOT/build/Leviathan.app"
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
    <key>CFBundleName</key><string>Leviathan</string>
    <key>CFBundleDisplayName</key><string>Leviathan</string>
    <key>CFBundleIdentifier</key><string>dev.leviathan.app</string>
    <key>CFBundleExecutable</key><string>Leviathan</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>$VERSION</string>
    <key>CFBundleVersion</key><string>$BUILD_NUMBER</string>
    <key>SUFeedURL</key><string>https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml</string>
    <key>SUPublicEDKey</key><string>lArjl8Uu/mQa9+tArrV9T0mM/hjMQa964bwL/2bwgDc=</string>
    <key>SUEnableAutomaticChecks</key><true/>
    <key>SURequireSignedFeed</key><true/>
    <key>SURequireFeedBundleIdentifier</key><true/>
    <key>SUVerifyUpdateBeforeExtraction</key><true/>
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
if [[ "${GITHUB_ACTIONS:-}" != "true" ]] && ! security find-identity -v -p codesigning | grep -F "$IDENTITY" >/dev/null; then
  IDENTITY="-"
fi
echo "==> Signing with $IDENTITY"
SIGN=(codesign --force --options runtime --sign "$IDENTITY")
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
