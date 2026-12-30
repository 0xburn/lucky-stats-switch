#!/bin/bash
# For a console with no Smash mods yet: the plugin and everything it needs, for the SD card -> out/card.zip
# The other parts come from their authors' own pages (parts.txt), and each has to have the SHA-256 written there. card.sh [plugin.zip]
set -euo pipefail
cd "$(dirname "$0")"; ZIP="${1:-out/plugin.zip}"; [ -f "$ZIP" ] || { echo "no $ZIP: run build.sh, or give the plugin.zip of a release" >&2; exit 1; }
sum() { if command -v sha256sum >/dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1; }
rm -rf out/card; mkdir -p out/card out/downloads
grep -v '^#' parts.txt | while IFS='|' read -r name want to url; do
  name="$(echo "$name" | xargs)"; want="$(echo "$want" | xargs)"; to="out/card/$(echo "$to" | xargs)"; url="$(echo "$url" | xargs)"; file="out/downloads/$want-$(basename "$url")"
  [ -f "$file" ] || { curl -sfL --max-time 300 -o "$file.part" "$url"; mv "$file.part" "$file"; }
  [ "$(sum "$file")" = "$want" ] || { mv "$file" "$file.wrong"; echo "$name is not the file in parts.txt: $file.wrong" >&2; exit 1; }
  mkdir -p "$to"; case "$url" in *.zip) unzip -qo "$file" -d "$to";; *) cp "$file" "$to/$(basename "$url")";; esac; echo "$name"
done
unzip -qo "$ZIP" -d out/card; rm -f out/card.zip; (cd out/card && zip -qrX ../card.zip . -x '*.DS_Store'); echo "made out/card.zip"
