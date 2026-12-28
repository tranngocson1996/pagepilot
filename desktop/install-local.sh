#!/bin/bash
# Build app trên Mac này và cài thẳng vào /Applications (không qua GitHub). Dùng khi sửa code và muốn thử ngay.
#   desktop/install-local.sh
set -euo pipefail
cd "$(dirname "$0")/src-tauri"
# khoá ký bản cập nhật (app bật createUpdaterArtifacts nên Tauri cần khoá khi build)
if [[ -f ~/.tauri/pagepilot-updater.key ]]; then
  export TAURI_SIGNING_PRIVATE_KEY="$(cat ~/.tauri/pagepilot-updater.key)"
  export TAURI_SIGNING_PRIVATE_KEY_PASSWORD="$(cat ~/.tauri/pagepilot-updater.password)"
fi
start=$(date +%s)
CARGO_HTTP_MULTIPLEXING=false cargo tauri build --bundles app 2>&1 | grep -E '^error|warning: unused|Finished 1 bundle' || true
APP="../../target/release/bundle/macos/PagePilot.app"
[[ -d "$APP" ]] || { echo "❌ Build lỗi"; exit 1; }
osascript -e 'quit app "PagePilot"' 2>/dev/null || true
pkill -f 'PagePilot.app/Contents/MacOS/pagepilot-desktop' 2>/dev/null || true
sleep 1
rm -rf /Applications/PagePilot.app
cp -R "$APP" /Applications/
xattr -dr com.apple.quarantine /Applications/PagePilot.app 2>/dev/null || true
open /Applications/PagePilot.app
echo "✅ Đã cài và mở lại PagePilot sau $(( $(date +%s) - start ))s"
