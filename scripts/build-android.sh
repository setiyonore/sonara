#!/usr/bin/env bash
# Membangun APK Sonara di dalam kontainer.
#
#   scripts/build-android.sh              APK arm64 (hampir semua ponsel sekarang)
#   TARGETS="aarch64 armv7" scripts/build-android.sh
#   ANDROID_IMAGE=nama-image scripts/build-android.sh
#   scripts/build-android.sh init         membuat ulang src-tauri/gen/android
#
# Tanpa src-tauri/gen/android/keystore.properties, APK ditandatangani kunci debug:
# bisa dipasang untuk uji coba, tidak untuk dibagikan.
set -euo pipefail
cd "$(dirname "$0")/.."

image=${ANDROID_IMAGE:-sonara-android-builder}
read -ra targets <<<"${TARGETS:-aarch64}"
sysroot=$(rustc --print sysroot)
home="$PWD/target/android-home"
mkdir -p "$home"

if ! docker image inspect "$image" >/dev/null 2>&1; then
  echo "Image $image belum ada. Baca docker/android.Dockerfile untuk membuatnya." >&2
  exit 1
fi

declare -A triple=([aarch64]=aarch64-linux-android [armv7]=armv7-linux-androideabi [x86_64]=x86_64-linux-android)
for t in "${targets[@]}"; do
  rustup target add "${triple[$t]}" >/dev/null 2>&1
  cargo fetch --locked --target "${triple[$t]}"
done

run() {
  docker run --rm --user "$(id -u):$(id -g)" \
    -v "$PWD:/work" -v "$sysroot:/rust:ro" -v "${CARGO_HOME:-$HOME/.cargo}/registry:/cargo/registry" -v "$home:/home/build" \
    -e HOME=/home/build -e GRADLE_USER_HOME=/home/build/.gradle -e ANDROID_USER_HOME=/home/build/.android -e CARGO_HOME=/cargo -e CARGO_NET_OFFLINE=true -e CARGO_TARGET_DIR=/work/target/android \
    -e NDK_HOME=/opt/android-sdk/ndk/27.1.12297006 -e CI=true \
    -e PATH=/rust/bin:/opt/android-sdk/platform-tools:/usr/local/bin:/usr/bin:/bin \
    -w /work --entrypoint env "$image" "$@"
}

if [ "${1:-}" = init ]; then
  run npx tauri android init --ci --skip-targets-install
  exit
fi

run npx tauri android build --apk --target "${targets[@]}"

mkdir -p dist-android
find src-tauri/gen/android/app/build/outputs/apk -name '*.apk' -path '*release*' -exec cp {} dist-android/ \;
ls -lh dist-android
