// Các màn hình. Bố cục: sidebar (NavigationSplitView) + nội dung.
import AppKit
import Combine
import ServiceManagement
import UniformTypeIdentifiers
import SwiftUI

enum Screen: String, CaseIterable, Identifiable {
    case overview, posts, preview, log, settings
    var id: String { rawValue }

    var title: String {
        switch self {
        case .overview: "Tổng quan"
        case .posts: "Bài viết"
        case .preview: "Bài thử"
        case .log: "Nhật ký"
        case .settings: "Cài đặt"
        }
    }

    var icon: String {
        switch self {
        case .overview: "square.grid.2x2"
        case .posts: "tray.full"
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
                case .posts: PostsView()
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

    private var setupDone: Bool { store.s.hasAI && store.s.hasTelegram && store.s.hasFacebook && runner.fbIssue == nil }
    private var canStart: Bool { store.s.hasAI && store.s.hasTelegram }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.Space.xl) {
                PageHeader(title: "Tổng quan", subtitle: store.s.fbPageName.isEmpty ? store.s.pageName : "Đang vận hành page \(store.s.fbPageName)") {
                    PageBadge()
                }

                hero

                if !setupDone { setupCard }

                if store.s.batchMode { queueCard }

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

    // Lịch đăng sắp tới: khung giờ → bài trong hàng chờ
    private var queueCard: some View {
        Card {
            HStack {
                Text("Lịch đăng sắp tới").font(.headline)
                Spacer()
                Text("Viết lô lúc \(store.s.batchTime)").font(.callout).foregroundStyle(.secondary)
                Button("Viết lô ngay") { runner.runBatch() }
                    .disabled(!store.s.hasAI || runner.busyTask != nil)
                    .help("Viết đủ bài cho các khung giờ sắp tới rồi gửi duyệt")
            }
            if runner.upcoming.isEmpty {
                Text("Chưa có lịch. Bấm Bắt đầu chạy hoặc Viết lô ngay để app bốc giờ đăng.").foregroundStyle(.secondary)
            } else {
                ForEach(runner.upcoming.prefix(6)) { slot in
                    HStack(spacing: Theme.Space.md) {
                        VStack(alignment: .leading, spacing: 0) {
                            Text(slot.time).font(.body.weight(.semibold).monospacedDigit())
                            Text(slot.day).font(.caption).foregroundStyle(.secondary)
                        }
                        .frame(width: 70, alignment: .leading)
                        if let id = slot.postId, let title = slot.title {
                            Button {
                                runner.selectedPost = id
                                go(.posts)
                            } label: {
                                HStack {
                                    StatusLabel(text: "#\(id)", icon: "calendar.badge.clock", color: Theme.success)
                                    Text(title).lineLimit(1)
                                    Spacer()
                                    Image(systemName: "chevron.right").foregroundStyle(.tertiary)
                                }
                                .contentShape(Rectangle())
                            }
                            .buttonStyle(.plain)
                        } else {
                            Text(runner.stats.pending > 0 ? "Trống — còn \(runner.stats.pending) bài chờ bạn duyệt" : "Trống — app sẽ viết bài lúc đến giờ")
                                .foregroundStyle(.secondary)
                            Spacer()
                        }
                    }
                    if slot.id != runner.upcoming.prefix(6).last?.id { Divider() }
                }
            }
        }
    }

    // Danh sách thiết lập
    private var setupCard: some View {
        Card {
            Text("Thiết lập").font(.headline)
            Text("Cần 3 kết nối để app tự vận hành page. Bài thử chỉ cần AI.")
                .foregroundStyle(.secondary)
            SetupRow(done: store.s.hasAI, title: "AI viết bài", detail: "Key Gemini/Groq miễn phí hoặc Claude") { go(.settings) }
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
                .disabled(!store.s.hasAI)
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
            HStack {
                Text("Bài gần đây").font(.headline)
                Spacer()
                if !runner.posts.isEmpty {
                    Button("Xem tất cả") { go(.posts) }.buttonStyle(.link)
                }
            }
            if runner.posts.isEmpty {
                HStack(spacing: Theme.Space.md) {
                    Image(systemName: "tray").font(.system(size: Theme.Icon.lg)).foregroundStyle(.tertiary)
                        .accessibilityHidden(true)
                    Text("Chưa có bài nào. Bấm \"Tạo bài thử\" để bắt đầu.").foregroundStyle(.secondary)
                }
                .padding(.vertical, Theme.Space.sm)
            } else {
                ForEach(runner.posts) { p in
                    Button {
                        runner.selectedPost = p.id
                        go(.posts)
                    } label: {
                        HStack {
                            PostRowView(p: p)
                            Image(systemName: "chevron.right").foregroundStyle(.tertiary).accessibilityHidden(true)
                        }
                        .contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .help("Mở bài #\(p.id)")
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

// MARK: - Bài viết

struct PostsView: View {
    @EnvironmentObject var runner: Runner
    @State private var filter = "all"

    private var filtered: [PostRow] {
        switch filter {
        case "pending": runner.allPosts.filter { ["pending", "draft", "approved"].contains($0.status) }
        case "published": runner.allPosts.filter { $0.status == "published" }
        default: runner.allPosts
        }
    }

    var body: some View {
        HStack(spacing: 0) {
            VStack(alignment: .leading, spacing: Theme.Space.md) {
                Text("Bài viết").font(.largeTitle.weight(.bold))
                Picker("Lọc", selection: $filter) {
                    Text("Tất cả").tag("all")
                    Text("Chưa đăng").tag("pending")
                    Text("Đã đăng").tag("published")
                }
                .pickerStyle(.segmented)
                .labelsHidden()
                if filtered.isEmpty {
                    Text("Chưa có bài nào.").foregroundStyle(.secondary).padding(.top, Theme.Space.lg)
                    Spacer()
                } else {
                    List(filtered, selection: $runner.selectedPost) { p in
                        PostListRow(p: p).tag(p.id)
                    }
                    .listStyle(.inset)
                    .clipShape(RoundedRectangle(cornerRadius: Theme.radius))
                }
            }
            .padding(Theme.Space.xl)
            .frame(width: 360)

            Divider()

            Group {
                if let id = runner.selectedPost, let d = DB.detail(id) {
                    PostDetailView(d: d)
                } else {
                    VStack(spacing: Theme.Space.md) {
                        Image(systemName: "hand.point.left").font(.system(size: 34)).foregroundStyle(.tertiary)
                        Text("Chọn một bài bên trái để xem").foregroundStyle(.secondary)
                    }
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
                }
            }
        }
        .onAppear {
            runner.refresh()
            if runner.selectedPost == nil { runner.selectedPost = runner.allPosts.first?.id }
        }
    }
}

struct PostListRow: View {
    let p: PostRow

    var body: some View {
        let (label, icon, color) = postStatus(p.status)
        VStack(alignment: .leading, spacing: Theme.Space.xs) {
            Text(p.title).lineLimit(2).font(.body.weight(.medium))
            HStack(spacing: Theme.Space.sm) {
                StatusLabel(text: label, icon: icon, color: color)
                Text("\(p.score)/100").font(.caption.monospacedDigit()).foregroundStyle(.secondary)
                Spacer()
                Text("#\(p.id)").font(.caption).foregroundStyle(.tertiary)
            }
        }
        .padding(.vertical, Theme.Space.xs)
    }
}

struct PostDetailView: View {
    let d: PostDetail
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore
    @State private var images: [NSImage] = []
    @State private var confirmPublish = false
    @State private var copied = false

    private var editable: Bool { d.status == "draft" || d.status == "pending" }
    private var queued: Bool { d.status == "approved" }
    private var slotText: String? {
        runner.upcoming.first { $0.postId == d.id }.map { "Sẽ đăng lúc \($0.time) \($0.day)" }
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.Space.lg) {
                // Đầu bài
                VStack(alignment: .leading, spacing: Theme.Space.sm) {
                    Text(d.title).font(.title2.weight(.bold)).textSelection(.enabled)
                    HStack(spacing: Theme.Space.sm) {
                        let (label, icon, color) = postStatus(d.status)
                        StatusLabel(text: label, icon: icon, color: color)
                        StatusLabel(text: "\(d.score)/100", icon: "star.fill", color: d.score >= store.s.minScore ? Theme.success : Theme.warning)
                    }
                    Text("#\(d.id) · tạo lúc \(d.created)\(d.llm.isEmpty ? "" : " · viết bởi \(d.llm)")")
                        .font(.caption).foregroundStyle(.secondary)
                }

                // Thao tác chính
                if queued {
                    HStack(spacing: Theme.Space.sm) {
                        Label(slotText ?? "Đang trong hàng chờ đăng", systemImage: "calendar.badge.clock")
                            .foregroundStyle(Theme.success).font(.body.weight(.medium))
                        Button("Đăng ngay") { confirmPublish = true }
                            .fixedSize()
                            .disabled(!store.s.hasFacebook || runner.fbIssue != nil || runner.busyTask != nil)
                        Button("Bỏ khỏi hàng chờ", role: .destructive) { runner.postAction(d.id, "reject", label: "Bỏ") }
                            .fixedSize()
                            .disabled(runner.busyTask != nil)
                        Spacer(minLength: 0)
                    }
                }
                if editable {
                    HStack(spacing: Theme.Space.sm) {
                        if store.s.batchMode {
                            Button("Duyệt (đăng theo lịch)") { runner.postAction(d.id, "approve", label: "Duyệt") }
                                .buttonStyle(.primary)
                                .fixedSize()
                                .disabled(runner.busyTask != nil)
                                .help("Vào hàng chờ, tự đăng ở khung giờ kế tiếp")
                        }
                        Button(store.s.batchMode ? "Đăng ngay" : "Đăng lên Facebook") { confirmPublish = true }
                            .buttonStyle(.primary)
                            .fixedSize()
                            .disabled(!store.s.hasFacebook || runner.fbIssue != nil || runner.busyTask != nil)
                            .help(runner.fbIssue ?? (store.s.hasFacebook ? "Đăng ngay bài này" : "Chưa kết nối Facebook Page"))
                        Button("Gửi duyệt Telegram") { runner.postAction(d.id, "send", label: "Gửi duyệt") }
                            .controlSize(.large)
                            .fixedSize()
                            .disabled(!store.s.hasTelegram || runner.busyTask != nil)
                        Spacer(minLength: 0)
                    }
                    if let issue = runner.fbIssue {
                        FieldHelp(text: issue, isError: true)
                    }
                }
                // Thao tác phụ
                HStack(spacing: Theme.Space.sm) {
                    if d.status == "published", !d.fbId.isEmpty, let url = URL(string: "https://www.facebook.com/\(d.fbId)") {
                        Link(destination: url) { Label("Xem trên Facebook", systemImage: "arrow.up.right.square") }
                            .fixedSize()
                    }
                    Button {
                        NSPasteboard.general.clearContents()
                        NSPasteboard.general.setString(d.body, forType: .string)
                        copied = true
                    } label: { Label(copied ? "Đã chép" : "Sao chép", systemImage: copied ? "checkmark" : "doc.on.doc") }
                        .fixedSize()
                    if !d.images.isEmpty {
                        Button {
                            NSWorkspace.shared.activateFileViewerSelecting(d.images.map { URL(fileURLWithPath: $0) })
                        } label: { Label("Mở ảnh (\(d.images.count))", systemImage: "photo.on.rectangle") }
                            .fixedSize()
                    }
                    if editable {
                        Button { runner.postAction(d.id, "reimage", label: "Làm lại ảnh") } label: {
                            Label("Làm lại ảnh", systemImage: "arrow.triangle.2.circlepath")
                        }
                        .fixedSize()
                        .disabled(runner.busyTask != nil)
                        .help("Lấy lại ảnh từ nguồn, bỏ ảnh trùng, đóng watermark theo cài đặt hiện tại")
                    }
                    Spacer(minLength: 0)
                    if editable {
                        Button("Bỏ bài", role: .destructive) { runner.postAction(d.id, "reject", label: "Bỏ") }
                            .fixedSize()
                            .disabled(runner.busyTask != nil)
                    }
                }

                if let busy = runner.busyTask {
                    HStack(spacing: Theme.Space.sm) {
                        ProgressView().controlSize(.small)
                        Text("\(busy)…").foregroundStyle(.secondary)
                    }
                }

                // Xem trước như trên bảng tin
                Card(padding: 0) {
                    HStack(spacing: Theme.Space.md) {
                        Text(String((store.s.fbPageName.isEmpty ? store.s.pageName : store.s.fbPageName).prefix(1)).uppercased())
                            .font(.callout.weight(.bold)).foregroundStyle(.white)
                            .frame(width: 40, height: 40)
                            .background(Theme.brandFill, in: Circle())
                            .accessibilityHidden(true)
                        VStack(alignment: .leading, spacing: 2) {
                            Text(store.s.fbPageName.isEmpty ? store.s.pageName : store.s.fbPageName).font(.body.weight(.semibold))
                            Text(d.publishedAt.isEmpty ? "Chưa đăng" : "Đăng lúc \(d.publishedAt)").font(.caption).foregroundStyle(.secondary)
                        }
                    }
                    .padding([.horizontal, .top], Theme.Space.lg)

                    Text(d.body)
                        .textSelection(.enabled)
                        .lineSpacing(3)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, Theme.Space.lg)

                    if images.count > 1 {
                        PhotoGrid(images: images)
                    } else if let img = images.first {
                        Image(nsImage: img).resizable().scaledToFit()
                    }
                }
                .frame(maxWidth: 620)

                if !d.sources.isEmpty {
                    VStack(alignment: .leading, spacing: Theme.Space.xs) {
                        Text("Nguồn").font(.headline)
                        ForEach(d.sources, id: \.self) { src in
                            if let u = URL(string: src) {
                                Link(src, destination: u).lineLimit(1).truncationMode(.middle)
                            }
                        }
                    }
                }
            }
            .padding(Theme.Space.xxl)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .task(id: d.images) {
            copied = false
            images = d.images.compactMap { NSImage(contentsOfFile: $0) }
        }
        .confirmationDialog("Đăng bài #\(d.id) lên \(store.s.fbPageName.isEmpty ? "Facebook Page" : store.s.fbPageName)?", isPresented: $confirmPublish) {
            Button("Đăng ngay") { runner.postAction(d.id, "publish", label: "Đăng") }
            Button("Huỷ", role: .cancel) {}
        } message: {
            Text("Bài sẽ hiện công khai trên page.")
        }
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
                            .disabled(!store.s.hasAI)
                    }
                    .disabled(runner.busyTask != nil)
                }

                if !store.s.hasAI {
                    Card {
                        Label("Cần key AI (Gemini/Groq miễn phí hoặc Claude) để tạo bài thử. Điền trong Cài đặt.", systemImage: "key")
                            .foregroundStyle(Theme.brandText)
                    }
                }

                if let busy = runner.busyTask {
                    Card {
                        HStack(spacing: Theme.Space.md) {
                            ProgressView().controlSize(.small)
                            VStack(alignment: .leading, spacing: 2) {
                                Text("\(busy)…").font(.body.weight(.medium))
                                Text("AI đang chọn đề, đọc nguồn, lấy ảnh, viết và chấm điểm. Thường mất 1–3 phút.")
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
                if runner.lastPostImages.count > 1 {
                    PhotoGrid(images: runner.lastPostImages)
                } else if let img = runner.lastPostImage {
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

/// Bố cục nhiều ảnh giống bảng tin: ảnh đầu lớn, các ảnh sau xếp hàng dưới
struct PhotoGrid: View {
    let images: [NSImage]

    var body: some View {
        VStack(spacing: 2) {
            Image(nsImage: images[0]).resizable().scaledToFit()
            HStack(spacing: 2) {
                ForEach(Array(images.dropFirst().prefix(3).enumerated()), id: \.offset) { i, img in
                    Image(nsImage: img).resizable().scaledToFill()
                        .frame(maxWidth: .infinity, minHeight: 140, maxHeight: 140)
                        .clipped()
                        .overlay {
                            if i == 2 && images.count > 4 {
                                Text("+\(images.count - 4)").font(.title.bold()).foregroundStyle(.white)
                                    .frame(maxWidth: .infinity, maxHeight: .infinity).background(.black.opacity(0.45))
                            }
                        }
                }
            }
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("\(images.count) ảnh minh hoạ")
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

    private func appendSample(_ text: String) {
        let cur = store.s.styleExamples.trimmingCharacters(in: .whitespacesAndNewlines)
        store.s.styleExamples = cur.isEmpty ? text : cur + "\n\n---\n\n" + text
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
                FieldHelp(text: "App thử lần lượt từ trên xuống. Nhà nào hết lượt miễn phí trong ngày thì tự chuyển nhà kế tiếp, cuối cùng mới dùng Claude (trả phí).")
                SecureField("Gemini (Google AI Studio)", text: $store.s.geminiKey, prompt: Text("Miễn phí: aistudio.google.com → Get API key"))
                SecureField("Groq", text: $store.s.groqKey, prompt: Text("Miễn phí: console.groq.com → API Keys"))
                SecureField("OpenRouter", text: $store.s.openrouterKey, prompt: Text("Miễn phí (model :free): openrouter.ai/keys"))
                HStack {
                    Toggle("LM Studio trên máy này (offline, không giới hạn)", isOn: $store.s.lmstudioOn)
                    Spacer()
                    Button("Mở LM Studio") { NSWorkspace.shared.open(URL(fileURLWithPath: "/Applications/LM Studio.app")) }
                        .controlSize(.small)
                }
                if store.s.lmstudioOn {
                    FieldHelp(text: "App tự nạp model với ngữ cảnh 16K trước khi viết và nhả RAM ngay khi viết xong lô. LM Studio cần đang mở (hoặc bật Start at login).")
                }
                Toggle("Ollama trên máy này", isOn: $store.s.ollamaOn)
                if store.s.ollamaOn {
                    TextField("Địa chỉ Ollama", text: $store.s.ollamaUrl)
                }
                DisclosureGroup("Chọn model cụ thể (mặc định: tự chọn)") {
                    TextField("Model Gemini", text: $store.s.geminiModel, prompt: Text("auto"))
                    TextField("Model Groq", text: $store.s.groqModel, prompt: Text("auto"))
                    TextField("Model OpenRouter", text: $store.s.openrouterModel, prompt: Text("auto"))
                    TextField("Model LM Studio", text: $store.s.lmstudioModel, prompt: Text("auto"))
                    TextField("Địa chỉ LM Studio", text: $store.s.lmstudioUrl)
                    TextField("Model Ollama", text: $store.s.ollamaModel, prompt: Text("auto"))
                }
                SecureField("Claude API key", text: $store.s.anthropicKey, prompt: Text("sk-ant-… (tuỳ chọn, trả phí)"))
                Toggle("Dùng Claude khi các nhà miễn phí lỗi hoặc hết lượt", isOn: $store.s.useClaude)
                    .disabled(!store.s.hasAI)
                HStack {
                    Button("Kiểm tra AI") { runner.runTask("Kiểm tra AI", ["llm-test"]) }
                        .disabled(!store.s.hasAI || runner.busyTask != nil)
                    Spacer()
                    if !store.s.hasAI {
                        FieldHelp(text: "Cần ít nhất 1 key để viết bài", isError: true)
                    }
                }
            } header: {
                Label("AI viết bài", systemImage: "sparkles")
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
                HStack {
                    TextField("Chữ ký giữa bài", text: $store.s.signature, prompt: Text("Fb Tên Page."))
                    if !store.s.fbPageName.isEmpty && store.s.signature.isEmpty {
                        Button("Dùng tên page") { store.s.signature = "Fb \(store.s.fbPageName)." }
                    }
                }
                FieldHelp(text: "Chèn giữa bài để người khác khó copy mà không ghi nguồn. Để trống nếu không cần.")
                Toggle("Ngắt link nguồn (www. youtube. com)", isOn: $store.s.breakLinks)
                FieldHelp(text: "Facebook giảm tiếp cận bài có link ngoài. Ngắt link để không bị nhận là link mà người đọc vẫn biết nguồn.")
                Toggle("Thêm hashtag", isOn: $store.s.hashtags)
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
                HStack {
                    FieldHelp(text: "Dán 3–5 bài muốn học giọng, cách nhau bằng dòng ---. AI chỉ học văn phong, không chép nội dung.")
                    Spacer()
                    Menu("Chèn bài mẫu") {
                        Button("Tin nóng, chuyện nghề IT") { appendSample(samplePostsIT) }
                        Button("Giới thiệu repo/công cụ AI") { appendSample(samplePostsTool) }
                    }
                    .fixedSize()
                }
            } header: {
                Label("Văn phong", systemImage: "text.bubble")
            }

            Section {
                Picker("Nguồn ảnh", selection: $store.s.imageMode) {
                    Text("Ảnh thật từ bài nguồn").tag("source")
                    Text("Ảnh tự tạo").tag("card")
                }
                .pickerStyle(.segmented)
                if store.s.imageMode == "source" {
                    Stepper("Tối đa \(store.s.maxImages) ảnh mỗi bài", value: $store.s.maxImages, in: 1...6)
                    FieldHelp(text: "Lấy ảnh trong bài gốc (ảnh đại diện, ảnh minh hoạ, ảnh README trên GitHub). Nguồn không có ảnh thì tự tạo ảnh.")
                }
                HStack {
                    TextField("Watermark trái dưới", text: $store.s.watermarkText, prompt: Text("@tenpage"))
                    TextField("Watermark phải dưới", text: $store.s.watermarkRight, prompt: Text(store.s.fbPageName.isEmpty ? "Fb Tên Page" : "Mặc định: Fb \(store.s.fbPageName)"))
                }

                if store.s.imageMode == "source" {
                    Toggle("Repo GitHub: chụp README trong khung cửa sổ Mac", isOn: $store.s.readmeShot)
                    FieldHelp(text: "Dùng Chrome/Edge có sẵn trên máy, chạy ngầm với hồ sơ riêng, không đụng trình duyệt của bạn.")
                }
                Toggle("Phủ chữ mờ khắp ảnh (chống lấy ảnh)", isOn: $store.s.watermarkTile)
                if store.s.watermarkTile {
                    LabeledContent("Độ đậm lớp phủ") {
                        Slider(value: $store.s.watermarkOpacity, in: 0.2...1).frame(maxWidth: 220)
                    }
                }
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
                DisclosureGroup("Ảnh tự tạo (khi nguồn không có ảnh)") {
                    Picker("Mẫu", selection: $store.s.imgTemplate) {
                        Text("Tối").tag("dark")
                        Text("Sáng").tag("light")
                        Text("Nổi bật").tag("bold")
                    }
                    .pickerStyle(.segmented)
                    TextField("Nền 1 (mẫu Tối)", text: $store.s.bgFrom)
                    TextField("Nền 2 (mẫu Tối)", text: $store.s.bgTo)
                    TextField("Màu nhấn / nền mẫu Nổi bật", text: $store.s.accent)
                    Button("Xem ảnh tự tạo mẫu") { runner.previewImage() }
                        .disabled(runner.busyTask != nil)
                }
                HStack(alignment: .top) {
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
                Toggle("Viết theo lô cho ngày hôm sau", isOn: $store.s.batchMode)
                if store.s.batchMode {
                    TimeField(label: "Giờ viết lô", value: $store.s.batchTime)
                    FieldHelp(text: "Mỗi ngày tới giờ này app viết \(store.s.perDay) bài (theo số bài mỗi ngày ở trên, trừ bài còn tồn) rồi gửi cả lô qua Telegram. Bài bạn duyệt vào hàng chờ và tự đăng ở khung giờ kế tiếp. Viết xong là nhả RAM model local.")
                }
                Toggle(store.s.batchMode ? "Tự duyệt bài đủ điểm (không chờ bạn)" : "Tự đăng không chờ duyệt", isOn: $store.s.autoPublish)
                FieldHelp(text: "Chỉ bài đạt điểm tối thiểu mới tự đăng. Bài thấp hơn vẫn gửi bạn duyệt.")
                Stepper("Điểm tối thiểu: \(store.s.minScore)/100", value: $store.s.minScore, in: 50...100, step: 5)
                Stepper("Số vòng viết lại tối đa: \(store.s.maxRounds)", value: $store.s.maxRounds, in: 1...5)
            } header: {
                Label("Lịch và duyệt", systemImage: "calendar")
            }

            Section {
                Toggle("Lấy repo từ GitHub Trending", isOn: $store.s.trendingOn)
                if store.s.trendingOn {
                    Toggle("Ưu tiên repo trending trước các nguồn khác", isOn: $store.s.trendingPriority)
                    Picker("Trending theo", selection: $store.s.trendingSince) {
                        Text("Hôm nay").tag("daily")
                        Text("Tuần này").tag("weekly")
                        Text("Tháng này").tag("monthly")
                    }
                    .pickerStyle(.segmented)
                    TextField("Chỉ lấy ngôn ngữ", text: $store.s.trendingLangs, prompt: Text("Trống = mọi ngôn ngữ. Ví dụ: python, typescript"))
                    FieldHelp(text: store.s.trendingPriority
                        ? "AI chọn đề trong repo trending chưa đăng trước. Hết repo mới hoặc không repo nào hợp chủ đề page thì mới lấy báo, RSS, Hacker News."
                        : "Repo trending được trộn chung với các nguồn khác.")
                }
            } header: {
                Label("Nguồn tin", systemImage: "chart.line.uptrend.xyaxis")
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
