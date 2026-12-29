#!/usr/bin/env bash
# Membangun kode Rust untuk Android ke android/app/src/main/jniLibs/.
# Tanpa pilihan: HP asli dan emulator. `--phones`: hanya HP asli.
set -euo pipefail
cd "$(dirname "$0")/../android"
sdk="${ANDROID_HOME:-$HOME/Android/Sdk}"
ndk="${ANDROID_NDK_HOME:-$sdk/ndk/28.2.13676358}"
bin="$ndk/toolchains/llvm/prebuilt/linux-x86_64/bin"
[ -d "$bin" ] || { echo "NDK tidak ada: $ndk" >&2; exit 1; }
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/native/target}"
# Ukuran halaman 16 KB: syarat HP Android baru.
export RUSTFLAGS="-Clink-arg=-Wl,-z,max-page-size=16384"

build() { # target rust, awalan clang, nama folder Android
  local name="${1//-/_}"
  env "CARGO_TARGET_${name^^}_LINKER=$bin/$2-clang" "CC_$name=$bin/$2-clang" "AR_$name=$bin/llvm-ar" \
    cargo build --release --locked --lib --manifest-path native/Cargo.toml --target "$1"
  mkdir -p "app/src/main/jniLibs/$3"
  cp "$CARGO_TARGET_DIR/$1/release/libmuseaio.so" "app/src/main/jniLibs/$3/"
}

build aarch64-linux-android aarch64-linux-android29 arm64-v8a
build armv7-linux-androideabi armv7a-linux-androideabi29 armeabi-v7a
[ "${1:-}" = --phones ] || build x86_64-linux-android x86_64-linux-android29 x86_64
ls -l app/src/main/jniLibs/*/*.so
