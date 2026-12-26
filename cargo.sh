#!/bin/sh
# Runs cargo with a toolchain and package cache that belong to this project only.
cd "$(dirname "$0")" || exit 1
export RUSTUP_HOME="${MR_RUSTUP_HOME:-$PWD/.tools/rustup}"
export CARGO_HOME="$PWD/.tools/cargo-home"
toolchain=$(ls -d "$RUSTUP_HOME"/toolchains/*/bin | head -1)
PATH="$(cygpath -u "$toolchain"):$PATH" exec "$toolchain/cargo.exe" "$@"
