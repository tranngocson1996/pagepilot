# pagepilot

Ứng dụng vận hành Facebook Page tự động bằng Claude. Viết bằng Rust, là 1 file chạy duy nhất (~9 MB, dùng vài MB RAM khi rảnh).

```
Gom tin (RSS · Hacker News · GitHub repo mới)
  → Claude chọn đề + góc khai thác
  → Claude đọc bài gốc (web_fetch)
  → Claude viết nháp  ⇄  Claude chấm /100 (dưới min_score thì viết lại, tối đa max_rounds vòng)
  → Dựng ảnh 1080×1350
  → Telegram: ✅ Đăng / 🔁 Viết lại / ❌ Bỏ  (hoặc reply để yêu cầu sửa)
  → Đăng lên Facebook Page
```

## App desktop (macOS + Windows) — Tauri

Cùng một bộ giao diện cho cả Mac và Windows, nằm trong `desktop/`:
- `desktop/src-tauri`: app Tauri 2, gọi thẳng thư viện lõi `pagepilot` (không chạy chương trình con).
- `desktop/ui`: giao diện HTML/CSS/JS thuần (không cần Node), giữ design system đỏ.
- Đóng cửa sổ thì app vẫn chạy nền (lịch đăng, bot Telegram). Có icon trên thanh menu/khay hệ thống và tuỳ chọn mở khi đăng nhập.
- Dữ liệu dùng chung với bản dòng lệnh: macOS `~/Library/Application Support/PagePilot`, Windows `%APPDATA%\PagePilot`.

Build trên máy:
```
cargo install tauri-cli --version '^2'
cd desktop/src-tauri && cargo tauri build          # macOS → .app + .dmg ; Windows → .msi + .exe
```
Sửa code nhanh trên Mac (không qua GitHub):
- `desktop/dev.sh`: mở app ở chế độ phát triển, sửa HTML/CSS/JS trong `desktop/ui` là app tự tải lại ngay; sửa Rust thì tự build lại phần thay đổi.
- `desktop/install-local.sh`: build và cài thẳng vào /Applications, mất khoảng 35 giây.
- Cấu hình build dùng LTO "thin" + 16 phần biên dịch: sửa 1 file build lại khoảng 13 giây (trước là khoảng 96 giây).

Build tự động: GitHub → Actions → **Build desktop app** → Run workflow (hoặc đẩy tag `v*`), tải file ở mục Artifacts.
App chưa ký chứng chỉ: Windows bấm *More info → Run anyway*, macOS chuột phải → *Open* lần đầu.

## App macOS (SwiftUI, bản cũ)

```
macos/build-app.sh --install     # build lõi Rust + giao diện SwiftUI → /Applications/PagePilot.app
```
- Thanh bên có 4 mục: **Tổng quan** (trạng thái, các bước thiết lập, số liệu, bài gần đây), **Bài thử** (xem trước bài và ảnh mà không đăng), **Nhật ký**, **Cài đặt** (lấy chat_id hoặc Page token bằng một nút).
- Giao diện màu đỏ, hỗ trợ sáng và tối. Design system nằm ở `design-system/pagepilot/MASTER.md`, làm theo skill [ui-ux-pro-max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill).
- Có biểu tượng ✈️ trên thanh menu: đóng cửa sổ thì app vẫn chạy ngầm.
- Cài đặt và dữ liệu nằm ở `~/Library/Application Support/PagePilot/`.
- Cần macOS 14 trở lên và Apple Silicon.

Phần dưới đây dành cho bản dòng lệnh, chạy trên mini PC Linux hoặc khi không dùng app.

## Cài đặt (làm 1 lần, khoảng 20 phút)

### 1. Claude API key
Vào https://console.anthropic.com → API Keys → tạo key → dán vào `anthropic_api_key`.

### 2. Bot Telegram
1. Trên Telegram, nhắn **@BotFather** → `/newbot` → đặt tên → nhận token → dán vào `telegram_bot_token`.
2. Chạy `./pagepilot tg-chat-id`, nhắn `/start` cho bot của bạn → nhận `chat_id` → dán vào `[telegram] chat_id`.

### 3. Facebook Page token (không hết hạn)
1. Vào https://developers.facebook.com → **My Apps → Create App** → loại *Business*.
2. Ghi lại **App ID** và **App Secret** (Settings → Basic).
3. Mở **Graph API Explorer** → chọn app vừa tạo → *User Token* → thêm quyền
   `pages_show_list`, `pages_manage_posts`, `pages_read_engagement` → **Generate Access Token**.
4. Chạy:
   ```
   ./pagepilot fb-token --app-id <APP_ID> --app-secret <APP_SECRET> --user-token <TOKEN_VỪA_TẠO>
   ```
   → in ra `page_id` và `token` của Page → dán vào config.

> Nếu Page nằm trong Business portfolio, thêm quyền `business_management`.
>
> **Bắt buộc chuyển app sang Live** (cần điền Privacy Policy URL trong Settings → Basic). Khi app còn ở chế độ Development,
> bài đăng **chỉ người có vai trò trong app mới thấy**. Bạn chỉ đăng lên Page của chính mình nên thường chỉ cần quyền mức Standard.

### 4. Kiểm tra
```
./pagepilot check            # thử kết nối Claude, Telegram, Facebook, nguồn tin
./pagepilot preview-image    # xem mẫu ảnh tại data/preview.png (miễn phí)
./pagepilot once             # tạo thử 1 bài → gửi Telegram để duyệt
```

### 5. Chạy 24/7
```
./pagepilot run
```
Muốn tự chạy khi bật máy: xem `deploy/com.pagepilot.plist` (macOS) hoặc `deploy/pagepilot.service` (Linux mini PC).

## Tính năng nội dung

- **AI miễn phí trước, Claude sau:** Gemini (Google AI Studio) → Groq → OpenRouter → Ollama trên máy → Claude. Nhà nào hết lượt miễn phí trong ngày thì tự chuyển nhà kế tiếp. Kiểm tra: `./pagepilot llm-test`.
- **Ảnh thật từ nguồn:** lấy ảnh đại diện, ảnh trong bài, ảnh README trên GitHub, tối đa N ảnh mỗi bài, đóng watermark góc trái/phải và chữ mờ phủ khắp ảnh. Không có ảnh thì tự tạo.
- **Nhiều nguồn mỗi bài:** AI gộp các tin cùng chủ đề. Cuối bài có "Source 🔗:" với các link đã ngắt (`www. youtube. com`) để tránh bị giảm tiếp cận. Có chữ ký page chèn giữa bài.
- **Định dạng bài:** `src/prompts/dinh-dang.md`, học từ các page tin IT/AI Việt (tiêu đề hook, liệt kê bằng →, câu hỏi kết, không hashtag).

- **Lịch ngẫu nhiên:** mỗi ngày app tự bốc N giờ đăng mới trong khung giờ bạn chọn, lẻ phút, cách nhau tối thiểu X phút, để tránh lịch máy móc. Xem lịch hôm nay: `./pagepilot plan` hoặc `/status` trong Telegram.
- **Văn phong chống "mùi AI":** `src/prompts/van-phong.md`, tổng hợp từ [blader/humanizer](https://github.com/blader/humanizer) (MIT, dựa trên "Signs of AI writing" của Wikipedia) và các dấu hiệu AI riêng của tiếng Việt. Người viết, biên tập viên và giám khảo đều dùng hướng dẫn này. Giám khảo trừ điểm từng dấu hiệu AI.
- **Bài mẫu:** dán 3–5 bài muốn học giọng. Claude chỉ học văn phong, không chép nội dung.
- **Ảnh:** 3 mẫu (Tối / Sáng / Nổi bật), watermark chữ (4 vị trí, chỉnh độ đậm), logo PNG.
- **Facebook:** app hiện tên, ảnh đại diện, số người theo dõi của page, cho chọn page nếu bạn quản lý nhiều page, và báo rõ token đang thiếu quyền nào.

## Ưu tiên GitHub Trending

- App đọc trang github.com/trending (theo ngày, tuần hoặc tháng; lọc được theo ngôn ngữ), lấy cả số sao tăng hôm nay.
- AI chọn đề trong các repo trending **chưa đăng** trước. Hết repo mới, hoặc không repo nào hợp chủ đề page, mới chuyển sang báo, RSS, Hacker News.
- Bài về repo tự theo kiểu "giới thiệu repo/công cụ", ảnh đầu là README chụp trong khung cửa sổ Mac.
- Xem danh sách tin app đang có: `./pagepilot sources`.

## Viết theo lô và hàng chờ đăng

- Mỗi ngày tới **giờ viết lô** (mặc định 22:00), app viết đủ số bài cho các lượt sắp tới theo "số bài mỗi ngày" (trừ bài còn tồn), rồi gửi cả lô qua Telegram.
- **✅ Duyệt** đưa bài vào hàng chờ và tự đăng ở khung giờ ngẫu nhiên kế tiếp. **🚀 Đăng ngay** đăng luôn. Màn Tổng quan có thẻ "Lịch đăng sắp tới" cho biết giờ nào đăng bài nào.
- Tới giờ đăng mà hàng chờ trống: app nhắc bạn duyệt nếu còn bài chờ duyệt, còn không thì viết 1 bài ngay.
- Lệnh: `./pagepilot batch [--count N]`, Telegram `/batch`, `/queue`.

## Model chạy trên máy (LM Studio)

- Cài LM Studio, tải `google/gemma-4-12b` bản MLX (khoảng 7 GB), bật "LM Studio" trong Cài đặt → AI viết bài.
- App tự bật máy chủ LM Studio, nạp model với ngữ cảnh 16K, **tắt chế độ suy nghĩ ngầm** (nhanh hơn khoảng 5 lần), ép JSON đúng khuôn, và **nhả RAM ngay** khi viết xong lô.
- Đo trên M4 Pro 24 GB: khoảng 3 phút cho 1 bài (2 vòng viết và chấm).

## Lệnh trong Telegram
| Lệnh | Tác dụng |
|---|---|
| `/now` | Tạo bài ngay |
| `/status` | Số bài đã đăng, đang chờ duyệt, lượt tới |
| `/auto_on` | Tự đăng không chờ duyệt (chỉ bài ≥ `min_score`; bài điểm thấp vẫn gửi bạn duyệt) |
| `/auto_off` | Quay lại duyệt tay |
| Reply vào bài | Gõ yêu cầu sửa, ví dụ "ngắn lại, bỏ emoji" → Claude viết lại theo đó |

## Tuỳ chỉnh
Mọi thứ nằm trong `config.toml`: tên page, chủ đề, giọng văn, giờ đăng, nguồn RSS, màu ảnh, model cho từng bước.
Muốn bài viết đúng giọng hơn: dán 2–3 bài mẫu vào `style_examples.md` rồi bật `examples_file`.

## Build lại từ mã nguồn
```
cargo build --release      # ra file target/release/pagepilot
```
Build cho mini PC Linux: cài Rust trên máy đó rồi chạy cùng lệnh.

## Dữ liệu
- `data/pagepilot.db`: lịch sử tin đã xem, bài viết, điểm, trạng thái (SQLite)
- `data/images/`: ảnh đã tạo

## Giấy phép

Copyright © 2026 tranngocson1996. PagePilot phát hành theo **GNU LGPL v3** (giống Odoo Community), xem
[COPYING.LESSER](COPYING.LESSER), [COPYING](COPYING) và [NOTICE](NOTICE). Được dùng, học và chia sẻ; ai phân phối
bản đã sửa phải giữ thông báo bản quyền, ghi rõ thay đổi và công bố mã nguồn phần sửa theo cùng giấy phép. Tên
“PagePilot” và icon không được dùng cho sản phẩm phái sinh. Thư viện bên thứ ba giữ giấy phép riêng (xem Cargo.lock).
