#!/usr/bin/env bash
# Membangun Sonara untuk Windows x86_64 dari Linux, di dalam kontainer.
# Hasil: dist-windows/sonara.exe (ditambah WebView2Loader.dll kalau ada).
set -euo pipefail
cd "$(dirname "$0")/.."

target=x86_64-pc-windows-gnu
image=sonara-windows-builder
sysroot=$(rustc --print sysroot)

rustup target add "$target" >/dev/null
docker image inspect "$image" >/dev/null 2>&1 || docker build -t "$image" -f docker/windows.Dockerfile docker
npm run build
cargo fetch --locked --target "$target"

run() {
  docker run --rm --network none --user "$(id -u):$(id -g)" \
    -v "$PWD:/work" -v "$sysroot:/rust:ro" -v "${CARGO_HOME:-$HOME/.cargo}/registry:/cargo/registry" \
    -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/work/target/windows -e HOME=/tmp -e PATH=/rust/bin:/usr/bin:/bin \
    "$image" "$@"
}

run cargo build --release --offline --target "$target" -p sonara --bin sonara --features tauri/custom-protocol

mkdir -p dist-windows
cp "target/windows/$target/release/sonara.exe" dist-windows/
find "target/windows/$target/release" -maxdepth 1 -name 'WebView2Loader.dll' -exec cp {} dist-windows/ \;
cp LICENSE THIRD-PARTY-LICENSES.html dist-windows/
ls -lh dist-windows
