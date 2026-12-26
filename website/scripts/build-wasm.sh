#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
WEBSITE_DIR="$(cd "$SCRIPT_DIR/.." && pwd)"
CRATE_DIR="$WEBSITE_DIR/wasm/liquid-glass"
OUT_DIR="$WEBSITE_DIR/public/wasm"
OUT_FILE="$OUT_DIR/liquid_glass.wasm"

mkdir -p "$OUT_DIR"

if [[ -f "$CRATE_DIR/Cargo.lock" ]]; then
  cargo build --release --locked --target wasm32-unknown-unknown --manifest-path "$CRATE_DIR/Cargo.toml"
else
  cargo build --release --target wasm32-unknown-unknown --manifest-path "$CRATE_DIR/Cargo.toml"
fi

cp "$CRATE_DIR/target/wasm32-unknown-unknown/release/clipx_glass_core.wasm" "$OUT_FILE"
ls -lh "$OUT_FILE"
