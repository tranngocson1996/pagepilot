// Các màn hình. Bố cục: sidebar (NavigationSplitView) + nội dung.
import AppKit
import Combine
import ServiceManagement
import UniformTypeIdentifiers
import SwiftUI

enum Screen: String, CaseIterable, Identifiable {
    case overview, preview, log, settings
    var id: String { rawValue }

    var title: String {
        switch self {
        case .overview: "Tổng quan"
        case .preview: "Bài thử"
        case .log: "Nhật ký"
        case .settings: "Cài đặt"
        }
    }

    var icon: String {
        switch self {
        case .overview: "square.grid.2x2"
        case .preview: "doc.richtext"
        case .log: "text.alignleft"
        case .settings: "gearshape"
        }
    }
}

struct RootView: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore
    // PAGEPILOT_SCREEN=preview|log|settings: mở thẳng màn hình đó (tiện kiểm thử)
    @State private var screen: Screen? = Screen(rawValue: ProcessInfo.processInfo.environment["PAGEPILOT_SCREEN"] ?? "") ?? .overview
    private let tick = Timer.publish(every: 5, on: .main, in: .common).autoconnect()

    var body: some View {
        NavigationSplitView {
            List(selection: $screen) {
                ForEach(Screen.allCases) { s in
                    Label(s.title, systemImage: s.icon).tag(s)
                }
            }
            .navigationSplitViewColumnWidth(min: 190, ideal: 210)
            .safeAreaInset(edge: .bottom) { SidebarStatus().padding(Theme.Space.md) }
        } detail: {
            Group {
                switch screen ?? .overview {
                case .overview: OverviewView(go: { screen = $0 })
                case .preview: PreviewView()
                case .log: LogPage()
                case .settings: SettingsView()
                }
            }
            .background(Theme.canvas)
        }
        .onReceive(tick) { _ in runner.refresh() }
    }
}

struct SidebarStatus: View {
    @EnvironmentObject var runner: Runner

    var body: some View {
        HStack(spacing: Theme.Space.sm) {
            Image(systemName: runner.running ? "circle.fill" : "circle")
                .font(.system(size: 9))
                .foregroundStyle(runner.running ? Theme.success : Theme.neutral)
                .accessibilityHidden(true)
            Text(runner.running ? "Đang chạy" : "Đã dừng")
                .font(.callout.weight(.medium))
            Spacer()
        }
        .padding(Theme.Space.sm)
        .background(Theme.surface, in: RoundedRectangle(cornerRadius: Theme.radiusSm))
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Tiện ích lịch

func hmNow() -> String {
    let f = DateFormatter()
    f.dateFormat = "HH:mm"
    f.locale = Locale(identifier: "en_US_POSIX")
    return f.string(from: Date())
}

func nextPlanSlot(_ plan: [PlanSlot]) -> String? {
    let now = hmNow()
    return plan.first { !$0.done && $0.time > now }?.time
}

extension AppSettings {
    var scheduleSummary: String {
        scheduleMode == "fixed"
            ? "giờ cố định \(postTimes)"
            : "\(postsPerDay) bài/ngày, giờ ngẫu nhiên trong \(windowStart)–\(windowEnd)"
    }
}

/// Các mốc giờ hôm nay: đã chạy (✓ xanh) / sắp tới (đỏ)
struct PlanChips: View {
    let plan: [PlanSlot]

    var body: some View {
        HStack(spacing: Theme.Space.xs) {
            Text("Hôm nay").font(.caption).foregroundStyle(.secondary)
            ForEach(plan) { s in
                Label(s.time, systemImage: s.done ? "checkmark" : "clock")
                    .font(.caption.weight(.semibold).monospacedDigit())
                    .foregroundStyle(s.done ? Theme.success : Theme.brandText)
                    .padding(.horizontal, Theme.Space.sm)
                    .padding(.vertical, 2)
                    .background((s.done ? Theme.success : Theme.brand).opacity(0.12), in: Capsule())
                    .accessibilityLabel("\(s.time), \(s.done ? "đã chạy" : "sắp tới")")
            }
        }
    }
}

/// Ảnh đại diện + tên + người theo dõi của page đang kết nối
struct PageBadge: View {
    @EnvironmentObject var store: SettingsStore
    var compact = false

    var body: some View {
        if !store.s.fbPageName.isEmpty {
            HStack(spacing: Theme.Space.sm) {
                AsyncImage(url: URL(string: store.s.fbPagePicture)) { img in
                    img.resizable().scaledToFill()
                } placeholder: {
                    Text(String(store.s.fbPageName.prefix(1)).uppercased())
                        .font(.callout.weight(.bold)).foregroundStyle(.white)
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .background(Theme.brandFill)
                }
                .frame(width: 36, height: 36)
                .clipShape(Circle())
                .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 1) {
                    Text(store.s.fbPageName).font(.body.weight(.semibold)).lineLimit(1)
                    Text(store.s.fbPageFollowers.map { "\($0.formatted()) người theo dõi" } ?? "Facebook Page")
                        .font(.caption).foregroundStyle(.secondary)
                }
            }
            .padding(.horizontal, compact ? 0 : Theme.Space.md)
            .padding(.vertical, compact ? 0 : Theme.Space.sm)
            .background(compact ? Color.clear : Theme.surface, in: RoundedRectangle(cornerRadius: Theme.radius))
            .overlay(RoundedRectangle(cornerRadius: Theme.radius).strokeBorder(compact ? Color.clear : Theme.border))
            .accessibilityElement(children: .combine)
        }
    }
}

/// Chọn giờ HH:mm bằng DatePicker
struct TimeField: View {
    let label: String
    @Binding var value: String

    private static let fmt: DateFormatter = {
        let f = DateFormatter()
        f.dateFormat = "HH:mm"
        f.locale = Locale(identifier: "en_US_POSIX")
        return f
    }()

    var body: some View {
        DatePicker(label, selection: Binding(
            get: { Self.fmt.date(from: value) ?? Self.fmt.date(from: "07:00")! },
            set: { value = Self.fmt.string(from: $0) }
        ), displayedComponents: .hourAndMinute)
    }
}

// MARK: - Tổng quan

struct OverviewView: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore
    var go: (Screen) -> Void

    private var setupDone: Bool { store.s.hasClaude && store.s.hasTelegram && store.s.hasFacebook && runner.fbIssue == nil }
    private var canStart: Bool { store.s.hasClaude && store.s.hasTelegram }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.Space.xl) {
                PageHeader(title: "Tổng quan", subtitle: store.s.fbPageName.isEmpty ? store.s.pageName : "Đang vận hành page \(store.s.fbPageName)") {
                    PageBadge()
                }

                hero

                if !setupDone { setupCard }

                HStack(spacing: Theme.Space.lg) {
                    Metric(title: "Đã đăng", value: runner.stats.published, icon: "checkmark.circle", color: Theme.success)
                    Metric(title: "Đăng hôm nay", value: runner.stats.today, icon: "calendar", color: Theme.brandText)
                    Metric(title: "Chờ duyệt", value: runner.stats.pending, icon: "clock", color: Theme.warning)
                }

                actions

                recent
            }
            .padding(Theme.Space.xxl)
            .frame(maxWidth: 980, alignment: .leading)
        }
    }

    // Thẻ trạng thái chính
    private var hero: some View {
        Card(padding: Theme.Space.xl) {
            HStack(alignment: .center, spacing: Theme.Space.lg) {
                ZStack {
                    RoundedRectangle(cornerRadius: Theme.radius).fill(Theme.brandSoft)
                    Image(systemName: runner.running ? "paperplane.fill" : "paperplane")
                        .font(.system(size: Theme.Icon.lg, weight: .semibold))
                        .foregroundStyle(Theme.brand)
                }
                .frame(width: 52, height: 52)
                .accessibilityHidden(true)

                VStack(alignment: .leading, spacing: Theme.Space.xs) {
                    HStack(spacing: Theme.Space.sm) {
                        Text(runner.running ? "Đang chạy" : "Đã dừng").font(.title2.weight(.semibold))
                        if runner.running {
                            StatusLabel(text: "Hoạt động", icon: "bolt.fill", color: Theme.success)
                        }
                    }
                    Text(heroDetail).foregroundStyle(.secondary)
                    if !runner.todayPlan.isEmpty {
                        PlanChips(plan: runner.todayPlan).padding(.top, Theme.Space.xs)
                    }
                }
                Spacer()
                if runner.running {
                    Button("Dừng") { runner.stop() }
                        .controlSize(.large)
                } else {
                    Button("Bắt đầu chạy") { runner.start() }
                        .buttonStyle(.primary)
                        .disabled(!canStart)
                        .help(canStart ? "Tự tạo bài theo lịch và gửi duyệt qua Telegram" : "Cần Claude API key và Telegram trước")
                }
            }
        }
    }

    private var heroDetail: String {
        let mode = store.s.autoPublish ? "tự đăng bài đủ điểm" : "duyệt qua Telegram"
        guard runner.running else {
            return canStart ? "Lịch: \(store.s.scheduleSummary). Bấm Bắt đầu chạy." : "Hoàn tất thiết lập bên dưới để bắt đầu."
        }
        if let next = nextPlanSlot(runner.todayPlan) {
            return "Lượt tới \(next) hôm nay · \(mode)"
        }
        return runner.todayPlan.isEmpty ? "Đang bốc lịch… · \(mode)" : "Hết lượt hôm nay, mai bốc giờ mới · \(mode)"
    }

    // Danh sách thiết lập
    private var setupCard: some View {
        Card {
            Text("Thiết lập").font(.headline)
            Text("Cần 3 kết nối để app tự vận hành page. Bài thử chỉ cần Claude.")
                .foregroundStyle(.secondary)
            SetupRow(done: store.s.hasClaude, title: "Claude API key", detail: "Để chọn đề, viết và chấm bài") { go(.settings) }
            Divider()
            SetupRow(done: store.s.hasTelegram, title: "Bot Telegram", detail: "Để nhận bài và bấm duyệt") { go(.settings) }
            Divider()
            SetupRow(done: store.s.hasFacebook && runner.fbIssue == nil, title: "Facebook Page",
                     detail: runner.fbIssue ?? "Để đăng bài lên page") { go(.settings) }
        }
    }

    private var actions: some View {
        Card {
            HStack {
                Text("Tác vụ nhanh").font(.headline)
                Spacer()
                if let busy = runner.busyTask {
                    ProgressView().controlSize(.small)
                    Text("\(busy)…").foregroundStyle(.secondary)
                    Button("Huỷ") { runner.cancelTask() }
                }
            }
            HStack(alignment: .top, spacing: Theme.Space.md) {
                ActionTile(title: "Tạo bài thử", detail: "Viết 1 bài để xem trước, không đăng", icon: "wand.and.stars") {
                    runner.dryRun()
                    go(.preview)
                }
                .disabled(!store.s.hasClaude)
                ActionTile(title: "Tạo & gửi duyệt", detail: "Viết 1 bài và gửi qua Telegram ngay", icon: "paperplane") {
                    runner.runTask("Tạo & gửi duyệt", ["once"])
                }
                .disabled(!canStart)
                ActionTile(title: "Kiểm tra kết nối", detail: "Thử Claude, Telegram, Facebook, nguồn tin", icon: "checkmark.shield") {
                    runner.runTask("Kiểm tra kết nối", ["check"])
                    go(.log)
                }
            }
            .disabled(runner.busyTask != nil)
        }
    }

    private var recent: some View {
        Card {
            Text("Bài gần đây").font(.headline)
            if runner.posts.isEmpty {
                HStack(spacing: Theme.Space.md) {
                    Image(systemName: "tray").font(.system(size: Theme.Icon.lg)).foregroundStyle(.tertiary)
                        .accessibilityHidden(true)
                    Text("Chưa có bài nào. Bấm \"Tạo bài thử\" để bắt đầu.").foregroundStyle(.secondary)
                }
                .padding(.vertical, Theme.Space.sm)
            } else {
                ForEach(runner.posts) { p in
                    PostRowView(p: p)
                    if p.id != runner.posts.last?.id { Divider() }
                }
            }
        }
    }
}

struct Metric: View {
    let title: String
    let value: Int
    let icon: String
    let color: Color

    var body: some View {
        Card {
            Label(title, systemImage: icon)
                .font(.callout.weight(.medium))
                .foregroundStyle(color)
            Text("\(value)")
                .font(.system(size: 32, weight: .bold, design: .rounded))
                .monospacedDigit()
                .contentTransition(.numericText())
        }
        .accessibilityElement(children: .combine)
    }
}

struct SetupRow: View {
    let done: Bool
    let title: String
    let detail: String
    let action: () -> Void

    var body: some View {
        HStack(spacing: Theme.Space.md) {
            Image(systemName: done ? "checkmark.circle.fill" : "circle")
                .font(.system(size: Theme.Icon.md))
                .foregroundStyle(done ? Theme.success : Theme.neutral)
                .accessibilityHidden(true)
            VStack(alignment: .leading, spacing: 2) {
                Text(title).font(.body.weight(.medium))
                Text(done ? "Đã kết nối" : detail).font(.callout).foregroundStyle(.secondary)
            }
            Spacer()
            if !done { Button("Thiết lập", action: action) }
        }
        .accessibilityElement(children: .combine)
        .accessibilityValue(done ? "Đã xong" : "Chưa xong")
    }
}

struct ActionTile: View {
    let title: String
    let detail: String
    let icon: String
    let action: () -> Void
    @Environment(\.isEnabled) private var isEnabled
    @State private var hover = false

    var body: some View {
        Button(action: action) {
            VStack(alignment: .leading, spacing: Theme.Space.sm) {
                Image(systemName: icon)
                    .font(.system(size: Theme.Icon.md, weight: .semibold))
                    .foregroundStyle(Theme.brand)
                    .accessibilityHidden(true)
                Text(title).font(.body.weight(.semibold)).foregroundStyle(.primary)
                Text(detail).font(.callout).foregroundStyle(.secondary).multilineTextAlignment(.leading)
                    .fixedSize(horizontal: false, vertical: true)
            }
            .padding(Theme.Space.md)
            .frame(maxWidth: .infinity, minHeight: 104, alignment: .topLeading)
            .background(hover && isEnabled ? Theme.brandSoft : Color.clear, in: RoundedRectangle(cornerRadius: Theme.radiusSm))
            .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm)
                .strokeBorder(hover && isEnabled ? Theme.brand.opacity(0.6) : Theme.border, lineWidth: 1))
            .contentShape(Rectangle())
            .opacity(isEnabled ? 1 : 0.45)
        }
        .buttonStyle(.plain)
        .onHover { h in withAnimation(.easeOut(duration: 0.15)) { hover = h } }
    }
}

struct PostRowView: View {
    let p: PostRow

    var body: some View {
        let (label, icon, color) = postStatus(p.status)
        HStack(spacing: Theme.Space.md) {
            Text("\(p.score)")
                .font(.callout.weight(.bold)).monospacedDigit()
                .foregroundStyle(p.score >= 80 ? Theme.success : Theme.warning)
                .frame(width: 36, height: 28)
                .background((p.score >= 80 ? Theme.success : Theme.warning).opacity(0.12), in: RoundedRectangle(cornerRadius: Theme.radiusSm))
                .accessibilityLabel("Điểm \(p.score) trên 100")
            VStack(alignment: .leading, spacing: 2) {
                Text(p.title).lineLimit(1).truncationMode(.tail)
                Text("#\(p.id) · \(p.created)").font(.caption).foregroundStyle(.secondary)
            }
            Spacer()
            StatusLabel(text: label, icon: icon, color: color)
        }
        .accessibilityElement(children: .combine)
    }
}

// MARK: - Bài thử

struct PreviewView: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.Space.xl) {
                PageHeader(title: "Bài thử", subtitle: "Xem trước bài Claude viết. Bài thử không được đăng.") {
                    HStack {
                        Button("Ảnh mẫu") { runner.previewImage() }
                        Button("Tạo bài thử") { runner.dryRun() }
                            .buttonStyle(.primary)
                            .disabled(!store.s.hasClaude)
                    }
                    .disabled(runner.busyTask != nil)
                }

                if !store.s.hasClaude {
                    Card {
                        Label("Cần Claude API key để tạo bài thử. Điền trong Cài đặt.", systemImage: "key")
                            .foregroundStyle(Theme.brandText)
                    }
                }

                if let busy = runner.busyTask {
                    Card {
                        HStack(spacing: Theme.Space.md) {
                            ProgressView().controlSize(.small)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("\(busy)…").font(.body.weight(.medium))
                                Text("Claude đang chọn đề, đọc nguồn, viết và chấm điểm. Thường mất 1–3 phút.")
                                    .font(.callout).foregroundStyle(.secondary)
                            }
                            Spacer()
                            Button("Huỷ") { runner.cancelTask() }
                        }
                    }
                }

                FeedPreview()
            }
            .padding(Theme.Space.xxl)
            .frame(maxWidth: 760, alignment: .leading)
        }
    }
}

/// Mô phỏng bài trên bảng tin (không dùng nhận diện thương hiệu Facebook)
struct FeedPreview: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore

    private var initials: String {
        store.s.pageName.split(separator: " ").prefix(2).compactMap { $0.first.map(String.init) }.joined().uppercased()
    }

    var body: some View {
        Card(padding: 0) {
            HStack(spacing: Theme.Space.md) {
                Text(initials.isEmpty ? "P" : initials)
                    .font(.callout.weight(.bold)).foregroundStyle(.white)
                    .frame(width: 40, height: 40)
                    .background(Theme.brandFill, in: Circle())
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 2) {
                    Text(store.s.pageName).font(.body.weight(.semibold))
                    Text("Bài thử · chưa đăng").font(.caption).foregroundStyle(.secondary)
                }
                Spacer()
                if let score = runner.lastPostScore {
                    StatusLabel(text: "\(score)/100", icon: "star.fill", color: score >= store.s.minScore ? Theme.success : Theme.warning)
                        .accessibilityLabel("Điểm chấm \(score) trên 100")
                }
            }
            .padding([.horizontal, .top], Theme.Space.lg)

            Text(runner.lastPostText.isEmpty ? "Nội dung bài sẽ hiện ở đây sau khi bạn bấm Tạo bài thử." : runner.lastPostText)
                .foregroundStyle(runner.lastPostText.isEmpty ? .secondary : .primary)
                .textSelection(.enabled)
                .lineSpacing(3)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.horizontal, Theme.Space.lg)

            Group {
                if let img = runner.lastPostImage {
                    Image(nsImage: img).resizable().scaledToFit()
                        .accessibilityLabel("Ảnh minh hoạ của bài")
                } else {
                    Rectangle().fill(Theme.brandSoft)
                        .aspectRatio(1080.0 / 1350.0, contentMode: .fit)
                        .overlay(Label("Ảnh 1080×1350", systemImage: "photo").foregroundStyle(Theme.brandText))
                }
            }
            .frame(maxWidth: .infinity)
            .clipShape(UnevenRoundedRectangle(bottomLeadingRadius: Theme.radius, bottomTrailingRadius: Theme.radius))
        }
    }
}

// MARK: - Nhật ký

struct LogPage: View {
    @EnvironmentObject var runner: Runner

    var body: some View {
        VStack(alignment: .leading, spacing: Theme.Space.lg) {
            PageHeader(title: "Nhật ký", subtitle: "Mọi hoạt động của dây chuyền") {
                HStack {
                    Button {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(runner.log, forType: .string)
                    } label: { Label("Sao chép", systemImage: "doc.on.doc") }
                    Button { NSWorkspace.shared.open(supportDir) } label: { Label("Thư mục dữ liệu", systemImage: "folder") }
                    Button(role: .destructive) { runner.log = "" } label: { Label("Xoá", systemImage: "trash") }
                }
            }
            ScrollViewReader { proxy in
                ScrollView {
                    Text(runner.log.isEmpty ? "Chưa có hoạt động." : runner.log)
                        .font(.system(.callout, design: .monospaced))
                        .foregroundStyle(runner.log.isEmpty ? .secondary : .primary)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(Theme.Space.lg)
                    Color.clear.frame(height: 1).id("end")
                }
                .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: Theme.radius))
                .overlay(RoundedRectangle(cornerRadius: Theme.radius).strokeBorder(Theme.border))
                .onChange(of: runner.log) { _, _ in proxy.scrollTo("end", anchor: .bottom) }
                .onAppear { proxy.scrollTo("end", anchor: .bottom) }
            }
        }
        .padding(Theme.Space.xxl)
    }
}

// MARK: - Cài đặt

struct FieldHelp: View {
    let text: String
    var isError = false

    var body: some View {
        Label(text, systemImage: isError ? "exclamationmark.triangle.fill" : "info.circle")
            .font(.caption)
            .foregroundStyle(isError ? Theme.brandText : .secondary)
    }
}

struct SettingsView: View {
    @EnvironmentObject var store: SettingsStore
    @EnvironmentObject var runner: Runner
    @State private var appId = ""
    @State private var appSecret = ""
    @State private var userToken = ""
    @State private var loginItem = SMAppService.mainApp.status == .enabled

    let models = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]

    private var chatIdInvalid: Bool {
        let t = store.s.telegramChatId.trimmingCharacters(in: .whitespaces)
        return !t.isEmpty && Int64(t) == nil
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            PageHeader(title: "Cài đặt", subtitle: "Tự lưu khi bạn thay đổi")
                .padding(.horizontal, Theme.Space.xxl)
                .padding(.top, Theme.Space.xxl)
            form
        }
    }

    private func chooseLogo() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.png, .jpeg]
        panel.allowsMultipleSelection = false
        panel.message = "Chọn logo (PNG nền trong suốt là đẹp nhất)"
        guard panel.runModal() == .OK, let url = panel.url else { return }
        let dest = supportDir.appendingPathComponent("logo." + (url.pathExtension.lowercased() == "png" ? "png" : "jpg"))
        try? FileManager.default.removeItem(at: dest)
        do {
            try FileManager.default.copyItem(at: url, to: dest)
            store.s.logoPath = dest.path
        } catch {
            runner.note("Lỗi: không chép được logo — \(error.localizedDescription)")
        }
    }

    private var form: some View {
        Form {
            if runner.running {
                Label("App đang chạy. Bấm Dừng rồi Bắt đầu chạy lại để áp dụng thay đổi.", systemImage: "exclamationmark.triangle.fill")
                    .foregroundStyle(Theme.warning)
            }

            Section {
                SecureField("API key", text: $store.s.anthropicKey, prompt: Text("sk-ant-…"))
                FieldHelp(text: "Lấy tại console.anthropic.com → API Keys")
                Toggle("Đọc bài gốc trước khi viết", isOn: $store.s.webFetch)
            } header: {
                Label("Claude", systemImage: "sparkles")
            }

            Section {
                SecureField("Bot token", text: $store.s.telegramToken, prompt: Text("123456789:ABC…"))
                FieldHelp(text: "Nhắn @BotFather trên Telegram → /newbot")
                HStack {
                    TextField("Chat ID", text: $store.s.telegramChatId, prompt: Text("Ví dụ 123456789"))
                    Button("Tự lấy") {
                        runner.note("Mở Telegram và nhắn /start cho bot của bạn…")
                        runner.runTask("Lấy chat_id", ["tg-chat-id"]) { out in
                            if let m = out.firstMatch(of: /chat_id = (-?\d+)/) {
                                SettingsStore.shared.s.telegramChatId = String(m.1)
                                SettingsStore.shared.save()
                            }
                        }
                    }
                    .disabled(store.s.telegramToken.isEmpty || runner.busyTask != nil)
                }
                if chatIdInvalid {
                    FieldHelp(text: "Chat ID chỉ gồm số (có thể có dấu - ở đầu)", isError: true)
                } else {
                    FieldHelp(text: "Bấm Tự lấy rồi nhắn /start cho bot")
                }
            } header: {
                Label("Telegram", systemImage: "paperplane")
            }

            Section {
                if !store.s.fbPageName.isEmpty {
                    HStack {
                        PageBadge(compact: true)
                        Spacer()
                        Button("Làm mới") { runner.fetchPageInfo() }
                            .disabled(runner.busyTask != nil)
                    }
                }
                if let issue = runner.fbIssue {
                    FieldHelp(text: issue, isError: true)
                }
                if store.s.fbPages.count > 1 {
                    Picker("Page đang dùng", selection: Binding(
                        get: { store.s.fbPageId },
                        set: { id in if let p = store.s.fbPages.first(where: { $0.id == id }) { runner.selectPage(p) } }
                    )) {
                        ForEach(store.s.fbPages) { Text($0.name).tag($0.id) }
                    }
                    .disabled(runner.busyTask != nil)
                }
                DisclosureGroup(store.s.fbPages.isEmpty ? "Kết nối bằng Meta app (khuyên dùng)" : "Lấy lại danh sách page") {
                    TextField("App ID", text: $appId, prompt: Text("Trong Settings → Basic"))
                    SecureField("App Secret", text: $appSecret, prompt: Text("Trong Settings → Basic"))
                    SecureField("User token", text: $userToken, prompt: Text("Từ Graph API Explorer"))
                    FieldHelp(text: "Cấp quyền pages_show_list, pages_manage_posts, pages_read_engagement (+ business_management nếu Page thuộc Business portfolio). Nhớ chuyển app sang Live.")
                    Button("Lấy danh sách page") {
                        runner.fetchPages(appId: appId, appSecret: appSecret, userToken: userToken)
                    }
                    .buttonStyle(.primary)
                    .disabled(appId.isEmpty || appSecret.isEmpty || userToken.isEmpty || runner.busyTask != nil)
                }
                DisclosureGroup("Nhập tay Page ID và token") {
                    TextField("Page ID", text: $store.s.fbPageId, prompt: Text("Dãy số ID của page"))
                    SecureField("Page token", text: $store.s.fbToken, prompt: Text("EAA…"))
                    Button("Kiểm tra page") { runner.fetchPageInfo() }
                        .disabled(!store.s.hasFacebook || runner.busyTask != nil)
                }
            } header: {
                Label("Facebook Page", systemImage: "rectangle.stack")
            }

            Section {
                TextField("Tên page", text: $store.s.pageName)
                TextField("Chủ đề", text: $store.s.niche, axis: .vertical).lineLimit(2...4)
                TextField("Giọng văn", text: $store.s.voice, axis: .vertical).lineLimit(2...5)
                TextField("Ngôn ngữ", text: $store.s.language)
                TextField("Độ dài bài", text: $store.s.postLength)
            } header: {
                Label("Nội dung page", systemImage: "text.quote")
            }

            Section {
                Toggle("Thêm bước biên tập cho tự nhiên", isOn: $store.s.humanizePass)
                FieldHelp(text: "Claude soát bài theo hướng dẫn chống \"mùi AI\" trước khi chấm. Tốn thêm khoảng 30% chi phí mỗi bài.")
                VStack(alignment: .leading, spacing: Theme.Space.xs) {
                    Text("Bài mẫu của page").font(.callout.weight(.medium))
                    TextEditor(text: $store.s.styleExamples)
                        .font(.callout)
                        .frame(height: 160)
                        .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm).strokeBorder(Theme.border))
                        .accessibilityLabel("Bài mẫu của page")
                }
                FieldHelp(text: "Dán 3–5 bài muốn học giọng (của bạn hoặc page bạn thích), cách nhau bằng dòng ---. Claude chỉ học văn phong, không chép nội dung.")
            } header: {
                Label("Văn phong", systemImage: "text.bubble")
            }

            Section {
                Picker("Mẫu ảnh", selection: $store.s.imgTemplate) {
                    Text("Tối").tag("dark")
                    Text("Sáng").tag("light")
                    Text("Nổi bật").tag("bold")
                }
                .pickerStyle(.segmented)
                TextField("Watermark", text: $store.s.watermarkText, prompt: Text("fb.com/tenpage hoặc @tenpage"))
                Picker("Vị trí watermark", selection: $store.s.watermarkPosition) {
                    Text("Góc phải dưới").tag("bottom-right")
                    Text("Góc trái dưới").tag("bottom-left")
                    Text("Góc phải trên").tag("top-right")
                    Text("Chéo giữa ảnh").tag("diagonal")
                }
                .disabled(store.s.watermarkText.isEmpty)
                LabeledContent("Độ đậm watermark") {
                    Slider(value: $store.s.watermarkOpacity, in: 0.2...1).frame(maxWidth: 220)
                }
                .disabled(store.s.watermarkText.isEmpty)
                LabeledContent("Logo") {
                    HStack {
                        Text(store.s.logoPath.isEmpty ? "Chưa chọn" : URL(fileURLWithPath: store.s.logoPath).lastPathComponent)
                            .foregroundStyle(.secondary)
                        Button("Chọn…") { chooseLogo() }
                        if !store.s.logoPath.isEmpty {
                            Button("Bỏ", role: .destructive) { store.s.logoPath = "" }
                        }
                    }
                }
                DisclosureGroup("Màu") {
                    TextField("Nền 1 (mẫu Tối)", text: $store.s.bgFrom)
                    TextField("Nền 2 (mẫu Tối)", text: $store.s.bgTo)
                    TextField("Màu nhấn / nền mẫu Nổi bật", text: $store.s.accent)
                }
                HStack(alignment: .top) {
                    Button("Xem ảnh mẫu") { runner.previewImage() }
                        .disabled(runner.busyTask != nil)
                    Spacer()
                    if let img = runner.sampleImage {
                        Image(nsImage: img).resizable().scaledToFit().frame(height: 240)
                            .clipShape(RoundedRectangle(cornerRadius: Theme.radiusSm))
                            .accessibilityLabel("Ảnh mẫu")
                    }
                }
            } header: {
                Label("Ảnh bài đăng", systemImage: "photo")
            }

            Section {
                Picker("Kiểu lịch", selection: $store.s.scheduleMode) {
                    Text("Ngẫu nhiên mỗi ngày").tag("random")
                    Text("Giờ cố định").tag("fixed")
                }
                .pickerStyle(.segmented)
                if store.s.scheduleMode == "random" {
                    Stepper("Số bài mỗi ngày: \(store.s.postsPerDay)", value: $store.s.postsPerDay, in: 1...10)
                    TimeField(label: "Đăng sớm nhất", value: $store.s.windowStart)
                    TimeField(label: "Đăng muộn nhất", value: $store.s.windowEnd)
                    Stepper("Cách nhau tối thiểu: \(store.s.minGap) phút", value: $store.s.minGap, in: 30...240, step: 15)
                    if store.s.windowEnd <= store.s.windowStart {
                        FieldHelp(text: "Giờ muộn nhất phải sau giờ sớm nhất", isError: true)
                    } else {
                        FieldHelp(text: "Mỗi ngày app tự bốc giờ mới, lẻ phút, không lặp lại, ví dụ 08:17 · 12:52 · 19:34. Khung quá hẹp thì app tự giảm số bài cho đủ khoảng cách.")
                    }
                } else {
                    TextField("Giờ đăng", text: $store.s.postTimes, prompt: Text("07:30, 12:00, 20:30"))
                    if Schedule.isValid(store.s.postTimes) {
                        FieldHelp(text: "Định dạng HH:MM, cách nhau dấu phẩy")
                    } else {
                        FieldHelp(text: "Giờ không hợp lệ. Dùng HH:MM, cách nhau dấu phẩy", isError: true)
                    }
                }
                Toggle("Tự đăng không chờ duyệt", isOn: $store.s.autoPublish)
                FieldHelp(text: "Chỉ bài đạt điểm tối thiểu mới tự đăng. Bài thấp hơn vẫn gửi bạn duyệt.")
                Stepper("Điểm tối thiểu: \(store.s.minScore)/100", value: $store.s.minScore, in: 50...100, step: 5)
                Stepper("Số vòng viết lại tối đa: \(store.s.maxRounds)", value: $store.s.maxRounds, in: 1...5)
            } header: {
                Label("Lịch và duyệt", systemImage: "calendar")
            }

            Section {
                Toggle("Tự bắt đầu chạy khi mở app", isOn: $store.s.autoStartDaemon)
                Toggle("Mở PagePilot khi đăng nhập máy", isOn: $loginItem)
                    .onChange(of: loginItem) { _, on in
                        do {
                            if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
                        } catch {
                            runner.note("Lỗi: không đặt được mở khi đăng nhập — \(error.localizedDescription)")
                        }
                    }
            } header: {
                Label("Khởi động", systemImage: "power")
            }

            Section {
                DisclosureGroup("Model Claude") {
                    Picker("Chọn đề", selection: $store.s.pickerModel) { ForEach(models, id: \.self) { Text($0) } }
                    Picker("Viết", selection: $store.s.writerModel) { ForEach(models, id: \.self) { Text($0) } }
                    Picker("Chấm điểm", selection: $store.s.judgeModel) { ForEach(models, id: \.self) { Text($0) } }
                    FieldHelp(text: "Đổi bước Viết sang Sonnet để giảm chi phí")
                }
                DisclosureGroup("Nguồn tin") {
                    VStack(alignment: .leading, spacing: Theme.Space.xs) {
                        Text("RSS, mỗi dòng 1 link").font(.callout).foregroundStyle(.secondary)
                        TextEditor(text: $store.s.rss)
                            .font(.system(.callout, design: .monospaced))
                            .frame(height: 90)
                            .overlay(RoundedRectangle(cornerRadius: Theme.radiusSm).strokeBorder(Theme.border))
                    }
                    Stepper("Hacker News: \(store.s.hnTop) tin", value: $store.s.hnTop, in: 0...100, step: 10)
                    Stepper("Repo GitHub mới: \(store.s.ghRepos)", value: $store.s.ghRepos, in: 0...50, step: 5)
                    Stepper("Repo tạo trong \(store.s.ghDays) ngày", value: $store.s.ghDays, in: 1...30)
                    SecureField("GitHub token", text: $store.s.githubToken, prompt: Text("Không bắt buộc"))
                }
            } header: {
                Label("Nâng cao", systemImage: "slider.horizontal.3")
            }
        }
        .formStyle(.grouped)
        .onChange(of: store.s) { _, _ in store.save() }
    }
}
