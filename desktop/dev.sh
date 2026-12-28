#!/bin/bash
# Chế độ phát triển: mở app, sửa file trong desktop/ui (HTML/CSS/JS) là app tự tải lại ngay, không cần build.
# Sửa code Rust thì app tự build lại phần thay đổi (~10–20s) rồi mở lại.
#   desktop/dev.sh
cd "$(dirname "$0")/src-tauri" && CARGO_HTTP_MULTIPLEXING=false cargo tauri dev
