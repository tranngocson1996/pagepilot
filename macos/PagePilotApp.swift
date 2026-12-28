// PagePilot cho macOS — giao diện SwiftUI bọc lõi Rust `pagepilot` (đóng gói trong Resources).
import AppKit
import ServiceManagement
import SwiftUI

// MARK: - Đường dẫn

let supportDir: URL = {
    let u = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        .appendingPathComponent("PagePilot", isDirectory: true)
    try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
    return u
}()
let configURL = supportDir.appendingPathComponent("config.toml")
let settingsURL = supportDir.appendingPathComponent("settings.json")

// MARK: - Cài đặt

struct AppSettings: Codable, Equatable {
    var anthropicKey = ""
    var telegramToken = ""
    var telegramChatId = ""
    var fbPageId = ""
    var fbToken = ""
    var githubToken = ""
    var pageName = "AI Cho Người Đi Làm"
    var niche = "Tin AI, công cụ và repo GitHub mới giúp dân văn phòng Việt Nam làm việc nhanh hơn"
    var language = "Tiếng Việt"
    var voice = "Gần gũi, thẳng vào việc, như đồng nghiệp rành công nghệ chia sẻ mẹo. Không thuật ngữ khó, nếu có thì giải thích."
    var postLength = "150-250 từ"
    var postTimes = "07:30, 12:00, 20:30"
    var autoPublish = false
    var minScore = 80
    var maxRounds = 3
    var pickerModel = "claude-opus-5-5"
    var writerModel = "claude-opus-5-5"
    var judgeModel = "claude-opus-5-5"
    var webFetch = true
    var rss = """
    https://techcrunch.com/category/artificial-intelligence/feed/
    https://www.theverge.com/rss/ai-artificial-intelligence/index.xml
    https://simonwillison.net/atom/everything/
    """
    var hnTop = 30
    var ghRepos = 20
    var ghDays = 7
    var bgFrom = "#0f172a"
    var bgTo = "#1e3a8a"
    var accent = "#facc15"
    var autoStartDaemon = false
}

// Đọc mềm: thiếu trường nào thì dùng mặc định (để nâng cấp app không mất cài đặt)
extension AppSettings {
    init(from decoder: Decoder) throws {
        self.init()
        let c = try decoder.container(keyedBy: CodingKeys.self)
        func v<T: Decodable>(_ k: CodingKeys, _ cur: T) -> T { (try? c.decodeIfPresent(T.self, forKey: k)) ?? cur }
        anthropicKey = v(.anthropicKey, anthropicKey)
        telegramToken = v(.telegramToken, telegramToken)
        telegramChatId = v(.telegramChatId, telegramChatId)
        fbPageId = v(.fbPageId, fbPageId)
        fbToken = v(.fbToken, fbToken)
        githubToken = v(.githubToken, githubToken)
        pageName = v(.pageName, pageName)
        niche = v(.niche, niche)
        language = v(.language, language)
        voice = v(.voice, voice)
        postLength = v(.postLength, postLength)
        postTimes = v(.postTimes, postTimes)
        autoPublish = v(.autoPublish, autoPublish)
        minScore = v(.minScore, minScore)
        maxRounds = v(.maxRounds, maxRounds)
        pickerModel = v(.pickerModel, pickerModel)
        writerModel = v(.writerModel, writerModel)
        judgeModel = v(.judgeModel, judgeModel)
        webFetch = v(.webFetch, webFetch)
        rss = v(.rss, rss)
        hnTop = v(.hnTop, hnTop)
        ghRepos = v(.ghRepos, ghRepos)
        ghDays = v(.ghDays, ghDays)
        bgFrom = v(.bgFrom, bgFrom)
        bgTo = v(.bgTo, bgTo)
        accent = v(.accent, accent)
        autoStartDaemon = v(.autoStartDaemon, autoStartDaemon)
    }
}

private func q(_ s: String) -> String {
    let e = s.replacingOccurrences(of: "\\", with: "\\\\")
        .replacingOccurrences(of: "\"", with: "\\\"")
        .replacingOccurrences(of: "\n", with: "\\n")
        .replacingOccurrences(of: "\r", with: "")
    return "\"\(e)\""
}

private func arr(_ xs: [String]) -> String { "[" + xs.map(q).joined(separator: ", ") + "]" }

extension AppSettings {
    func toml() -> String {
        let times = postTimes.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        let feeds = rss.split(whereSeparator: \.isNewline).map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }
        let chat = Int64(telegramChatId.trimmingCharacters(in: .whitespaces)) ?? 0
        return """
        # Tạo tự động bởi PagePilot.app — sửa trong app, không sửa tay.
        [page]
        name = \(q(pageName))
        niche = \(q(niche))
        language = \(q(language))
        voice = \(q(voice))
        post_length = \(q(postLength))
        post_times = \(arr(times))
        auto_publish = \(autoPublish)
        min_score = \(minScore)
        max_rounds = \(maxRounds)

        [models]
        picker = \(q(pickerModel))
        writer = \(q(writerModel))
        judge = \(q(judgeModel))
        research_with_web_fetch = \(webFetch)

        [sources]
        rss = \(arr(feeds))
        hackernews_top = \(hnTop)
        github_new_repos = \(ghRepos)
        github_days = \(ghDays)

        [image]
        font_family = "Arial, Helvetica, DejaVu Sans, Noto Sans, sans-serif"
        bg_from = \(q(bgFrom))
        bg_to = \(q(bgTo))
        accent = \(q(accent))
        text = "#ffffff"

        [facebook]
        page_id = \(q(fbPageId.trimmingCharacters(in: .whitespaces)))
        graph_version = "v24.0"

        [telegram]
        chat_id = \(chat)

        [secrets]
        anthropic_api_key = \(q(anthropicKey.trimmingCharacters(in: .whitespacesAndNewlines)))
        telegram_bot_token = \(q(telegramToken.trimmingCharacters(in: .whitespacesAndNewlines)))
        facebook_page_token = \(q(fbToken.trimmingCharacters(in: .whitespacesAndNewlines)))
        github_token = \(q(githubToken.trimmingCharacters(in: .whitespacesAndNewlines)))

        """
    }
}

@MainActor
final class SettingsStore: ObservableObject {
    static let shared = SettingsStore()
    @Published var s: AppSettings

    init() {
        if let d = try? Data(contentsOf: settingsURL), let v = try? JSONDecoder().decode(AppSettings.self, from: d) {
            s = v
        } else {
            s = AppSettings()
        }
    }

    func save() {
        let enc = JSONEncoder()
        enc.outputFormatting = [.prettyPrinted, .sortedKeys]
        if let d = try? enc.encode(s) {
            try? d.write(to: settingsURL, options: .atomic)
            try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: settingsURL.path)
        }
        writeConfig()
    }

    func writeConfig() {
        try? s.toml().write(to: configURL, atomically: true, encoding: .utf8)
        try? FileManager.default.setAttributes([.posixPermissions: 0o600], ofItemAtPath: configURL.path)
    }
}

// MARK: - Chạy lõi Rust

final class TextBox: @unchecked Sendable { var text = "" }

@MainActor
final class Runner: ObservableObject {
    static let shared = Runner()
    @Published var log = ""
    @Published var running = false
    @Published var busyTask: String?
    @Published var lastPostText = ""
    @Published var lastPostImage: NSImage?

    private var daemon: Process?
    private var task: Process?

    var binary: URL {
        Bundle.main.url(forResource: "pagepilot", withExtension: nil) ?? URL(fileURLWithPath: "/usr/local/bin/pagepilot")
    }

    func append(_ s: String) {
        log += s
        if log.count > 80_000 { log = String(log.suffix(60_000)) }
    }

    private func makeProcess(_ args: [String]) -> (Process, Pipe) {
        let p = Process()
        p.executableURL = binary
        p.arguments = ["--config", configURL.path] + args
        p.currentDirectoryURL = supportDir
        var env = ProcessInfo.processInfo.environment
        env["NO_COLOR"] = "1"
        p.environment = env
        let pipe = Pipe()
        p.standardOutput = pipe
        p.standardError = pipe
        return (p, pipe)
    }

    private func stream(_ pipe: Pipe, into box: TextBox?) {
        pipe.fileHandleForReading.readabilityHandler = { h in
            let d = h.availableData
            if d.isEmpty { h.readabilityHandler = nil; return }
            let s = String(decoding: d, as: UTF8.self)
            Task { @MainActor in
                box?.text += s
                Runner.shared.append(s)
            }
        }
    }

    // Chạy liên tục (lịch + bot Telegram)
    func start() {
        guard daemon == nil else { return }
        SettingsStore.shared.save()
        let (p, pipe) = makeProcess(["run"])
        stream(pipe, into: nil)
        p.terminationHandler = { proc in
            Task { @MainActor in
                Runner.shared.daemon = nil
                Runner.shared.running = false
                Runner.shared.append("■ Đã dừng (mã \(proc.terminationStatus))\n")
            }
        }
        do {
            try p.run()
            daemon = p
            running = true
            append("▶ Bắt đầu chạy — \(Date().formatted(date: .omitted, time: .shortened))\n")
        } catch {
            append("❌ Không chạy được lõi: \(error.localizedDescription)\n")
        }
    }

    func stop() { daemon?.terminate() }

    func stopAll() {
        daemon?.terminate()
        task?.terminate()
    }

    // Chạy 1 tác vụ ngắn (check, dry-run, …)
    func runTask(_ label: String, _ args: [String], completion: ((String) -> Void)? = nil) {
        guard task == nil else { append("⏳ Đang chạy \"\(busyTask ?? "")\", chờ xong đã.\n"); return }
        SettingsStore.shared.save()
        let (p, pipe) = makeProcess(args)
        let box = TextBox()
        stream(pipe, into: box)
        p.terminationHandler = { _ in
            pipe.fileHandleForReading.readabilityHandler = nil
            let rest = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            Task { @MainActor in
                box.text += rest
                Runner.shared.append(rest + "── xong: \(label) ──\n\n")
                Runner.shared.task = nil
                Runner.shared.busyTask = nil
                completion?(box.text)
            }
        }
        do {
            append("── \(label) ──\n")
            try p.run()
            task = p
            busyTask = label
        } catch {
            append("❌ \(error.localizedDescription)\n")
        }
    }

    func cancelTask() { task?.terminate() }

    func dryRun() {
        runTask("Tạo bài thử", ["dry-run"]) { out in
            guard let r = out.range(of: "===== BÀI") else { return }
            let tail = out[r.lowerBound...]
            let lines = tail.split(separator: "\n", omittingEmptySubsequences: false)
            var body: [Substring] = []
            var img: String?
            for l in lines.dropFirst() {
                if l.hasPrefix("Ảnh: ") { img = String(l.dropFirst(5)); break }
                body.append(l)
            }
            Runner.shared.lastPostText = (lines.first.map(String.init) ?? "") + "\n" + body.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
            if let img { Runner.shared.lastPostImage = NSImage(contentsOfFile: img) }
        }
    }

    func previewImage() {
        runTask("Ảnh mẫu", ["preview-image"]) { _ in
            Runner.shared.lastPostImage = NSImage(contentsOf: supportDir.appendingPathComponent("data/preview.png"))
        }
    }
}

// MARK: - App

@MainActor
final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationDidFinishLaunching(_ notification: Notification) {
        SettingsStore.shared.writeConfig()
        if SettingsStore.shared.s.autoStartDaemon { Runner.shared.start() }
    }

    func applicationWillTerminate(_ notification: Notification) { Runner.shared.stopAll() }

    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

@main
struct PagePilotApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) var delegate
    @StateObject private var runner = Runner.shared
    @StateObject private var store = SettingsStore.shared

    var body: some Scene {
        Window("PagePilot", id: "main") {
            ContentView()
                .environmentObject(runner)
                .environmentObject(store)
                .frame(minWidth: 860, minHeight: 620)
        }
        MenuBarExtra {
            MenuContent().environmentObject(runner)
        } label: {
            Image(systemName: runner.running ? "paperplane.fill" : "paperplane")
        }
    }
}

struct MenuContent: View {
    @EnvironmentObject var runner: Runner
    @Environment(\.openWindow) private var openWindow

    var body: some View {
        Text(runner.running ? "● Đang chạy" : "○ Đã dừng")
        Button(runner.running ? "Dừng" : "Bắt đầu chạy") { runner.running ? runner.stop() : runner.start() }
        Divider()
        Button("Mở PagePilot") {
            openWindow(id: "main")
            NSApp.activate(ignoringOtherApps: true)
        }
        Button("Thoát") { NSApp.terminate(nil) }
    }
}

struct ContentView: View {
    var body: some View {
        TabView {
            DashboardView().tabItem { Label("Bảng điều khiển", systemImage: "gauge") }
            PreviewView().tabItem { Label("Bài thử", systemImage: "doc.richtext") }
            SettingsView().tabItem { Label("Cài đặt", systemImage: "gear") }
        }
        .padding()
    }
}

// MARK: - Bảng điều khiển

struct DashboardView: View {
    @EnvironmentObject var runner: Runner
    @EnvironmentObject var store: SettingsStore

    var body: some View {
        VStack(alignment: .leading, spacing: 12) {
            HStack(spacing: 10) {
                Circle().fill(runner.running ? Color.green : Color.secondary).frame(width: 12, height: 12)
                VStack(alignment: .leading, spacing: 2) {
                    Text(runner.running ? "Đang chạy" : "Đã dừng").font(.title3.bold())
                    Text(runner.running
                         ? "Đăng theo lịch \(store.s.postTimes) · \(store.s.autoPublish ? "tự đăng" : "duyệt qua Telegram")"
                         : "Bấm Bắt đầu chạy để app tự tạo bài theo lịch")
                        .foregroundStyle(.secondary)
                }
                Spacer()
                Button(runner.running ? "Dừng" : "Bắt đầu chạy") { runner.running ? runner.stop() : runner.start() }
                    .buttonStyle(.borderedProminent)
                    .tint(runner.running ? .red : .accentColor)
                    .controlSize(.large)
            }

            HStack {
                Button("Kiểm tra kết nối") { runner.runTask("Kiểm tra kết nối", ["check"]) }
                Button("Tạo bài thử (không đăng)") { runner.dryRun() }
                Button("Tạo & gửi duyệt ngay") { runner.runTask("Tạo & gửi duyệt", ["once"]) }
                Spacer()
                if let busy = runner.busyTask {
                    ProgressView().controlSize(.small)
                    Text(busy).foregroundStyle(.secondary)
                    Button("Huỷ") { runner.cancelTask() }
                }
                Button { NSWorkspace.shared.open(supportDir) } label: { Image(systemName: "folder") }
                    .help("Mở thư mục dữ liệu")
                Button { runner.log = "" } label: { Image(systemName: "trash") }
                    .help("Xoá log")
            }
            .disabled(false)

            LogView()
        }
    }
}

struct LogView: View {
    @EnvironmentObject var runner: Runner

    var body: some View {
        ScrollViewReader { proxy in
            ScrollView {
                Text(runner.log.isEmpty ? "Log sẽ hiện ở đây." : runner.log)
                    .font(.system(.caption, design: .monospaced))
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(10)
                Color.clear.frame(height: 1).id("end")
            }
            .background(Color(nsColor: .textBackgroundColor))
            .clipShape(RoundedRectangle(cornerRadius: 8))
            .onChange(of: runner.log) { _, _ in proxy.scrollTo("end", anchor: .bottom) }
        }
    }
}

// MARK: - Bài thử

struct PreviewView: View {
    @EnvironmentObject var runner: Runner

    var body: some View {
        VStack(alignment: .leading) {
            HStack {
                Button("Tạo bài thử (không đăng)") { runner.dryRun() }.buttonStyle(.borderedProminent)
                Button("Xem ảnh mẫu") { runner.previewImage() }
                if let busy = runner.busyTask {
                    ProgressView().controlSize(.small)
                    Text(busy + "… (vài phút)").foregroundStyle(.secondary)
                }
                Spacer()
            }
            HStack(alignment: .top, spacing: 20) {
                Group {
                    if let img = runner.lastPostImage {
                        Image(nsImage: img).resizable().scaledToFit()
                    } else {
                        RoundedRectangle(cornerRadius: 8).fill(.quaternary)
                            .overlay(Text("Chưa có ảnh").foregroundStyle(.secondary))
                    }
                }
                .frame(width: 320, height: 400)

                ScrollView {
                    Text(runner.lastPostText.isEmpty ? "Bấm \"Tạo bài thử\" để Claude viết 1 bài (chỉ cần Claude API key). Bài sẽ KHÔNG được đăng." : runner.lastPostText)
                        .textSelection(.enabled)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(10)
                }
                .background(Color(nsColor: .textBackgroundColor))
                .clipShape(RoundedRectangle(cornerRadius: 8))
            }
            .padding(.top, 8)
        }
    }
}

// MARK: - Cài đặt

struct SettingsView: View {
    @EnvironmentObject var store: SettingsStore
    @EnvironmentObject var runner: Runner
    @State private var appId = ""
    @State private var appSecret = ""
    @State private var userToken = ""
    @State private var loginItem = SMAppService.mainApp.status == .enabled

    let models = ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"]

    var body: some View {
        Form {
            if runner.running {
                Text("⚠️ App đang chạy — bấm Dừng rồi Bắt đầu chạy lại để áp dụng thay đổi.").foregroundStyle(.orange)
            }

            Section("Claude") {
                SecureField("API key (console.anthropic.com)", text: $store.s.anthropicKey)
                Picker("Model chọn đề", selection: $store.s.pickerModel) { ForEach(models, id: \.self) { Text($0) } }
                Picker("Model viết", selection: $store.s.writerModel) { ForEach(models, id: \.self) { Text($0) } }
                Picker("Model chấm điểm", selection: $store.s.judgeModel) { ForEach(models, id: \.self) { Text($0) } }
                Toggle("Cho Claude đọc bài gốc trước khi viết", isOn: $store.s.webFetch)
            }

            Section("Telegram (duyệt bài)") {
                SecureField("Bot token (@BotFather)", text: $store.s.telegramToken)
                HStack {
                    TextField("Chat ID", text: $store.s.telegramChatId)
                    Button("Tự lấy") {
                        runner.append("👉 Mở Telegram, nhắn /start cho bot của bạn…\n")
                        runner.runTask("Lấy chat_id", ["tg-chat-id"]) { out in
                            if let m = out.firstMatch(of: /chat_id = (-?\d+)/) {
                                SettingsStore.shared.s.telegramChatId = String(m.1)
                                SettingsStore.shared.save()
                            }
                        }
                    }
                    .disabled(store.s.telegramToken.isEmpty)
                }
            }

            Section("Facebook Page") {
                TextField("Page ID", text: $store.s.fbPageId)
                SecureField("Page token", text: $store.s.fbToken)
                DisclosureGroup("Lấy Page token tự động (từ Meta app)") {
                    TextField("App ID", text: $appId)
                    SecureField("App Secret", text: $appSecret)
                    SecureField("User token (Graph API Explorer)", text: $userToken)
                    Button("Lấy token") {
                        runner.runTask("Lấy Page token", ["fb-token", "--app-id", appId, "--app-secret", appSecret, "--user-token", userToken]) { out in
                            let pid = out.firstMatch(of: /page_id\s*=\s*"([^"]+)"/).map { String($0.1) }
                            let tok = out.firstMatch(of: /token\s*=\s*"([^"]+)"/).map { String($0.1) }
                            if let pid, let tok {
                                SettingsStore.shared.s.fbPageId = pid
                                SettingsStore.shared.s.fbToken = tok
                                SettingsStore.shared.save()
                                Runner.shared.append("✅ Đã điền Page ID và token của page đầu tiên.\n")
                            }
                        }
                    }
                    .disabled(appId.isEmpty || appSecret.isEmpty || userToken.isEmpty)
                }
            }

            Section("Page") {
                TextField("Tên page", text: $store.s.pageName)
                TextField("Chủ đề / ngách", text: $store.s.niche, axis: .vertical).lineLimit(2...4)
                TextField("Giọng văn", text: $store.s.voice, axis: .vertical).lineLimit(2...5)
                TextField("Ngôn ngữ", text: $store.s.language)
                TextField("Độ dài bài", text: $store.s.postLength)
            }

            Section("Lịch & duyệt") {
                TextField("Giờ đăng (cách nhau dấu phẩy)", text: $store.s.postTimes)
                Toggle("Tự đăng không chờ duyệt (bài đủ điểm)", isOn: $store.s.autoPublish)
                Stepper("Điểm tối thiểu: \(store.s.minScore)/100", value: $store.s.minScore, in: 50...100, step: 5)
                Stepper("Số vòng viết lại tối đa: \(store.s.maxRounds)", value: $store.s.maxRounds, in: 1...5)
                Toggle("Tự bắt đầu chạy khi mở app", isOn: $store.s.autoStartDaemon)
                Toggle("Mở PagePilot khi đăng nhập máy", isOn: $loginItem)
                    .onChange(of: loginItem) { _, on in
                        do {
                            if on { try SMAppService.mainApp.register() } else { try SMAppService.mainApp.unregister() }
                        } catch {
                            runner.append("❌ Không đặt được mở khi đăng nhập: \(error.localizedDescription)\n")
                        }
                    }
            }

            Section("Nguồn tin") {
                VStack(alignment: .leading) {
                    Text("RSS (mỗi dòng 1 link)").foregroundStyle(.secondary)
                    TextEditor(text: $store.s.rss).font(.system(.body, design: .monospaced)).frame(height: 90)
                }
                Stepper("Hacker News top: \(store.s.hnTop)", value: $store.s.hnTop, in: 0...100, step: 10)
                Stepper("Repo GitHub mới: \(store.s.ghRepos)", value: $store.s.ghRepos, in: 0...50, step: 5)
                Stepper("Repo tạo trong \(store.s.ghDays) ngày gần nhất", value: $store.s.ghDays, in: 1...30)
                SecureField("GitHub token (tuỳ chọn)", text: $store.s.githubToken)
            }

            Section("Ảnh") {
                TextField("Màu nền 1", text: $store.s.bgFrom)
                TextField("Màu nền 2", text: $store.s.bgTo)
                TextField("Màu nhấn", text: $store.s.accent)
                Button("Xem ảnh mẫu (tab Bài thử)") { runner.previewImage() }
            }
        }
        .formStyle(.grouped)
        .onChange(of: store.s) { _, _ in store.save() }
    }
}
