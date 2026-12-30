#!/bin/bash
# Every call of the compiler, without the folders of whoever builds: Rust writes the paths of source files into what it makes.
C="${CARGO_HOME:-$HOME/.cargo}"; exec "$@" --remap-path-prefix="$HOME=/home" --remap-path-prefix="$C=/cargo" --remap-path-prefix="$(cd "$(dirname "$0")" && pwd)=/src"
