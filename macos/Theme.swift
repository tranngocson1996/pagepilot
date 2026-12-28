// Design tokens — xem design-system/pagepilot/MASTER.md.
// Hồ sơ "RPA / Automation Dashboard" + phong cách Minimalism & Swiss (ui-ux-pro-max), màu chủ đạo đỏ.
import AppKit
import SwiftUI

extension NSColor {
    convenience init(hex: UInt32) {
        self.init(srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
                  blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }
}

extension Color {
    /// Màu tự đổi theo giao diện sáng / tối
    init(light: UInt32, dark: UInt32) {
        self.init(nsColor: NSColor(name: nil) { ap in
            ap.bestMatch(from: [.darkAqua, .aqua]) == .darkAqua ? NSColor(hex: dark) : NSColor(hex: light)
        })
    }

    init(hex: UInt32) { self.init(nsColor: NSColor(hex: hex)) }
}

enum Theme {
    // Thương hiệu — đỏ
    static let brand = Color(light: 0xDC2626, dark: 0xEF4444)        // icon, viền, điểm nhấn (≥3:1)
    static let brandText = Color(light: 0xB91C1C, dark: 0xF87171)    // chữ đỏ, kể cả trên nền đỏ nhạt (≥4.5:1)
    static let brandFill = Color(hex: 0xDC2626)                      // nền nút chính, chữ trắng 4.83:1
    static let brandFillPressed = Color(hex: 0xB91C1C)               // nhấn giữ, chữ trắng 6.47:1
    static let brandSoft = Color(light: 0xDC2626, dark: 0xEF4444).opacity(0.10)

    // Trạng thái — luôn đi kèm icon + chữ, không dùng màu đơn thuần
    static let success = Color(light: 0x15803D, dark: 0x4ADE80)
    static let warning = Color(light: 0xB45309, dark: 0xFBBF24)
    static let neutral = Color.secondary

    // Bề mặt
    static let surface = Color(nsColor: .controlBackgroundColor)
    static let canvas = Color(nsColor: .windowBackgroundColor)
    static let border = Color(nsColor: .separatorColor)

    // Khoảng cách 4pt
    enum Space {
        static let xs: CGFloat = 4
        static let sm: CGFloat = 8
        static let md: CGFloat = 12
        static let lg: CGFloat = 16
        static let xl: CGFloat = 24
        static let xxl: CGFloat = 32
    }

    static let radius: CGFloat = 10
    static let radiusSm: CGFloat = 6

    enum Icon {
        static let sm: CGFloat = 13
        static let md: CGFloat = 16
        static let lg: CGFloat = 22
    }
}

// MARK: - Thành phần dùng chung

struct Card<Content: View>: View {
    var padding: CGFloat = Theme.Space.lg
    @ViewBuilder var content: Content

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.Space.md) { content }
            .padding(padding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .background(Theme.surface, in: RoundedRectangle(cornerRadius: Theme.radius))
            .overlay(RoundedRectangle(cornerRadius: Theme.radius).strokeBorder(Theme.border, lineWidth: 1))
    }
}

/// Nút chính màu đỏ — phản hồi nhấn bằng màu, không đổi kích thước
struct PrimaryButtonStyle: ButtonStyle {
    @Environment(\.isEnabled) private var isEnabled

    func makeBody(configuration: Configuration) -> some View {
        configuration.label
            .font(.body.weight(.semibold))
            .foregroundStyle(.white)
            .padding(.horizontal, Theme.Space.lg)
            .frame(minHeight: 32)
            .background(configuration.isPressed ? Theme.brandFillPressed : Theme.brandFill,
                        in: RoundedRectangle(cornerRadius: Theme.radiusSm))
            .opacity(isEnabled ? 1 : 0.4)
            .animation(.easeOut(duration: 0.12), value: configuration.isPressed)
            .contentShape(Rectangle())
    }
}

extension ButtonStyle where Self == PrimaryButtonStyle {
    static var primary: PrimaryButtonStyle { PrimaryButtonStyle() }
}

/// Nhãn trạng thái: icon + chữ + màu
struct StatusLabel: View {
    let text: String
    let icon: String
    let color: Color

    var body: some View {
        Label(text, systemImage: icon)
            .font(.caption.weight(.semibold))
            .foregroundStyle(color)
            .padding(.horizontal, Theme.Space.sm)
            .padding(.vertical, 3)
            .background(color.opacity(0.12), in: Capsule())
            .fixedSize()
    }
}

struct PageHeader<Trailing: View>: View {
    let title: String
    let subtitle: String
    @ViewBuilder var trailing: Trailing

    var body: some View {
        HStack(alignment: .firstTextBaseline) {
            VStack(alignment: .leading, spacing: Theme.Space.xs) {
                Text(title).font(.largeTitle.weight(.bold))
                Text(subtitle).foregroundStyle(.secondary)
            }
            Spacer()
            trailing
        }
    }
}

extension PageHeader where Trailing == EmptyView {
    init(title: String, subtitle: String) {
        self.init(title: title, subtitle: subtitle) { EmptyView() }
    }
}

/// Trạng thái bài viết trong DB → nhãn hiển thị
func postStatus(_ s: String) -> (String, String, Color) {
    switch s {
    case "published": return ("Đã đăng", "checkmark.circle.fill", Theme.success)
    case "pending": return ("Chờ duyệt", "clock", Theme.warning)
    case "approved": return ("Chờ đăng", "calendar.badge.clock", Theme.success)
    case "rewriting": return ("Đang viết lại", "pencil", Theme.warning)
    case "publishing": return ("Đang đăng", "arrow.up.circle", Theme.brandText)
    case "rejected": return ("Đã bỏ", "xmark.circle", Theme.neutral)
    default: return ("Nháp", "doc", Theme.neutral)
    }
}
