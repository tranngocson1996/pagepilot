#!/bin/bash
# Build PagePilot.app (lõi Rust + giao diện SwiftUI).  Dùng: macos/build-app.sh [--install]
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$ROOT/dist/PagePilot.app"
cd "$ROOT"

echo "▸ Build lõi Rust"
CARGO_HTTP_MULTIPLEXING=false cargo build --release

echo "▸ Build giao diện SwiftUI"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
swiftc -O -swift-version 5 -enable-bare-slash-regex -parse-as-library -target arm64-apple-macos14.0 \
  macos/PagePilotApp.swift macos/Model.swift macos/Theme.swift macos/Views.swift macos/SamplePosts.swift \
  -o "$APP/Contents/MacOS/PagePilot"
cp target/release/pagepilot "$APP/Contents/Resources/pagepilot"
cp macos/Info.plist "$APP/Contents/Info.plist"
xcrun actool macos/Assets.xcassets --compile "$APP/Contents/Resources" --platform macosx \
  --minimum-deployment-target 14.0 --accent-color AccentColor \
  --output-partial-info-plist "$(mktemp -d)/partial.plist" >/dev/null

echo "▸ Icon"
TMP="$(mktemp -d)"
swiftc -O macos/make-icon.swift -o "$TMP/mkicon"
"$TMP/mkicon" "$TMP/icon.png"
mkdir -p "$TMP/AppIcon.iconset"
for s in 16 32 128 256 512; do
  sips -z $s $s "$TMP/icon.png" --out "$TMP/AppIcon.iconset/icon_${s}x${s}.png" >/dev/null
  sips -z $((s*2)) $((s*2)) "$TMP/icon.png" --out "$TMP/AppIcon.iconset/icon_${s}x${s}@2x.png" >/dev/null
done
iconutil -c icns "$TMP/AppIcon.iconset" -o "$APP/Contents/Resources/AppIcon.icns"
rm -rf "$TMP"

echo "▸ Ký (ad-hoc)"
codesign --force --sign - "$APP/Contents/Resources/pagepilot"
codesign --force --sign - "$APP"

if [[ "${1:-}" == "--install" ]]; then
  rm -rf /Applications/PagePilot.app
  cp -R "$APP" /Applications/
  echo "✅ Đã cài vào /Applications/PagePilot.app"
else
  echo "✅ $APP"
fi
