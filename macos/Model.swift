// Mô hình dữ liệu: cài đặt, chạy lõi Rust, đọc SQLite.
import AppKit
import SQLite3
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
    @Published var lastPostScore: Int?
    @Published var stats = Stats()
    @Published var posts: [PostRow] = []

    private var daemon: Process?
    private var task: Process?

    var binary: URL {
        Bundle.main.url(forResource: "pagepilot", withExtension: nil) ?? URL(fileURLWithPath: "/usr/local/bin/pagepilot")
    }

    func refresh() {
        let (st, rows) = DB.load()
        if st != stats { stats = st }
        if rows != posts { posts = rows }
    }

    func note(_ s: String) {
        append("[\(Date().formatted(date: .omitted, time: .shortened))] \(s)\n")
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
                Runner.shared.note("Đã dừng (mã \(proc.terminationStatus))")
            }
        }
        do {
            try p.run()
            daemon = p
            running = true
            note("Bắt đầu chạy")
        } catch {
            note("Lỗi: không chạy được lõi — \(error.localizedDescription)")
        }
    }

    func stop() { daemon?.terminate() }

    func stopAll() {
        daemon?.terminate()
        task?.terminate()
    }

    // Chạy 1 tác vụ ngắn (check, dry-run, …)
    func runTask(_ label: String, _ args: [String], completion: ((String) -> Void)? = nil) {
        guard task == nil else { note("Đang chạy \"\(busyTask ?? "")\", chờ xong đã."); return }
        SettingsStore.shared.save()
        let (p, pipe) = makeProcess(args)
        let box = TextBox()
        stream(pipe, into: box)
        p.terminationHandler = { _ in
            pipe.fileHandleForReading.readabilityHandler = nil
            let rest = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            Task { @MainActor in
                box.text += rest
                Runner.shared.append(rest)
                Runner.shared.note("Xong: \(label)")
                Runner.shared.refresh()
                Runner.shared.task = nil
                Runner.shared.busyTask = nil
                completion?(box.text)
            }
        }
        do {
            note("Bắt đầu: \(label)")
            try p.run()
            task = p
            busyTask = label
        } catch {
            note("Lỗi: \(error.localizedDescription)")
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
            Runner.shared.lastPostScore = lines.first.flatMap { $0.firstMatch(of: /(\d+) điểm/) }.flatMap { Int($0.1) }
            Runner.shared.lastPostText = body.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
            if let img { Runner.shared.lastPostImage = NSImage(contentsOfFile: img) }
        }
    }

    func previewImage() {
        runTask("Ảnh mẫu", ["preview-image"]) { _ in
            Runner.shared.lastPostImage = NSImage(contentsOf: supportDir.appendingPathComponent("data/preview.png"))
        }
    }
}


// MARK: - Đọc SQLite (chỉ đọc)

struct Stats: Equatable {
    var published = 0
    var today = 0
    var pending = 0
}

struct PostRow: Identifiable, Equatable {
    let id: Int64
    let title: String
    let score: Int
    let status: String
    let created: String
}

enum DB {
    static var path: String { supportDir.appendingPathComponent("data/pagepilot.db").path }

    static func load() -> (Stats, [PostRow]) {
        guard FileManager.default.fileExists(atPath: path) else { return (Stats(), []) }
        var db: OpaquePointer?
        guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return (Stats(), []) }
        defer { sqlite3_close(db) }

        func scalar(_ sql: String) -> Int {
            var st: OpaquePointer?
            defer { sqlite3_finalize(st) }
            guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK, sqlite3_step(st) == SQLITE_ROW else { return 0 }
            return Int(sqlite3_column_int64(st, 0))
        }
        func text(_ st: OpaquePointer?, _ i: Int32) -> String {
            guard let c = sqlite3_column_text(st, i) else { return "" }
            return String(cString: c)
        }

        let stats = Stats(
            published: scalar("SELECT COUNT(*) FROM posts WHERE status='published'"),
            today: scalar("SELECT COUNT(*) FROM posts WHERE status='published' AND published_at >= date('now','localtime')"),
            pending: scalar("SELECT COUNT(*) FROM posts WHERE status='pending'")
        )
        var rows: [PostRow] = []
        var st: OpaquePointer?
        defer { sqlite3_finalize(st) }
        if sqlite3_prepare_v2(db, "SELECT id, source_title, score, status, created_at FROM posts ORDER BY id DESC LIMIT 8", -1, &st, nil) == SQLITE_OK {
            while sqlite3_step(st) == SQLITE_ROW {
                rows.append(PostRow(id: sqlite3_column_int64(st, 0), title: text(st, 1), score: Int(sqlite3_column_int64(st, 2)),
                                    status: text(st, 3), created: text(st, 4)))
            }
        }
        return (stats, rows)
    }
}

// MARK: - Lịch

enum Schedule {
    static func times(_ raw: String) -> [DateComponents] {
        raw.split(separator: ",").compactMap { part in
            let p = part.trimmingCharacters(in: .whitespaces).split(separator: ":")
            guard p.count == 2, let h = Int(p[0]), let m = Int(p[1]), (0..<24).contains(h), (0..<60).contains(m) else { return nil }
            return DateComponents(hour: h, minute: m)
        }
    }

    static func isValid(_ raw: String) -> Bool {
        let parts = raw.split(separator: ",").filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }
        return !parts.isEmpty && times(raw).count == parts.count
    }

    static func next(_ raw: String, from now: Date = Date()) -> Date? {
        let cal = Calendar.current
        return times(raw).compactMap { cal.nextDate(after: now, matching: $0, matchingPolicy: .nextTime) }.min()
    }
}

extension AppSettings {
    var hasClaude: Bool { !anthropicKey.trimmingCharacters(in: .whitespaces).isEmpty }
    var hasTelegram: Bool { !telegramToken.trimmingCharacters(in: .whitespaces).isEmpty && Int64(telegramChatId.trimmingCharacters(in: .whitespaces)) != nil }
    var hasFacebook: Bool { !fbPageId.trimmingCharacters(in: .whitespaces).isEmpty && !fbToken.trimmingCharacters(in: .whitespaces).isEmpty }
}
