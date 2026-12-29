#!/usr/bin/env bash
# Bangun dan buka tampilan Android dengan data contoh di emulator.
# Memakai nama paket dan folder build sendiri, jadi tidak mengganggu uji inti.
set -euo pipefail
export ANDROID_SERIAL="${ANDROID_SERIAL:-emulator-5554}"
cd "$(dirname "$0")/../android"
export ANDROID_HOME="${ANDROID_HOME:-$HOME/Android/Sdk}"
export MUSE_AIO_ID_SUFFIX=.ui MUSE_AIO_ANDROID_BUILD="$HOME/.cache/muse-aio-android-ui"
bash gradlew --project-cache-dir "$MUSE_AIO_ANDROID_BUILD/.gradle" assembleDebug
adb="$ANDROID_HOME/platform-tools/adb"
"$adb" install -r "$MUSE_AIO_ANDROID_BUILD/app/outputs/apk/debug/app-debug.apk"
"$adb" shell am start -S -n app.museallinone.android.ui/app.museallinone.android.SampleActivity
