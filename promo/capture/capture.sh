#!/usr/bin/env bash
# Re-records the HQ UI captures (assets/hq/*.mp4) from the live WASM demos.
# Needs: Google Chrome, ffmpeg with h264_nvenc (an NVIDIA GPU), node, wasm-pack.
set -euo pipefail
HERE="$(cd "$(dirname "$0")" && pwd)"; PROMO="$(dirname "$HERE")"; REPO="$(dirname "$PROMO")"
OUT="$PROMO/assets/hq"; mkdir -p "$OUT"
[ -d "$HERE/node_modules/puppeteer-core" ] || (cd "$HERE" && npm install --no-save puppeteer-core)
[ -f "$REPO/docs-site/public/demo/pkg/crisol_web_bg.wasm" ] || bash "$REPO/docs-site/scripts/build-web-demo.sh"
python3 -m http.server 8765 --bind 127.0.0.1 --directory "$REPO/docs-site/public" >/dev/null 2>&1 & SERVER=$!
trap 'kill $SERVER' EXIT; sleep 1
B="http://127.0.0.1:8765/demo/?theme=github-dark&scene="
rec() { VW=${4:-960} VH=${5:-540} node "$HERE/record.mjs" "$1" "$OUT/$2.mp4" "$HERE/clips/$3.mjs"; }
rec "${B}shell" shell shell
rec "${B}menus" menus menus
rec "${B}toasts" toasts toasts
rec "${B}overlays" dialogs dialogs
rec "${B}icons" icons icons
rec "${B}plot-live" live live
rec "${B}plot-animations" anim anim
rec "${B}plot-3d-surface" surface surface
rec "${B}plot-select" select select
rec "${B}viewer" viewer viewer 640 360
rec "http://127.0.0.1:8765/demo/circuit/" circuit circuit
