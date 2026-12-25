#!/usr/bin/env bash
set -euo pipefail
: "${EMSDK:?Activate Emscripten 7.0.1 with emsdk_env.sh first}"
command -v cwebp > /dev/null || { echo "cwebp is missing (package webp on Debian and Ubuntu, Homebrew too)" >&2; exit 1; }
target=wasm32-unknown-emscripten
python=${PYTHON:-python3}
sysroot="$EMSDK/upstream/emscripten/cache/sysroot"
export CMAKE_TOOLCHAIN_FILE_wasm32_unknown_emscripten="$PWD/scripts/web-gles3.cmake"
export BINDGEN_EXTRA_CLANG_ARGS_wasm32_unknown_emscripten="--sysroot=$sysroot"
export EMCC_CFLAGS="-sUSE_GLFW=3"
folder() {
  cargo metadata --locked --format-version=1 --filter-platform "$target" | "$python" -c \
    'import json, os, sys; print(next(os.path.dirname(p["manifest_path"]) for p in json.load(sys.stdin)["packages"] if p["name"] == sys.argv[1]))' "$1"
}
device_input=$(folder gizlet-device-input)
cargo rustc --release --locked --target "$target" --bin element -- \
  -C link-arg=--js-library -C "link-arg=$PWD/web/library.js" \
  -C link-arg=--js-library -C "link-arg=$device_input/web/src/emscripten.js" \
  -C link-arg=-sASYNCIFY -C link-arg=-sASYNCIFY_STACK_SIZE=131072 \
  -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=-sSTACK_SIZE=4194304 \
  -C link-arg=-sMIN_WEBGL_VERSION=2 -C link-arg=-sMAX_WEBGL_VERSION=2 \
  -C link-arg=-sGL_ENABLE_GET_PROC_ADDRESS=1 -C link-arg=-sUSE_GLFW=3
rm -rf dist/web
mkdir -p dist/web/licenses
cp "target/$target/release/element.js" "target/$target/release/element.wasm" dist/web/
"$python" scripts/assets.py dist/web --web
cp web/player.js web/handheld.js web/handheld.css dist/web/
downloads=$(cat dist/web/element.wasm dist/web/assets.data | wc -c)
sed -e "s|\"/sdk/input/1.js\"|\"${GIZLET_INPUT_URL:-/sdk/input/1.js}\"|" -e "s|DOWNLOADS|$((downloads))|" web/index.html > dist/web/index.html
cp LICENSE dist/web/licenses/element-MIT.txt
cp "$device_input/LICENSE" dist/web/licenses/gizlet-device-input-MIT.txt
cp "$(folder image-webp)/LICENSE-MIT" dist/web/licenses/image-webp-MIT.txt
