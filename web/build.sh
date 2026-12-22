#!/usr/bin/env bash
set -eu
cd "$(dirname "$0")/.."
target=wasm32-unknown-emscripten
cargo rustc --locked --target "$target" --release -- \
    -C link-arg=-sUSE_SDL=2 -C link-arg=-sMIN_WEBGL_VERSION=2 -C link-arg=-sMAX_WEBGL_VERSION=2 \
    -C link-arg=-sALLOW_MEMORY_GROWTH=1 -C link-arg=-sINITIAL_MEMORY=134217728 \
    -C link-arg=-sSTACK_SIZE=4194304 -C link-arg=-sGL_ENABLE_GET_PROC_ADDRESS=1
mkdir -p target/site
cp target/$target/release/driftroads3d.{js,wasm} web/index.html target/site/
