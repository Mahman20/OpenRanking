#!/usr/bin/env bash
# Downloads a prebuilt llama.cpp (llama-server + its libraries) into src-tauri/engine/.
# Usage: scripts/fetch-engine.sh win|linux      (needs: gh, curl, unzip/tar)
set -euo pipefail
OS="${1:?usage: fetch-engine.sh win|linux}"
case "$OS" in
  win)   PAT='bin-win-cpu-x64\\.zip$' ;;
  linux) PAT='bin-ubuntu-x64\\.(zip|tar\\.gz)$' ;;
  *) echo "unknown OS $OS"; exit 1 ;;
esac

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
URL=$(gh api 'repos/ggml-org/llama.cpp/releases?per_page=15' \
  --jq "[.[] | .assets[] | select(.name | test(\"$PAT\")) | .browser_download_url][0] // empty")
if [ -z "$URL" ]; then
  echo "No matching llama.cpp build found. Newest release assets:"
  gh api 'repos/ggml-org/llama.cpp/releases?per_page=1' --jq '.[0].assets[].name'
  exit 1
fi
echo "Using $URL"

TMP="$(mktemp -d)"
curl -fsSL "$URL" -o "$TMP/pkg"
case "$URL" in
  *.zip) if command -v unzip >/dev/null; then (cd "$TMP" && unzip -q pkg)
         else (cd "$TMP" && (python3 -m zipfile -e pkg . 2>/dev/null || python -m zipfile -e pkg .)); fi ;;
  *)     (cd "$TMP" && tar xzf pkg) ;;
esac
BIN=$(find "$TMP" -type f \( -name 'llama-server' -o -name 'llama-server.exe' \) | head -1)
[ -n "$BIN" ] || { echo "llama-server not found in package"; exit 1; }
SRC="$(dirname "$BIN")"

OUT="$ROOT/src-tauri/engine"
rm -rf "$OUT"; mkdir -p "$OUT"
cp "$BIN" "$OUT/"
# shared libraries next to the server (follow symlinks so plain files get bundled)
find "$SRC" -maxdepth 1 \( -name '*.dll' -o -name '*.so' -o -name '*.so.*' \) -exec cp -L {} "$OUT/" \;
LIC=$(find "$TMP" -maxdepth 3 -iname 'LICENSE*' | head -1)
[ -n "$LIC" ] && cp "$LIC" "$OUT/LICENSE-llama.cpp.txt"
echo "$URL" > "$OUT/SOURCE.txt"
ls -la "$OUT"
