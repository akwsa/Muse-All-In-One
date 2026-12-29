#!/usr/bin/env bash
# Membuat APK rilis yang ditandatangani. Kunci berada di luar repo:
# folder $MUSE_AIO_KEYS (bawaan ~/.config/muse-all-in-one-keys). Kalau kunci
# ini hilang, HP tidak bisa memasang pembaruan di atas aplikasi yang lama.
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
keys="${MUSE_AIO_KEYS:-$HOME/.config/muse-all-in-one-keys}"
if [ ! -f "$keys/android.p12" ]; then
  [ "${1:-}" = --new-key ] || { echo "Kunci tidak ada di $keys. Pulihkan salinannya, atau pakai --new-key untuk kunci pertama." >&2; exit 1; }
  umask 077
  mkdir -p "$keys"
  head -c 32 /dev/urandom | base64 | tr -d '/+=\n' > "$keys/android.password"
  keytool -genkeypair -storetype PKCS12 -keystore "$keys/android.p12" -alias muse-all-in-one \
    -keyalg RSA -keysize 4096 -validity 36500 -dname "CN=Muse-All-In-One" \
    -storepass:file "$keys/android.password"
fi
export MUSE_AIO_KEYSTORE="$keys/android.p12"
MUSE_AIO_KEYSTORE_PASSWORD="$(cat "$keys/android.password")"; export MUSE_AIO_KEYSTORE_PASSWORD
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export MUSE_AIO_ANDROID_BUILD="${MUSE_AIO_ANDROID_BUILD:-$HOME/.cache/muse-aio-android}"
bash "$root/scripts/android-native.sh" --phones
cd "$root/android"
bash gradlew --project-cache-dir "$MUSE_AIO_ANDROID_BUILD/.gradle" lintRelease assembleRelease
apk="$MUSE_AIO_ANDROID_BUILD/app/outputs/apk/release/app-release.apk"
"$ANDROID_HOME/build-tools/35.0.0/apksigner" verify "$apk"
ls -l "$apk"
