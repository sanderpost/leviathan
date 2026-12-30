#!/usr/bin/env bash
# Generates Swift bindings from the UniFFI crate. Safe to rerun.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
CONFIG="${1:-debug}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
PROFILE=()
LIBDIR="debug"
if [[ "$CONFIG" == "release" ]]; then
  PROFILE=(--release)
  LIBDIR="release"
fi
(cd "$ROOT/bindings" && cargo build --features generator --bin bindgen ${PROFILE[@]+"${PROFILE[@]}"})
(cd "$ROOT/bindings" && cargo build --lib ${PROFILE[@]+"${PROFILE[@]}"})
OUT="$ROOT/bindings/target/generated"
mkdir -p "$OUT"
(cd "$ROOT/bindings" && "target/$LIBDIR/bindgen" generate \
  --library "target/$LIBDIR/libleviathan_bindings.dylib" \
  --language swift --out-dir target/generated --no-format)
mkdir -p "$ROOT/app/Sources/Leviathan/Generated" "$ROOT/app/Sources/LeviathanFFI"
cp "$OUT/leviathan_bindings.swift" "$ROOT/app/Sources/Leviathan/Generated/leviathan_bindings.swift"
cp "$OUT/leviathan_bindingsFFI.h" "$ROOT/app/Sources/LeviathanFFI/leviathan_bindingsFFI.h"
cp "$OUT/leviathan_bindingsFFI.modulemap" "$ROOT/app/Sources/LeviathanFFI/module.modulemap"
