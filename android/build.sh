#!/usr/bin/env bash
# Build APK phát hành. BẮT BUỘC cung cấp keystore ổn định; không tự tạo khóa tạm.
# Biến môi trường: ANDROID_HOME hoặc ANDROID_JAR, KEYSTORE, KEYSTORE_PASS,
# KEY_ALIAS (mặc định robloxhub), KEY_PASS (mặc định bằng KEYSTORE_PASS).
set -euo pipefail
cd "$(dirname "$0")"

: "${KEYSTORE:?Thiếu KEYSTORE: phải trỏ tới keystore phát hành đã sao lưu}"
: "${KEYSTORE_PASS:?Thiếu KEYSTORE_PASS}"
: "${KEY_ALIAS:=robloxhub}"
: "${KEY_PASS:=$KEYSTORE_PASS}"
export KEY_PASS
[ -f "$KEYSTORE" ] || { echo "Không tìm thấy keystore: $KEYSTORE" >&2; exit 1; }

if [ -n "${ANDROID_HOME:-}" ]; then
  tools=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -n1)
  export PATH="$tools:$PATH"
  : "${ANDROID_JAR:=$(ls -d "$ANDROID_HOME"/platforms/android-* | sort -V | tail -n1)/android.jar}"
fi
: "${ANDROID_JAR:?Đặt ANDROID_HOME hoặc ANDROID_JAR}"

rm -rf build && mkdir -p build/res build/classes build/gen
cp -r res/. build/res/
# Lịch mùa dùng chung với máy tính.
mkdir -p build/res/raw && cp ../assets/lich.txt build/res/raw/lich.txt
# Hình trang trí dùng chung với máy tính.
for f in ../assets/trang_tri/*.rgba; do cp "$f" "build/res/raw/tt_$(basename "$f")"; done
# Màu các chủ đề mùa và sáng/tối, dùng khi chưa nhận được màu từ máy tính.
for t in noel tet he trungthu halloween light dark; do cp "../theme/$t.theme" "build/res/raw/theme_$t.theme"; done
aapt package -f -M AndroidManifest.xml -S build/res -I "$ANDROID_JAR" -J build/gen -F build/unsigned.apk
javac -encoding utf-8 -source 8 -target 8 -nowarn -classpath "$ANDROID_JAR" -d build/classes \
  $(find src build/gen -name '*.java')
if command -v d8.bat >/dev/null; then
  d8.bat --min-api 23 --lib "$ANDROID_JAR" --output build $(find build/classes -name '*.class')
elif command -v d8 >/dev/null; then
  d8 --min-api 23 --lib "$ANDROID_JAR" --output build $(find build/classes -name '*.class')
else
  dalvik-exchange --dex --min-sdk-version=23 --output=build/classes.dex build/classes
fi
(cd build && aapt add unsigned.apk classes.dex >/dev/null)
zipalign -f 4 build/unsigned.apk build/aligned.apk

APKSIGNER="apksigner"
command -v apksigner.bat >/dev/null && APKSIGNER="apksigner.bat"

"$APKSIGNER" sign --ks "$KEYSTORE" --ks-key-alias "$KEY_ALIAS" \
  --ks-pass "env:KEYSTORE_PASS" --key-pass "env:KEY_PASS" \
  --out build/RobloxHubRemote.apk build/aligned.apk
"$APKSIGNER" verify --verbose --print-certs build/RobloxHubRemote.apk
echo "Xong: android/build/RobloxHubRemote.apk"
