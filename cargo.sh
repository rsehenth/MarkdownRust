#!/bin/sh
# Runs cargo with a toolchain and package cache that belong to this project only.
cd "$(dirname "$0")" || exit 1
export CARGO_HOME="$PWD/.tools/cargo-home"
[ -n "${MR_RUSTUP_HOME:-}" ] || exec cargo "$@"
export RUSTUP_HOME="$MR_RUSTUP_HOME"
[ -d "$RUSTUP_HOME/toolchains" ] || { echo "MR_RUSTUP_HOME has no toolchains folder" >&2; exit 1; }
toolchain=$(ls -d "$RUSTUP_HOME"/toolchains/*/bin | head -1)
PATH="$(cygpath -u "$toolchain"):$PATH" exec "$toolchain/cargo.exe" "$@"
