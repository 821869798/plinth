#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT_DIR="$ROOT/site/public/wasm"
cd "$ROOT"
SOURCE="$(python3 scripts/wasm-assets.py source)"

mkdir -p "$OUT_DIR"

echo "==> Building plinth-web (wasm32-unknown-unknown release)..."
cargo build \
  --manifest-path "$ROOT/Cargo.toml" \
  --locked \
  -p plinth-web \
  --target wasm32-unknown-unknown \
  --release

WASM_IN="${CARGO_TARGET_DIR:-$ROOT/target}/wasm32-unknown-unknown/release/plinth_web.wasm"

echo "==> Generating JS/TS bindings via wasm-bindgen..."
wasm-bindgen \
  "$WASM_IN" \
  --target web \
  --out-dir "$OUT_DIR"

WASM_OUT="$OUT_DIR/plinth_web_bg.wasm"
if command -v wasm-opt >/dev/null 2>&1; then
  echo "==> Optimizing Wasm binary with wasm-opt -Os..."
  wasm-opt -Os --enable-bulk-memory --enable-nontrapping-float-to-int "$WASM_OUT" -o "$WASM_OUT"
fi

python3 scripts/wasm-assets.py write "$SOURCE"

echo "==> Built Wasm assets:"
ls -lh "$OUT_DIR/plinth_web.js" "$WASM_OUT" "$OUT_DIR/fonts"
