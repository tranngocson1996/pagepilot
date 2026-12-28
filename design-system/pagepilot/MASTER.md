# PagePilot — Design System (MASTER)

Nguồn: skill [ui-ux-pro-max](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill) (MIT).
Hồ sơ sản phẩm **RPA / Automation Dashboard** + phong cách **Minimalism & Swiss**, đổi màu chủ đạo sang **đỏ**.
Token trong code: `macos/Theme.swift`. Màu nhấn hệ thống: `macos/Assets.xcassets/AccentColor`.

## Màu

| Token | Sáng | Tối | Dùng cho | Tương phản |
|---|---|---|---|---|
| `brand` | `#DC2626` | `#EF4444` | icon, viền, điểm nhấn, AccentColor | ≥ 3:1 (non-text) |
| `brandText` | `#B91C1C` | `#F87171` | chữ đỏ, kể cả trên nền `brandSoft` | 6.47:1 / 6.03:1 |
| `brandFill` | `#DC2626` | `#DC2626` | nền nút chính, chữ trắng | 4.83:1 |
| `brandFillPressed` | `#B91C1C` | `#B91C1C` | nút chính khi nhấn | 6.47:1 |
| `brandSoft` | brand 10% | brand 10% | nền icon, hover, placeholder | — |
| `success` | `#15803D` | `#4ADE80` | đang chạy, đã đăng, điểm ≥ ngưỡng | 5.02:1 / 9.57:1 |
| `warning` | `#B45309` | `#FBBF24` | chờ duyệt, đang viết lại, điểm thấp | 5.02:1 / 9.99:1 |
| bề mặt / viền | màu hệ thống (`controlBackgroundColor`, `separatorColor`) | | tự theo sáng/tối | |

Không dùng `#DC2626` làm chữ trên nền `brandSoft` (chỉ 4.13:1). Thay bằng `brandText`.

## Quy tắc

1. **Trạng thái không chỉ bằng màu.** Luôn có icon và chữ (`StatusLabel`). Đỏ là màu thương hiệu, không mang nghĩa "lỗi". Lỗi dùng icon `exclamationmark.triangle.fill` kèm chữ.
2. **Icon:** chỉ dùng SF Symbols, không dùng emoji làm icon giao diện. Kích thước 13/16/22pt (`Theme.Icon`).
3. **Khoảng cách:** thang 4pt (4, 8, 12, 16, 24, 32). Bo góc 10 (thẻ) / 6 (nút, ô).
4. **Phẳng:** thẻ có viền 1pt, không dùng bóng hay gradient trong UI (gradient chỉ dùng cho icon app).
5. **Một nút chính đỏ mỗi vùng.** Các nút còn lại dùng kiểu bordered của hệ thống.
6. **Phản hồi:** nhấn thì đổi màu trong 120ms, hover 150ms, không đổi kích thước. Tác vụ dài phải có ProgressView, ghi rõ thời gian dự kiến và có nút Huỷ.
7. **Form:** nhãn luôn hiện, có chữ gợi ý (prompt), hướng dẫn và lỗi nằm ngay dưới ô (`FieldHelp`). Phần nâng cao gom vào DisclosureGroup.
8. **Điều hướng:** `NavigationSplitView` với 4 mục: Tổng quan, Bài thử, Nhật ký, Cài đặt.
9. **Trợ năng:** icon trang trí đặt `accessibilityHidden`, nút chỉ có icon phải có nhãn, chữ thường ≥ 4.5:1 ở cả hai chế độ.
