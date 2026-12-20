#!/bin/sh

set -eu

cd "${TRUNK_STAGING_DIR:?}"

coi_source=https://raw.githubusercontent.com/gzuidhof/coi-serviceworker/7b1d2a092d0d2dd2b7270b6f12f13605de26f214
curl -fsSL "$coi_source/coi-serviceworker.js" -o coi-serviceworker.js
curl -fsSL "$coi_source/LICENSE" -o coi-serviceworker.LICENSE

set -- *_bg.wasm
if [ "$#" -ne 1 ] || [ ! -f "$1" ]; then
  echo "Expected exactly one generated WASM file" >&2
  exit 1
fi

wasm=$1
module=${wasm%_bg.wasm}.js
if [ ! -f "$module" ]; then
  echo "Missing matching JavaScript module: $module" >&2
  exit 1
fi

gzip -n -6 "$wasm"
compressed=$wasm.gz
printf '{"module":"%s","wasm":"%s","compressed_bytes":%s}\n' \
  "$module" "$compressed" "$(wc -c <"$compressed")" >lacuna-build.json
