//! PagePilot: tự động vận hành Facebook Page bằng AI. Thư viện dùng chung cho CLI và app desktop.
pub mod assistant;
pub mod claude;
pub mod config;
pub mod daemon;
pub mod db;
pub mod facebook;
pub mod image;
pub mod llm;
pub mod media;
pub mod pipeline;
pub mod radar;
pub mod schedule;
pub mod sources;
pub mod telegram;

use anyhow::Result;
use pipeline::App;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Thư mục dữ liệu mặc định: macOS ~/Library/Application Support/PagePilot, Windows %APPDATA%\PagePilot, Linux ~/.local/share/PagePilot
pub fn default_data_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("PagePilot")
}

/// Mở App từ file cấu hình (dữ liệu nằm cạnh file cấu hình)
pub fn open_app(config_path: &Path) -> Result<App> {
    let cfg = config::Config::load(config_path)?;
    let base_dir = config_path.canonicalize()?.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(base_dir.join("data"))?;
    let http = reqwest::Client::builder().user_agent("pagepilot/0.2").timeout(Duration::from_secs(120)).build()?;
    Ok(App {
        db: db::Db::open(&base_dir.join("data/pagepilot.db"))?,
        llm: llm::Llm::new(cfg.secrets.anthropic_api_key.clone(), cfg.models.use_claude, cfg.models.local_first, cfg.llm.clone()),
        tg: telegram::Tg::new(&cfg.secrets.telegram_bot_token, cfg.telegram.chat_id),
        fb: facebook::Fb::new(http.clone(), &cfg.facebook.graph_version, &cfg.facebook.page_id, &cfg.secrets.facebook_page_token),
        http,
        cfg_path: config_path.canonicalize()?,
        base_dir,
        cfg,
        gen_lock: tokio::sync::Mutex::new(()),
    })
}

/// Kiểm tra kết nối: (tên, ổn?, chi tiết)
pub async fn check(app: &App) -> Vec<(String, bool, String)> {
    let mut out = vec![];
    match app
        .llm
        .ask(claude::Ask { model: &app.cfg.models.writer, system: "Trả lời đúng 1 từ.", user: "Nói: OK".into(), effort: "low", schema: None, tools: None })
        .await
    {
        Ok(a) => out.push(("AI".into(), true, format!("{} trả lời: {}", a.provider, a.text.trim().chars().take(20).collect::<String>()))),
        Err(e) => out.push(("AI".into(), false, format!("{e:#}"))),
    }
    match app.tg.get_me().await {
        Ok(v) => {
            let bot = format!("bot @{}", v["username"].as_str().unwrap_or("?"));
            if app.cfg.telegram.chat_id == 0 {
                out.push(("Telegram".into(), false, format!("{bot} — chưa có chat_id")));
            } else if let Err(e) = app.tg.send_text("👋 pagepilot kết nối thành công").await {
                out.push(("Telegram".into(), false, format!("{bot} — không gửi được tin: {e:#}")));
            } else {
                out.push(("Telegram".into(), true, bot));
            }
        }
        Err(e) => out.push(("Telegram".into(), false, format!("{e:#}"))),
    }
    match app.fb.page_name().await {
        Ok(n) => {
            let missing = app.fb.missing_scopes().await;
            if missing.is_empty() {
                out.push(("Facebook".into(), true, format!("Page: {n}")));
            } else {
                out.push(("Facebook".into(), false, format!("Page: {n} — token thiếu quyền {}", missing.join(", "))));
            }
        }
        Err(e) => out.push(("Facebook".into(), false, format!("{e:#}"))),
    }
    let all = sources::collect(&app.http, &app.cfg.sources, &app.cfg.secrets.github_token).await;
    out.push(("Nguồn tin".into(), !all.is_empty(), format!("{} tin", all.len())));
    out
}
