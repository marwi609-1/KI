#!/bin/sh
# Trunk-Hook nach dem Bau: Trunk trägt die Größe des WASM-Moduls vor wasm-opt in die Seite ein.
# Der Ladebalken braucht die echte, sonst bleibt er bei rund einem Viertel stehen.
set -eu
cd "$TRUNK_STAGING_DIR"
for wasm in *_bg.wasm; do
  size=$(wc -c < "$wasm")
  sed -i -E "s|($wasm', )[0-9]+|\1$size|" index.html
  grep -q "$wasm', $size," index.html || { echo "Größe von $wasm nicht eingetragen" >&2; exit 1; }
done
