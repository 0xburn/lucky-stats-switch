#!/bin/bash
# Builds the plugin -> out/plugin.zip (our file and the Nintendo block, laid out like an SD card).
# Needs Rust (rustup.rs) and cargo-skyline: cargo install --locked cargo-skyline && cargo skyline update-std
set -euo pipefail
cd "$(dirname "$0")"; ROOT="$PWD"; export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
export RUSTC_WRAPPER="$ROOT/rustc.sh"
(cd switch && cargo skyline build --release)
NRO="$CARGO_TARGET_DIR/aarch64-skyline-switch/release/liblucky_courier.nro"
if grep -aq "$HOME" "$NRO"; then echo "the plugin still names a folder of yours: do not share it" >&2; exit 1; fi
P=atmosphere/contents/01006A800016E000/romfs/skyline/plugins; rm -rf out/plugin; mkdir -p "out/plugin/$P"
cp "$NRO" "out/plugin/$P/"; cp -R sd/. out/plugin/; cp THIRD-PARTY.txt out/plugin/lucky-stats-third-party.txt
rm -f out/plugin.zip; (cd out/plugin && zip -qrX ../plugin.zip . -x '*.DS_Store'); shasum -a 256 "$NRO" out/plugin.zip
