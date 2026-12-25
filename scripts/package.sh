#!/bin/sh
# scripts/package.sh [OUT] [TARGET]: builds Elements for TARGET (aarch64 Gizlet OS by default,
# desktop targets, or wasm32-unknown-emscripten for the web) and assembles the .gzl package.
# The pictures and props are the same everywhere but on the web. They are a pack of their own, the TARGET "art".
# Adapted from gizlet/overeaten & gizlet/lights-on (MIT).
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
out=${1:-$root/dist/element}
target=${2:-aarch64-unknown-linux-gnu}
python=${PYTHON:-python3}
cd "$root"

if [ "$target" = art ]; then
  rm -rf "$out"
  "$python" scripts/assets.py "$out"
  "$python" scripts/pack.py "$out" art
  exit 0
fi

version=$("$python" -c 'import tomllib; print(tomllib.load(open("gizlet.toml", "rb"))["version"])')
export GIZLET_APP_VERSION="$version"

if [ "$target" = wasm32-unknown-emscripten ]; then
  bash scripts/web.sh
  rm -rf "$out"
  mkdir -p "$out"
  cp -R dist/web/. "$out/"
  "$python" scripts/pack.py "$out" "$target"
  exit 0
fi

if [ "$target" = aarch64-unknown-linux-gnu ]; then
  : "${GIZLET_RAYLIB_LIB:?set GIZLET_RAYLIB_LIB to the folder holding runtime 1 libraylib.so}"
  [ -f "$GIZLET_RAYLIB_LIB/libraylib.so" ] || { echo "no libraylib.so in $GIZLET_RAYLIB_LIB" >&2; exit 1; }
  zig_lib=$(zig env | sed -n -e 's/.*\.lib_dir = "\(.*\)".*/\1/p' -e 's/.*"lib_dir": *"\([^"]*\)".*/\1/p')
  inc=$zig_lib/libc/include
  [ -d "$inc/generic-glibc" ] || { echo "zig's glibc headers are missing under $inc" >&2; exit 1; }
  export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER="$root/scripts/zig-cc"
  export CC_aarch64_unknown_linux_gnu="$root/scripts/zig-cc"
  export BINDGEN_EXTRA_CLANG_ARGS_aarch64_unknown_linux_gnu="-isystem $inc/aarch64-linux-gnu -isystem $inc/generic-glibc -isystem $inc/any-linux-any"
  cargo build --release --locked --target "$target" --features gizlet-os --bin element
else
  cargo build --release --locked --target "$target" --bin element
fi

rm -rf "$out"
mkdir -p "$out/bin" "$out/licenses"
binary=element
[ "$target" != x86_64-pc-windows-msvc ] || binary=element.exe
cp "target/$target/release/$binary" "$out/bin/$binary"
cp LICENSE "$out/licenses/element-MIT.txt"
# Compressed on another system the same pictures can give other bytes, and all packages have to name the same pack. So
# CI makes it once, puts it beside them and says so.
[ "${ELEMENT_ART:-}" = packed ] || sh scripts/package.sh "$(dirname "$out")/art" art
"$python" scripts/pack.py "$out" "$target"
