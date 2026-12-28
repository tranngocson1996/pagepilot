mod claude;
mod config;
mod db;
mod facebook;
mod image;
mod pipeline;
mod sources;
mod telegram;

use anyhow::{Context, Result};
use chrono::{Local, NaiveTime, TimeZone};
use clap::{Parser, Subcommand};
use pipeline::App;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

#[derive(Parser)]
#[command(name = "pagepilot", about = "Tự động vận hành Facebook Page bằng Claude")]
struct Cli {
    /// Đường dẫn file cấu hình
    #[arg(short, long, default_value = "config.toml", global = true)]
    config: PathBuf,
    #[command(subcommand)]
    cmd: Option<Cmd>,
}

#[derive(Subcommand)]
enum Cmd {
    /// Chạy liên tục: đăng theo lịch + bot Telegram (mặc định)
    Run,
    /// Tạo 1 bài ngay rồi gửi duyệt / tự đăng
    Once,
    /// Tạo thử 1 bài: chỉ lưu bài + ảnh, KHÔNG gửi Telegram, KHÔNG đăng Facebook
    DryRun,
    /// Kiểm tra kết nối Claude, Telegram, Facebook
    Check,
    /// Xem chat_id Telegram (nhắn /start cho bot trước)
    TgChatId,
    /// Đổi user token Facebook → Page token không hết hạn
    FbToken {
        #[arg(long)]
        app_id: String,
        #[arg(long)]
        app_secret: String,
        #[arg(long)]
        user_token: String,
    },
    /// Thử dựng ảnh không tốn API: data/preview.png
    PreviewImage {
        #[arg(long, default_value = "Repo mới giúp bạn tự động hoá Excel bằng AI")]
        title: String,
        #[arg(long, default_value = "Miễn phí, mã nguồn mở, cài trong 5 phút")]
        subtitle: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    use std::io::IsTerminal;
    tracing_subscriber::fmt()
        .with_ansi(std::io::stdout().is_terminal())
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "pagepilot=info".into()))
        .init();
    let cli = Cli::parse();
    let cfg = config::Config::load(&cli.config)?;
    let base_dir = cli.config.canonicalize()?.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let http = reqwest::Client::builder()
        .user_agent("pagepilot/0.1")
        .timeout(Duration::from_secs(120))
        .build()?;

    match cli.cmd.unwrap_or(Cmd::Run) {
        Cmd::FbToken { app_id, app_secret, user_token } => {
            return facebook::exchange_tokens(&http, &cfg.facebook.graph_version, &app_id, &app_secret, &user_token).await;
        }
        Cmd::TgChatId => return tg_chat_id(&cfg).await,
        Cmd::PreviewImage { title, subtitle } => {
            std::fs::create_dir_all(base_dir.join("data"))?;
            let out = base_dir.join("data/preview.png");
            let svg = image::build_svg(&cfg.image, &cfg.page.name, &title, &subtitle, "github.com");
            image::render(&svg, &out)?;
            println!("Đã tạo {}", out.display());
            return Ok(());
        }
        cmd => {
            std::fs::create_dir_all(base_dir.join("data"))?;
            let app = Arc::new(App {
                db: db::Db::open(&base_dir.join("data/pagepilot.db"))?,
                claude: claude::Claude::new(cfg.secrets.anthropic_api_key.clone()),
                tg: telegram::Tg::new(&cfg.secrets.telegram_bot_token, cfg.telegram.chat_id),
                fb: facebook::Fb::new(http.clone(), &cfg.facebook.graph_version, &cfg.facebook.page_id, &cfg.secrets.facebook_page_token),
                http,
                base_dir,
                cfg,
                gen_lock: tokio::sync::Mutex::new(()),
            });
            match cmd {
                Cmd::Check => check(&app).await,
                Cmd::Once => pipeline::run_once(&app).await,
                Cmd::DryRun => {
                    let id = pipeline::generate(&app).await?;
                    let p = app.db.get_post(id)?.context("không thấy bài")?;
                    println!("\n===== BÀI #{} · {} điểm =====\n{}\n\nẢnh: {}", p.id, p.score, p.body, p.image_path);
                    Ok(())
                }
                _ => run(app).await,
            }
        }
    }
}

async fn check(app: &App) -> Result<()> {
    print!("Claude …… ");
    match app
        .claude
        .ask(claude::Ask { model: &app.cfg.models.writer, system: "Trả lời đúng 1 từ.", user: "Nói: OK".into(), effort: "low", schema: None, tools: None })
        .await
    {
        Ok(t) => println!("✅ {}", t.trim()),
        Err(e) => println!("❌ {e:#}"),
    }
    print!("Telegram …… ");
    match app.tg.get_me().await {
        Ok(v) => {
            println!("✅ bot @{}", v["username"].as_str().unwrap_or("?"));
            if app.cfg.telegram.chat_id == 0 {
                println!("   ⚠️  chưa có chat_id — chạy: pagepilot tg-chat-id");
            } else if let Err(e) = app.tg.send_text("👋 pagepilot kết nối thành công").await {
                println!("   ❌ không gửi được tin tới chat_id: {e:#}");
            }
        }
        Err(e) => println!("❌ {e:#}"),
    }
    print!("Facebook …… ");
    match app.fb.page_name().await {
        Ok(n) => println!("✅ Page: {n}"),
        Err(e) => println!("❌ {e:#}"),
    }
    let all = sources::collect(&app.http, &app.cfg.sources, &app.cfg.secrets.github_token).await;
    println!("Nguồn tin … {} tin", all.len());
    Ok(())
}

async fn tg_chat_id(cfg: &config::Config) -> Result<()> {
    let tg = telegram::Tg::new(&cfg.secrets.telegram_bot_token, 0);
    let me = tg.get_me().await.context("Token bot Telegram sai")?;
    println!("Bot: @{} — hãy nhắn /start cho bot rồi chờ…", me["username"].as_str().unwrap_or("?"));
    loop {
        for u in tg.get_updates(0).await? {
            if let Some(chat) = u["message"]["chat"].as_object() {
                println!("chat_id = {}   ({})", chat["id"], chat.get("first_name").or(chat.get("title")).and_then(|v| v.as_str()).unwrap_or(""));
                return Ok(());
            }
        }
    }
}

// ---------------- chạy liên tục ----------------

async fn run(app: Arc<App>) -> Result<()> {
    tracing::info!(
        "pagepilot chạy — lịch {:?}, chế độ {}",
        app.cfg.page.post_times,
        if app.auto_mode() { "TỰ ĐỘNG" } else { "DUYỆT QUA TELEGRAM" }
    );
    let _ = app.tg.send_text(&format!("🚀 pagepilot đã chạy. Lịch: {}. Gõ /help để xem lệnh.", app.cfg.page.post_times.join(", "))).await;
    tokio::spawn(scheduler(app.clone()));
    bot_loop(app).await
}

fn next_slot(times: &[String]) -> Option<chrono::DateTime<Local>> {
    let now = Local::now();
    let today = now.date_naive();
    let mut best: Option<chrono::DateTime<Local>> = None;
    for t in times {
        let Ok(nt) = NaiveTime::parse_from_str(t.trim(), "%H:%M") else {
            tracing::warn!("Giờ sai định dạng HH:MM: {t}");
            continue;
        };
        for day in [today, today.succ_opt().unwrap()] {
            if let Some(dt) = Local.from_local_datetime(&day.and_time(nt)).earliest() {
                if dt > now && best.map_or(true, |b| dt < b) {
                    best = Some(dt);
                }
            }
        }
    }
    best
}

async fn scheduler(app: Arc<App>) {
    loop {
        let Some(next) = next_slot(&app.cfg.page.post_times) else {
            tracing::warn!("Không có giờ đăng hợp lệ trong post_times — lịch tắt");
            return;
        };
        tracing::info!("Lượt tiếp theo: {}", next.format("%d/%m %H:%M"));
        let wait = (next - Local::now()).to_std().unwrap_or(Duration::from_secs(1));
        tokio::time::sleep(wait).await;
        spawn_job(app.clone());
        tokio::time::sleep(Duration::from_secs(61)).await;
    }
}

fn spawn_job(app: Arc<App>) {
    tokio::spawn(async move {
        if let Err(e) = pipeline::run_once(&app).await {
            tracing::error!("Lỗi dây chuyền: {e:#}");
            let _ = app.tg.send_text(&format!("❌ Lỗi khi tạo bài: {e:#}")).await;
        }
    });
}

async fn bot_loop(app: Arc<App>) -> Result<()> {
    let mut offset = 0i64;
    loop {
        match app.tg.get_updates(offset).await {
            Ok(updates) => {
                for u in updates {
                    offset = u["update_id"].as_i64().unwrap_or(offset) + 1;
                    let app = app.clone();
                    tokio::spawn(async move {
                        if let Err(e) = handle_update(&app, &u).await {
                            tracing::error!("{e:#}");
                            let _ = app.tg.send_text(&format!("❌ {e:#}")).await;
                        }
                    });
                }
            }
            Err(e) => {
                tracing::warn!("Telegram: {e:#}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

async fn handle_update(app: &Arc<App>, u: &Value) -> Result<()> {
    let chat_id = app.cfg.telegram.chat_id;

    if let Some(cb) = u.get("callback_query") {
        if cb["message"]["chat"]["id"].as_i64() != Some(chat_id) {
            return Ok(());
        }
        let cb_id = cb["id"].as_str().unwrap_or("");
        let data = cb["data"].as_str().unwrap_or("");
        let (action, id) = data.split_once(':').unwrap_or(("", "0"));
        let id: i64 = id.parse().unwrap_or(0);
        match action {
            "ok" => {
                app.tg.answer_callback(cb_id, "Đang đăng…").await;
                pipeline::publish(app, id).await?;
            }
            "re" => {
                app.tg.answer_callback(cb_id, "Đang viết lại…").await;
                pipeline::rewrite(app, id, "Viết lại hay hơn: hook mạnh hơn, góc nhìn khác, gọn hơn.").await?;
            }
            "no" => {
                app.tg.answer_callback(cb_id, "Đã bỏ").await;
                if app.db.transition(id, "pending", "rejected")? {
                    if let Some(m) = cb["message"]["message_id"].as_i64() {
                        app.tg.remove_buttons(m).await;
                    }
                    app.tg.send_text(&format!("🗑 Đã bỏ bài #{id}")).await?;
                }
            }
            _ => {}
        }
        return Ok(());
    }

    let msg = &u["message"];
    if msg["chat"]["id"].as_i64() != Some(chat_id) {
        return Ok(());
    }
    let text = msg["text"].as_str().unwrap_or("").trim();

    // Reply vào bài chờ duyệt = yêu cầu sửa
    if let Some(reply_id) = msg["reply_to_message"]["message_id"].as_i64() {
        if let Some(p) = app.db.post_by_tg_msg(reply_id)? {
            return pipeline::rewrite(app, p.id, text).await;
        }
    }

    match text.split_whitespace().next().unwrap_or("") {
        "/now" => {
            app.tg.send_text("⏳ Đang tạo bài mới…").await?;
            spawn_job(app.clone());
        }
        "/status" => {
            let (published, pending, today) = app.db.stats();
            let next = next_slot(&app.cfg.page.post_times).map(|d| d.format("%d/%m %H:%M").to_string()).unwrap_or("-".into());
            app.tg
                .send_text(&format!(
                    "📊 Đã đăng: {published} (hôm nay {today})\n⏳ Chờ duyệt: {pending}\n🕒 Lượt tới: {next}\n⚙️ Chế độ: {}",
                    if app.auto_mode() { "tự động" } else { "duyệt tay" }
                ))
                .await?;
        }
        "/auto_on" => {
            app.db.set_setting("auto", "1")?;
            app.tg.send_text(&format!("🤖 Đã bật TỰ ĐỘNG. Bài ≥ {} điểm sẽ tự đăng, bài thấp hơn vẫn gửi bạn duyệt.", app.cfg.page.min_score)).await?;
        }
        "/auto_off" => {
            app.db.set_setting("auto", "0")?;
            app.tg.send_text("🙋 Đã tắt tự động. Mọi bài sẽ chờ bạn duyệt.").await?;
        }
        "/start" | "/help" => {
            app.tg
                .send_text(
                    "Lệnh:\n/now – tạo bài ngay\n/status – thống kê\n/auto_on – tự đăng không chờ duyệt\n/auto_off – quay lại duyệt tay\n\n\
                     Với mỗi bài: bấm ✅ Đăng / 🔁 Viết lại / ❌ Bỏ, hoặc reply tin nhắn bài viết để yêu cầu sửa cụ thể.",
                )
                .await?;
        }
        _ => {}
    }
    Ok(())
}
