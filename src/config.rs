use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Cấu hình mặc định cho lần chạy đầu (giống config.example.toml)
pub const DEFAULT_TOML: &str = include_str!("../config.example.toml");

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Config {
    pub page: Page,
    #[serde(default)]
    pub models: Models,
    #[serde(default)]
    pub sources: Sources,
    #[serde(default)]
    pub image: ImageCfg,
    pub facebook: Facebook,
    pub telegram: Telegram,
    #[serde(default)]
    pub secrets: Secrets,
    /// Các nhà cung cấp AI miễn phí (chuẩn OpenAI), thử theo thứ tự trước Claude
    #[serde(default)]
    pub llm: Vec<LlmProvider>,
    #[serde(default)]
    pub assistant: Assistant,
    #[serde(default)]
    pub radar: Radar,
}

/// Trợ lý chăm khách: trả lời tin nhắn Messenger + bình luận trên Page
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct Assistant {
    pub enabled: bool,
    pub messages: bool,
    pub comments: bool,
    /// Khi người bình luận hỏi giá/cần tư vấn: nhắn riêng cho họ (private reply, 1 lần/bình luận)
    pub private_reply: bool,
    /// Bấm thích bình luận đã trả lời
    pub like_comments: bool,
    pub poll_seconds: u64,
    /// File kiến thức sản phẩm (cạnh config.toml)
    pub knowledge_file: String,
    /// Có các từ này → luôn chuyển cho người thật
    pub escalate_keywords: Vec<String>,
    /// Tin nhắn chờ gửi khách khi chuyển cho người thật (trống = không gửi)
    pub holding_message: String,
    /// Bạn tự trả lời trong cuộc trò chuyện → AI ngừng ở cuộc đó bấy nhiêu giờ
    pub pause_hours_after_human: i64,
    /// Chỉ trả lời bình luận của bài đăng trong bấy nhiêu ngày gần đây
    pub comment_days: i64,
}

impl Default for Assistant {
    fn default() -> Self {
        Self {
            enabled: false,
            messages: true,
            comments: true,
            private_reply: false,
            like_comments: true,
            poll_seconds: 45,
            knowledge_file: "knowledge.md".into(),
            escalate_keywords: ["hợp tác", "quảng cáo", "booking", "báo giá", "tài trợ", "lừa đảo", "tố cáo", "luật sư", "bản quyền"]
                .iter()
                .map(|s| s.to_string())
                .collect(),
            holding_message: "Cảm ơn bạn đã nhắn, mình đọc rồi và sẽ trả lời bạn sớm nhé!".into(),
            pause_hours_after_human: 6,
            comment_days: 7,
        }
    }
}

/// Radar: theo dõi nguồn công khai (RSS, trang web, GitHub) → báo Telegram
#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct Radar {
    pub enabled: bool,
    pub interval_minutes: u64,
    /// Tóm tắt thay đổi bằng AI (tốn lượt gọi AI)
    pub summarize: bool,
    pub items: Vec<RadarItem>,
}

impl Default for Radar {
    fn default() -> Self {
        Self { enabled: false, interval_minutes: 30, summarize: true, items: vec![] }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct RadarItem {
    pub label: String,
    pub url: String,
    /// "auto" | "rss" | "web" | "github"
    #[serde(default = "d_auto")]
    pub kind: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct LlmProvider {
    pub name: String,
    pub base_url: String,
    #[serde(default)]
    pub api_key: String,
    /// "auto" = tự chọn model phù hợp từ danh sách của nhà cung cấp
    #[serde(default = "d_auto")]
    pub model: String,
    #[serde(default = "d_true")]
    pub enabled: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Page {
    pub name: String,
    pub niche: String,
    #[serde(default = "d_language")]
    pub language: String,
    #[serde(default)]
    pub voice: String,
    #[serde(default = "d_length")]
    pub post_length: String,
    /// File chứa vài bài mẫu đúng giọng page (tuỳ chọn)
    #[serde(default)]
    pub examples_file: Option<String>,
    #[serde(default = "d_times")]
    pub post_times: Vec<String>,
    /// "random" = giờ ngẫu nhiên mỗi ngày trong khung giờ; "fixed" = đúng post_times
    #[serde(default = "d_mode")]
    pub schedule_mode: String,
    #[serde(default = "d_per_day")]
    pub posts_per_day: u32,
    #[serde(default = "d_wstart")]
    pub window_start: String,
    #[serde(default = "d_wend")]
    pub window_end: String,
    #[serde(default = "d_gap")]
    pub min_gap_minutes: u32,
    /// Viết theo lô: đến `batch_time` viết đủ bài cho ngày hôm sau, bài duyệt xong vào hàng chờ
    #[serde(default = "d_true")]
    pub batch_mode: bool,
    #[serde(default = "d_batch_time")]
    pub batch_time: String,
    #[serde(default)]
    pub auto_publish: bool,
    #[serde(default = "d_min_score")]
    pub min_score: i64,
    #[serde(default = "d_rounds")]
    pub max_rounds: u32,
    /// Dòng chữ ký chèn giữa bài, ví dụ "Fb Hỏi Dân It Offical." — trống thì không chèn
    #[serde(default)]
    pub signature: String,
    /// Viết link dạng "www. youtube. com" để Facebook không giảm tiếp cận vì link ngoài
    #[serde(default = "d_true")]
    pub break_links: bool,
    #[serde(default)]
    pub hashtags: bool,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct Models {
    pub picker: String,
    pub writer: String,
    pub judge: String,
    pub research_with_web_fetch: bool,
    /// Thêm 1 bước biên tập văn phong cho tự nhiên trước khi chấm
    pub humanize_pass: bool,
    /// Dùng Claude khi các nhà cung cấp miễn phí lỗi hoặc hết lượt
    pub use_claude: bool,
    /// Ưu tiên AI chạy trên máy (LM Studio / Ollama) trước, lỗi mới sang các API online
    pub local_first: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            picker: "claude-opus-5-5".into(),
            writer: "claude-opus-5-5".into(),
            judge: "claude-opus-5-5".into(),
            research_with_web_fetch: true,
            humanize_pass: true,
            use_claude: true,
            local_first: true,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Sources {
    #[serde(default)]
    pub rss: Vec<String>,
    #[serde(default = "d_hn")]
    pub hackernews_top: usize,
    #[serde(default = "d_gh")]
    pub github_new_repos: usize,
    #[serde(default = "d_gh_days")]
    pub github_days: i64,
    /// Đọc trang github.com/trending
    #[serde(default = "d_true")]
    pub github_trending: bool,
    /// "daily" | "weekly" | "monthly"
    #[serde(default = "d_since")]
    pub trending_since: String,
    /// Lọc ngôn ngữ, ví dụ ["python", "typescript"] — trống = mọi ngôn ngữ
    #[serde(default)]
    pub trending_languages: Vec<String>,
    /// Chọn đề trong repo trending trước, hết/không hợp mới tới nguồn khác
    #[serde(default = "d_true")]
    pub prioritize_trending: bool,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            rss: vec![],
            hackernews_top: d_hn(),
            github_new_repos: d_gh(),
            github_days: d_gh_days(),
            github_trending: true,
            trending_since: d_since(),
            trending_languages: vec![],
            prioritize_trending: true,
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
#[serde(default)]
pub struct ImageCfg {
    /// "dark" | "light" | "bold"
    pub template: String,
    pub font_family: String,
    pub bg_from: String,
    pub bg_to: String,
    pub accent: String,
    pub text: String,
    /// Chữ watermark, ví dụ "fb.com/tenpage" — để trống thì không in
    pub watermark_text: String,
    /// "bottom-right" | "bottom-left" | "top-right" | "diagonal"
    pub watermark_position: String,
    pub watermark_opacity: f32,
    /// Đường dẫn logo PNG (tuỳ chọn)
    pub logo_path: String,
    /// "source" = ảnh thật lấy từ bài nguồn (thiếu thì tự tạo), "card" = luôn tự tạo
    pub mode: String,
    pub max_images: usize,
    /// Watermark góc phải dưới, ví dụ "Fb Tên Page" (watermark_text là góc trái dưới, ví dụ "@tenpage")
    pub watermark_right: String,
    /// Phủ chữ watermark mờ lặp lại khắp ảnh
    pub watermark_tile: bool,
    /// Repo GitHub: chụp README (giao diện tối, khung cửa sổ Mac) bằng Chrome/Edge chạy ngầm
    pub readme_screenshot: bool,
    /// Đường dẫn Chrome/Edge/Chromium — trống thì tự tìm
    pub browser_path: String,
}

impl Default for ImageCfg {
    fn default() -> Self {
        Self {
            font_family: "Arial, Helvetica, DejaVu Sans, Noto Sans, sans-serif".into(),
            bg_from: "#0f172a".into(),
            bg_to: "#1e3a8a".into(),
            accent: "#facc15".into(),
            text: "#ffffff".into(),
            template: "dark".into(),
            watermark_text: String::new(),
            watermark_position: "bottom-right".into(),
            watermark_opacity: 0.55,
            logo_path: String::new(),
            mode: "source".into(),
            max_images: 4,
            watermark_right: String::new(),
            watermark_tile: true,
            readme_screenshot: true,
            browser_path: String::new(),
        }
    }
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Facebook {
    pub page_id: String,
    /// Meta app dùng để đổi token dài hạn (nhớ để khỏi nhập lại)
    #[serde(default)]
    pub app_id: String,
    #[serde(default = "d_graph")]
    pub graph_version: String,
}

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct Telegram {
    pub chat_id: i64,
}

#[derive(Debug, Deserialize, Serialize, Clone, Default)]
pub struct Secrets {
    #[serde(default)]
    pub anthropic_api_key: String,
    #[serde(default)]
    pub telegram_bot_token: String,
    #[serde(default)]
    pub facebook_page_token: String,
    #[serde(default)]
    pub github_token: String,
    #[serde(default)]
    pub facebook_app_secret: String,
}

fn d_language() -> String { "Tiếng Việt".into() }
fn d_length() -> String { "150-250 từ".into() }
fn d_times() -> Vec<String> { vec!["07:30".into(), "12:00".into(), "20:30".into()] }
fn d_since() -> String { "daily".into() }
fn d_batch_time() -> String { "22:00".into() }
fn d_auto() -> String { "auto".into() }
fn d_true() -> bool { true }
fn d_mode() -> String { "random".into() }
fn d_per_day() -> u32 { 3 }
fn d_wstart() -> String { "07:00".into() }
fn d_wend() -> String { "22:00".into() }
fn d_gap() -> u32 { 90 }
fn d_min_score() -> i64 { 80 }
fn d_rounds() -> u32 { 3 }
fn d_hn() -> usize { 30 }
fn d_gh() -> usize { 20 }
fn d_gh_days() -> i64 { 7 }
fn d_graph() -> String { "v24.0".into() }

impl Page {
    /// Số bài mỗi ngày theo cài đặt lịch
    pub fn per_day(&self) -> usize {
        if self.schedule_mode == "fixed" {
            self.post_times.len()
        } else {
            self.posts_per_day as usize
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Không đọc được file cấu hình {}", path.display()))?;
        let mut cfg: Config = toml::from_str(&raw).context("config.toml sai định dạng")?;
        // Biến môi trường được ưu tiên hơn file
        let env = |k: &str, v: &mut String| {
            if let Ok(x) = std::env::var(k) {
                if !x.is_empty() {
                    *v = x;
                }
            }
        };
        env("ANTHROPIC_API_KEY", &mut cfg.secrets.anthropic_api_key);
        env("TELEGRAM_BOT_TOKEN", &mut cfg.secrets.telegram_bot_token);
        env("FACEBOOK_PAGE_TOKEN", &mut cfg.secrets.facebook_page_token);
        env("GITHUB_TOKEN", &mut cfg.secrets.github_token);
        Ok(cfg)
    }

    /// Đọc cấu hình; chưa có file thì tạo cấu hình mặc định
    pub fn load_or_default(path: &Path) -> Result<Self> {
        if path.exists() {
            return Self::load(path);
        }
        let cfg: Config = toml::from_str(DEFAULT_TOML)?;
        cfg.save(path)?;
        Ok(cfg)
    }

    /// Ghi cấu hình ra TOML (quyền chỉ chủ máy đọc được trên macOS/Linux)
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text = format!("# Tạo bởi PagePilot — sửa trong app\n{}", toml::to_string_pretty(self)?);
        std::fs::write(path, text)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }

    pub fn style_examples(&self, base: &Path) -> String {
        match &self.page.examples_file {
            Some(f) => std::fs::read_to_string(base.join(f)).unwrap_or_default(),
            None => String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_then_load_roundtrip() {
        let mut cfg: Config = toml::from_str(DEFAULT_TOML).unwrap();
        cfg.page.name = "Trang \"thử\" nghiệm".into();
        cfg.page.voice = "Dòng 1\nDòng 2".into();
        cfg.llm.push(LlmProvider { name: "Gemini".into(), base_url: "https://x/v1".into(), api_key: "k".into(), model: "auto".into(), enabled: true });
        let dir = std::env::temp_dir().join(format!("pp-cfg-{}", std::process::id()));
        let path = dir.join("config.toml");
        cfg.save(&path).unwrap();
        let back = Config::load(&path).unwrap();
        assert_eq!(back.page.name, cfg.page.name);
        assert_eq!(back.page.voice, cfg.page.voice);
        assert_eq!(back.llm.len(), 1);
        assert_eq!(back.sources.rss, cfg.sources.rss);
        assert_eq!(back.page.batch_time, cfg.page.batch_time);
        let _ = std::fs::remove_dir_all(dir);
    }
}
