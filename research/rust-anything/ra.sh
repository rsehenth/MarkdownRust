#!/bin/sh
# Runs Rust Anything 6.4.0 with every cache and home folder inside research/rust-anything.
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
export RUSTUP_HOME="${MR_RUSTUP_HOME:-$root/.tools/rustup}"
export CARGO_HOME="$root/.tools/cargo-home"
toolchain=$(ls -d "$RUSTUP_HOME"/toolchains/*/bin | head -1)
export PATH="$(cygpath -u "$toolchain"):$PATH"
home=$(cygpath -w "$here/.home")
export HOME="$home" USERPROFILE="$home" LOCALAPPDATA="$home\\local" APPDATA="$home\\roaming" npm_config_cache="$home\\npm"
exec "${RUST_ANYTHING:-$here/bin/rust-anything.exe}" "$@"
