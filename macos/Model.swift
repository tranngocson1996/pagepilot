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
    var rss = AppSettings.defaultRSS
    var hnTop = 30
    var ghRepos = 20
    var ghDays = 7
    var bgFrom = "#0f172a"
    var bgTo = "#1e3a8a"
    var accent = "#facc15"
    var autoStartDaemon = false
    // Lịch
    var scheduleMode = "random"      // random | fixed
    var postsPerDay = 3
    var windowStart = "07:00"
    var windowEnd = "22:00"
    var minGap = 90
    // Văn phong
    var humanizePass = true
    var styleExamples = ""
    // Ảnh
    var imgTemplate = "dark"         // dark | light | bold
    var watermarkText = ""
    var watermarkPosition = "bottom-right"
    var watermarkOpacity = 0.55
    var logoPath = ""
    // Facebook: danh sách page lấy được + thông tin page đang dùng
    var fbPages: [FBPage] = []
    var fbPageName = ""
    var fbPageFollowers: Int?
    var fbPagePicture = ""
    // AI miễn phí (thử theo thứ tự), Claude là dự phòng
    var geminiKey = ""
    var geminiModel = "auto"
    var groqKey = ""
    var groqModel = "auto"
    var openrouterKey = ""
    var openrouterModel = "auto"
    var lmstudioOn = false
    var lmstudioUrl = "http://localhost:1234/v1"
    var lmstudioModel = "auto"
    var trendingOn = true
    var trendingPriority = true
    var trendingSince = "daily"
    var trendingLangs = ""
    var batchMode = true
    var batchTime = "22:00"
    var ollamaOn = false
    var ollamaUrl = "http://localhost:11434/v1"
    var ollamaModel = "auto"
    var useClaude = true
    // Định dạng bài
    var signature = ""
    var breakLinks = true
    var hashtags = false
    // Ảnh nguồn
    var imageMode = "source"          // source | card
    var maxImages = 4
    var watermarkRight = ""
    var watermarkTile = true
    var readmeShot = true

    static let oldDefaultRSS = """
    https://techcrunch.com/category/artificial-intelligence/feed/
    https://www.theverge.com/rss/ai-artificial-intelligence/index.xml
    https://simonwillison.net/atom/everything/
    """
    static let defaultRSS = """
    https://genk.vn/rss/ai.rss
    https://tinhte.vn/rss
    https://vnexpress.net/rss/so-hoa.rss
    https://the-decoder.com/feed/
    https://techcrunch.com/category/artificial-intelligence/feed/
    https://www.theverge.com/rss/ai-artificial-intelligence/index.xml
    https://feeds.arstechnica.com/arstechnica/technology-lab
    https://simonwillison.net/atom/everything/
    """
}

struct FBPage: Codable, Equatable, Hashable, Identifiable {
    var id: String
    var name: String
    var token: String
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
        scheduleMode = v(.scheduleMode, scheduleMode)
        postsPerDay = v(.postsPerDay, postsPerDay)
        windowStart = v(.windowStart, windowStart)
        windowEnd = v(.windowEnd, windowEnd)
        minGap = v(.minGap, minGap)
        humanizePass = v(.humanizePass, humanizePass)
        styleExamples = v(.styleExamples, styleExamples)
        imgTemplate = v(.imgTemplate, imgTemplate)
        watermarkText = v(.watermarkText, watermarkText)
        watermarkPosition = v(.watermarkPosition, watermarkPosition)
        watermarkOpacity = v(.watermarkOpacity, watermarkOpacity)
        logoPath = v(.logoPath, logoPath)
        fbPages = v(.fbPages, fbPages)
        fbPageName = v(.fbPageName, fbPageName)
        fbPageFollowers = (try? c.decodeIfPresent(Int.self, forKey: .fbPageFollowers)) ?? nil
        fbPagePicture = v(.fbPagePicture, fbPagePicture)
        geminiKey = v(.geminiKey, geminiKey)
        geminiModel = v(.geminiModel, geminiModel)
        groqKey = v(.groqKey, groqKey)
        groqModel = v(.groqModel, groqModel)
        openrouterKey = v(.openrouterKey, openrouterKey)
        openrouterModel = v(.openrouterModel, openrouterModel)
        ollamaOn = v(.ollamaOn, ollamaOn)
        lmstudioOn = v(.lmstudioOn, lmstudioOn)
        lmstudioUrl = v(.lmstudioUrl, lmstudioUrl)
        lmstudioModel = v(.lmstudioModel, lmstudioModel)
        batchMode = v(.batchMode, batchMode)
        trendingOn = v(.trendingOn, trendingOn)
        trendingPriority = v(.trendingPriority, trendingPriority)
        trendingSince = v(.trendingSince, trendingSince)
        trendingLangs = v(.trendingLangs, trendingLangs)
        batchTime = v(.batchTime, batchTime)
        ollamaUrl = v(.ollamaUrl, ollamaUrl)
        ollamaModel = v(.ollamaModel, ollamaModel)
        useClaude = v(.useClaude, useClaude)
        signature = v(.signature, signature)
        breakLinks = v(.breakLinks, breakLinks)
        hashtags = v(.hashtags, hashtags)
        imageMode = v(.imageMode, imageMode)
        maxImages = v(.maxImages, maxImages)
        watermarkRight = v(.watermarkRight, watermarkRight)
        watermarkTile = v(.watermarkTile, watermarkTile)
        readmeShot = v(.readmeShot, readmeShot)
        // nâng cấp: danh sách RSS mặc định cũ → mới (thêm báo công nghệ Việt)
        if rss.trimmingCharacters(in: .whitespacesAndNewlines) == AppSettings.oldDefaultRSS.trimmingCharacters(in: .whitespacesAndNewlines) {
            rss = AppSettings.defaultRSS
        }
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
    /// Các nhà AI miễn phí theo thứ tự ưu tiên
    func llmToml() -> String {
        var rows: [(String, String, String, String)] = []
        let t = { (s: String) in s.trimmingCharacters(in: .whitespacesAndNewlines) }
        if !t(geminiKey).isEmpty { rows.append(("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", t(geminiKey), t(geminiModel))) }
        if !t(groqKey).isEmpty { rows.append(("Groq", "https://api.groq.com/openai/v1", t(groqKey), t(groqModel))) }
        if !t(openrouterKey).isEmpty { rows.append(("OpenRouter", "https://openrouter.ai/api/v1", t(openrouterKey), t(openrouterModel))) }
        if lmstudioOn { rows.append(("LM Studio", t(lmstudioUrl), "", t(lmstudioModel))) }
        if ollamaOn { rows.append(("Ollama", t(ollamaUrl), "", t(ollamaModel))) }
        return rows.map { r in
            "\n[[llm]]\nname = \(q(r.0))\nbase_url = \(q(r.1))\napi_key = \(q(r.2))\nmodel = \(q(r.3.isEmpty ? "auto" : r.3))\n"
        }.joined()
    }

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
        schedule_mode = \(q(scheduleMode))
        posts_per_day = \(postsPerDay)
        window_start = \(q(windowStart))
        window_end = \(q(windowEnd))
        min_gap_minutes = \(minGap)
        batch_mode = \(batchMode)
        batch_time = \(q(batchTime))
        signature = \(q(signature))
        break_links = \(breakLinks)
        hashtags = \(hashtags)\(styleExamples.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty ? "" : "\nexamples_file = \"style_examples.md\"")
        auto_publish = \(autoPublish)
        min_score = \(minScore)
        max_rounds = \(maxRounds)

        [models]
        picker = \(q(pickerModel))
        writer = \(q(writerModel))
        judge = \(q(judgeModel))
        research_with_web_fetch = \(webFetch)
        humanize_pass = \(humanizePass)
        use_claude = \(useClaude)

        [sources]
        rss = \(arr(feeds))
        hackernews_top = \(hnTop)
        github_new_repos = \(ghRepos)
        github_days = \(ghDays)
        github_trending = \(trendingOn)
        prioritize_trending = \(trendingOn && trendingPriority)
        trending_since = \(q(trendingSince))
        trending_languages = \(arr(trendingLangs.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }))

        [image]
        template = \(q(imgTemplate))
        watermark_text = \(q(watermarkText))
        watermark_position = \(q(watermarkPosition))
        watermark_opacity = \(String(format: "%.2f", watermarkOpacity))
        logo_path = \(q(logoPath))
        mode = \(q(imageMode))
        max_images = \(maxImages)
        watermark_right = \(q(effectiveWatermarkRight))
        watermark_tile = \(watermarkTile)
        readme_screenshot = \(readmeShot)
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
        \(llmToml())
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
        let ex = supportDir.appendingPathComponent("style_examples.md")
        if s.styleExamples.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
            try? FileManager.default.removeItem(at: ex)
        } else {
            try? s.styleExamples.write(to: ex, atomically: true, encoding: .utf8)
        }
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
    @Published var lastPostImages: [NSImage] = []
    @Published var lastPostScore: Int?
    @Published var stats = Stats()
    @Published var posts: [PostRow] = []
    @Published var todayPlan: [PlanSlot] = []
    /// Bài đang mở ở màn Bài viết
    @Published var selectedPost: Int64?
    @Published var allPosts: [PostRow] = []
    @Published var upcoming: [UpcomingSlot] = []
    @Published var sampleImage: NSImage?
    /// Lỗi kết nối Facebook (thiếu quyền, token sai…) — nil là ổn
    @Published var fbIssue: String?

    private var daemon: Process?
    private var task: Process?

    var binary: URL {
        Bundle.main.url(forResource: "pagepilot", withExtension: nil) ?? URL(fileURLWithPath: "/usr/local/bin/pagepilot")
    }

    func refresh() {
        let (st, rows) = DB.load()
        if st != stats { stats = st }
        if rows != posts { posts = rows }
        let plan = DB.todayPlan()
        if plan != todayPlan { todayPlan = plan }
        let all = DB.posts(limit: 200)
        if all != allPosts { allPosts = all }
        let up = DB.upcomingSlots()
        if up != upcoming { upcoming = up }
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

    private func stream(_ pipe: Pipe, into box: TextBox?, quiet: Bool = false) {
        pipe.fileHandleForReading.readabilityHandler = { h in
            let d = h.availableData
            if d.isEmpty { h.readabilityHandler = nil; return }
            let s = String(decoding: d, as: UTF8.self)
            Task { @MainActor in
                box?.text += s
                if !quiet { Runner.shared.append(s) }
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
    /// `quiet`: không đưa output vào nhật ký (dùng cho lệnh in token)
    func runTask(_ label: String, _ args: [String], quiet: Bool = false, completion: ((String) -> Void)? = nil) {
        guard task == nil else { note("Đang chạy \"\(busyTask ?? "")\", chờ xong đã."); return }
        SettingsStore.shared.save()
        let (p, pipe) = makeProcess(args)
        let box = TextBox()
        stream(pipe, into: box, quiet: quiet)
        p.terminationHandler = { _ in
            pipe.fileHandleForReading.readabilityHandler = nil
            let rest = String(decoding: pipe.fileHandleForReading.readDataToEndOfFile(), as: UTF8.self)
            Task { @MainActor in
                box.text += rest
                if !quiet { Runner.shared.append(rest) }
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

    func runBatch() {
        runTask("Viết lô", ["batch"])
    }

    /// Gửi duyệt / đăng / bỏ 1 bài (gọi lõi Rust)
    func postAction(_ id: Int64, _ action: String, label: String) {
        runTask("\(label) bài #\(id)", ["post", "--id", String(id), "--action", action])
    }

    /// Lấy phần JSON sau dấu "JSON:" trong output của lõi
    static func jsonPayload(_ out: String) -> Data? {
        guard let line = out.split(separator: "\n").first(where: { $0.hasPrefix("JSON:") }) else { return nil }
        return line.dropFirst(5).data(using: .utf8)
    }

    /// Dòng lỗi cuối (không chứa token) để báo cho người dùng
    static func lastError(_ out: String) -> String {
        out.split(separator: "\n").last(where: { $0.contains("Error") || $0.contains("lỗi") || $0.contains("Không") })
            .map(String.init) ?? "không rõ lỗi"
    }

    /// Đổi user token → danh sách page (token không hết hạn)
    func fetchPages(appId: String, appSecret: String, userToken: String) {
        runTask("Lấy danh sách page", ["fb-token", "--json", "--app-id", appId, "--app-secret", appSecret, "--user-token", userToken], quiet: true) { out in
            guard let d = Runner.jsonPayload(out), let pages = try? JSONDecoder().decode([FBPage].self, from: d), !pages.isEmpty else {
                Runner.shared.note("Lỗi lấy page: \(Runner.lastError(out))")
                return
            }
            let store = SettingsStore.shared
            store.s.fbPages = pages
            let keep = pages.first(where: { $0.id == store.s.fbPageId }) ?? pages[0]
            Runner.shared.note("Tìm thấy \(pages.count) page. Đang dùng: \(keep.name)")
            Runner.shared.selectPage(keep)
        }
    }

    func selectPage(_ p: FBPage) {
        let store = SettingsStore.shared
        store.s.fbPageId = p.id
        store.s.fbToken = p.token
        store.s.fbPageName = p.name
        store.s.fbPageFollowers = nil
        store.s.fbPagePicture = ""
        store.save()
        fetchPageInfo()
    }

    /// Đọc tên, ảnh đại diện, người theo dõi của page đang cấu hình
    func fetchPageInfo() {
        guard SettingsStore.shared.s.hasFacebook else { return }
        runTask("Đọc thông tin page", ["fb-page-info"], quiet: true) { out in
            struct Info: Decodable { let name: String?; let followers: Int?; let picture: String?; let error: String? }
            guard let d = Runner.jsonPayload(out), let info = try? JSONDecoder().decode(Info.self, from: d) else {
                Runner.shared.fbIssue = "Không đọc được page: \(Runner.lastError(out))"
                Runner.shared.note(Runner.shared.fbIssue ?? "")
                return
            }
            if let err = info.error {
                Runner.shared.fbIssue = err
                Runner.shared.note("Facebook: \(err)")
                return
            }
            Runner.shared.fbIssue = nil
            let store = SettingsStore.shared
            store.s.fbPageName = info.name ?? store.s.fbPageName
            store.s.fbPageFollowers = info.followers
            store.s.fbPagePicture = info.picture ?? ""
            store.save()
            Runner.shared.note("Page: \(info.name ?? "?")")
        }
    }

    func dryRun() {
        runTask("Tạo bài thử", ["dry-run"]) { out in
            guard let r = out.range(of: "===== BÀI") else { return }
            let tail = out[r.lowerBound...]
            let lines = tail.split(separator: "\n", omittingEmptySubsequences: false)
            var body: [Substring] = []
            var imgs: [String] = []
            for l in lines.dropFirst() {
                if l.hasPrefix("Ảnh: ") { imgs.append(String(l.dropFirst(5))); continue }
                if imgs.isEmpty { body.append(l) }
            }
            Runner.shared.lastPostScore = lines.first.flatMap { $0.firstMatch(of: /(\d+) điểm/) }.flatMap { Int($0.1) }
            Runner.shared.lastPostText = body.joined(separator: "\n").trimmingCharacters(in: .whitespacesAndNewlines)
            Runner.shared.lastPostImages = imgs.compactMap { NSImage(contentsOfFile: $0) }
            Runner.shared.lastPostImage = Runner.shared.lastPostImages.first
        }
    }

    func previewImage() {
        runTask("Ảnh mẫu", ["preview-image"]) { _ in
            let img = NSImage(contentsOf: supportDir.appendingPathComponent("data/preview.png"))
            Runner.shared.sampleImage = img
        }
    }
}


// MARK: - Đọc SQLite (chỉ đọc)

struct Stats: Equatable {
    var published = 0
    var today = 0
    var pending = 0
}

/// 1 khung giờ đăng sắp tới + bài sẽ đăng (nếu có trong hàng chờ)
struct UpcomingSlot: Identifiable, Equatable {
    var id: String { day + time }
    let day: String       // "hôm nay" / "ngày mai"
    let time: String
    let postId: Int64?
    let title: String?
}

struct PlanSlot: Identifiable, Equatable {
    var id: String { time }
    let time: String
    let done: Bool
}

struct PostDetail: Equatable {
    let id: Int64
    let title: String
    let score: Int
    let status: String
    let created: String
    let body: String
    let images: [String]
    let sources: [String]
    let llm: String
    let rounds: Int
    let fbId: String
    let publishedAt: String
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
        if sqlite3_prepare_v2(db, "SELECT id, source_title, score, status, created_at FROM posts ORDER BY id DESC LIMIT 6", -1, &st, nil) == SQLITE_OK {
            while sqlite3_step(st) == SQLITE_ROW {
                rows.append(PostRow(id: sqlite3_column_int64(st, 0), title: text(st, 1), score: Int(sqlite3_column_int64(st, 2)),
                                    status: text(st, 3), created: text(st, 4)))
            }
        }
        return (stats, rows)
    }

    static func posts(limit: Int) -> [PostRow] {
        guard FileManager.default.fileExists(atPath: path) else { return [] }
        var db: OpaquePointer?
        guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_close(db) }
        var st: OpaquePointer?
        defer { sqlite3_finalize(st) }
        var rows: [PostRow] = []
        let sql = "SELECT id, source_title, score, status, created_at FROM posts ORDER BY id DESC LIMIT \(limit)"
        guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK else { return [] }
        while sqlite3_step(st) == SQLITE_ROW {
            func text(_ i: Int32) -> String { sqlite3_column_text(st, i).map { String(cString: $0) } ?? "" }
            rows.append(PostRow(id: sqlite3_column_int64(st, 0), title: text(1), score: Int(sqlite3_column_int64(st, 2)), status: text(3), created: text(4)))
        }
        return rows
    }

    static func detail(_ id: Int64) -> PostDetail? {
        guard FileManager.default.fileExists(atPath: path) else { return nil }
        var db: OpaquePointer?
        guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return nil }
        defer { sqlite3_close(db) }
        var st: OpaquePointer?
        defer { sqlite3_finalize(st) }
        let sql = "SELECT id, source_title, score, status, created_at, body, image_path, COALESCE(sources, source_url), COALESCE(llm,''), COALESCE(rounds,0), COALESCE(fb_id,''), COALESCE(published_at,'') FROM posts WHERE id=?1"
        guard sqlite3_prepare_v2(db, sql, -1, &st, nil) == SQLITE_OK else { return nil }
        sqlite3_bind_int64(st, 1, id)
        guard sqlite3_step(st) == SQLITE_ROW else { return nil }
        func text(_ i: Int32) -> String { sqlite3_column_text(st, i).map { String(cString: $0) } ?? "" }
        return PostDetail(
            id: id, title: text(1), score: Int(sqlite3_column_int64(st, 2)), status: text(3), created: text(4), body: text(5),
            images: text(6).split(separator: "\n").map(String.init).filter { !$0.isEmpty },
            sources: text(7).split(separator: "\n").map(String.init).filter { !$0.isEmpty },
            llm: text(8), rounds: Int(sqlite3_column_int64(st, 9)), fbId: text(10), publishedAt: text(11)
        )
    }

    static func setting(_ key: String) -> String? {
        guard FileManager.default.fileExists(atPath: path) else { return nil }
        var db: OpaquePointer?
        guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return nil }
        defer { sqlite3_close(db) }
        var st: OpaquePointer?
        defer { sqlite3_finalize(st) }
        guard sqlite3_prepare_v2(db, "SELECT value FROM settings WHERE key=?1", -1, &st, nil) == SQLITE_OK else { return nil }
        let SQLITE_TRANSIENT = unsafeBitCast(-1, to: sqlite3_destructor_type.self)
        sqlite3_bind_text(st, 1, key, -1, SQLITE_TRANSIENT)
        guard sqlite3_step(st) == SQLITE_ROW, let c = sqlite3_column_text(st, 0) else { return nil }
        return String(cString: c)
    }

    static func dayKey(_ d: Date) -> String {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd"
        f.locale = Locale(identifier: "en_US_POSIX")
        return f.string(from: d)
    }

    static func planTimes(_ day: String) -> [String] {
        guard let v = setting("plan:\(day)"), let bar = v.firstIndex(of: "|") else { return [] }
        return v[v.index(after: bar)...].split(separator: ",").map(String.init)
    }

    /// Hàng chờ (bài đã duyệt, cũ trước)
    static func queue() -> [(Int64, String)] {
        guard FileManager.default.fileExists(atPath: path) else { return [] }
        var db: OpaquePointer?
        guard sqlite3_open_v2(path, &db, SQLITE_OPEN_READONLY, nil) == SQLITE_OK else { return [] }
        defer { sqlite3_close(db) }
        var st: OpaquePointer?
        defer { sqlite3_finalize(st) }
        guard sqlite3_prepare_v2(db, "SELECT id, source_title FROM posts WHERE status='approved' ORDER BY approved_at, id", -1, &st, nil) == SQLITE_OK else { return [] }
        var out: [(Int64, String)] = []
        while sqlite3_step(st) == SQLITE_ROW {
            out.append((sqlite3_column_int64(st, 0), sqlite3_column_text(st, 1).map { String(cString: $0) } ?? ""))
        }
        return out
    }

    /// Khung giờ còn lại hôm nay + ngày mai, ghép với bài trong hàng chờ theo thứ tự
    static func upcomingSlots() -> [UpcomingSlot] {
        let today = dayKey(Date())
        let tomorrow = dayKey(Date().addingTimeInterval(86_400))
        let fired = Set((setting("fired:\(today)") ?? "").split(separator: ",").map(String.init))
        let now = hmNow()
        var slots: [(String, String)] = planTimes(today).filter { $0 > now && !fired.contains($0) }.map { ("hôm nay", $0) }
        slots += planTimes(tomorrow).map { ("ngày mai", $0) }
        let q = queue()
        return slots.enumerated().map { i, s in
            UpcomingSlot(day: s.0, time: s.1, postId: i < q.count ? q[i].0 : nil, title: i < q.count ? q[i].1 : nil)
        }
    }

    /// Lịch hôm nay do lõi bốc (lưu ở settings `plan:YYYY-MM-DD` dạng "chữ-ký|HH:MM,HH:MM")
    static func todayPlan() -> [PlanSlot] {
        let f = DateFormatter()
        f.dateFormat = "yyyy-MM-dd"
        f.locale = Locale(identifier: "en_US_POSIX")
        let day = f.string(from: Date())
        guard let v = setting("plan:\(day)"), let bar = v.firstIndex(of: "|") else { return [] }
        let times = v[v.index(after: bar)...].split(separator: ",").map(String.init)
        let fired = Set((setting("fired:\(day)") ?? "").split(separator: ",").map(String.init))
        return times.map { PlanSlot(time: $0, done: fired.contains($0)) }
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
    /// Watermark góc phải: trống thì dùng "Fb <tên page>"
    var effectiveWatermarkRight: String {
        let w = watermarkRight.trimmingCharacters(in: .whitespaces)
        if !w.isEmpty { return w }
        return fbPageName.isEmpty ? "" : "Fb \(fbPageName)"
    }

    var hasClaude: Bool { !anthropicKey.trimmingCharacters(in: .whitespaces).isEmpty }
    var hasFreeAI: Bool {
        [geminiKey, groqKey, openrouterKey].contains { !$0.trimmingCharacters(in: .whitespaces).isEmpty } || ollamaOn || lmstudioOn
    }
    /// Số bài mỗi ngày theo lịch
    var perDay: Int {
        scheduleMode == "fixed" ? postTimes.split(separator: ",").filter { !$0.trimmingCharacters(in: .whitespaces).isEmpty }.count : postsPerDay
    }

    /// Có AI để viết bài (miễn phí hoặc Claude)
    var hasAI: Bool { hasFreeAI || (hasClaude && useClaude) }
    var hasTelegram: Bool { !telegramToken.trimmingCharacters(in: .whitespaces).isEmpty && Int64(telegramChatId.trimmingCharacters(in: .whitespaces)) != nil }
    var hasFacebook: Bool { !fbPageId.trimmingCharacters(in: .whitespaces).isEmpty && !fbToken.trimmingCharacters(in: .whitespaces).isEmpty }
}
