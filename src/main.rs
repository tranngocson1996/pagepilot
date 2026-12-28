mod claude;
mod config;
mod db;
mod facebook;
mod image;
mod llm;
mod media;
mod pipeline;
mod schedule;
mod sources;
mod telegram;

use anyhow::{Context, Result};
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
        /// In danh sách page dạng JSON (cho app macOS)
        #[arg(long)]
        json: bool,
    },
    /// In tên, ảnh đại diện, số người theo dõi của page đang cấu hình (JSON)
    FbPageInfo,
    /// Xem lịch đăng hôm nay (tạo lịch ngẫu nhiên nếu chưa có)
    Plan,
    /// Viết lô ngay: mặc định đủ bài cho các lượt sắp tới theo cài đặt
    Batch {
        #[arg(long)]
        count: Option<usize>,
    },
    /// Thao tác với 1 bài: send (gửi duyệt Telegram) | publish (đăng ngay) | reimage (làm lại ảnh) | reject (bỏ)
    Post {
        #[arg(long)]
        id: i64,
        #[arg(long)]
        action: String,
    },
    /// Thử từng nhà cung cấp AI (miễn phí trước, Claude sau)
    LlmTest,
    /// Xem các tin mới app đang có (GitHub Trending đứng đầu)
    Sources {
        #[arg(long, default_value_t = 15)]
        limit: usize,
    },
    /// Thử lấy ảnh thật (có watermark) từ 1 link, không tốn AI
    SourceImages {
        #[arg(long)]
        url: String,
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
        Cmd::FbToken { app_id, app_secret, user_token, json } => {
            return facebook::exchange_tokens(&http, &cfg.facebook.graph_version, &app_id, &app_secret, &user_token, json).await;
        }
        Cmd::FbPageInfo => {
            let fb = facebook::Fb::new(http.clone(), &cfg.facebook.graph_version, &cfg.facebook.page_id, &cfg.secrets.facebook_page_token);
            match fb.page_info().await {
                Ok(info) => println!("JSON:{info}"),
                Err(e) => {
                    let missing = fb.missing_scopes().await;
                    let msg = if missing.is_empty() {
                        format!("{e:#}")
                    } else {
                        format!("Token thiếu quyền: {}. Tạo lại user token có đủ quyền rồi bấm \"Lấy danh sách page\".", missing.join(", "))
                    };
                    println!("JSON:{}", serde_json::json!({"error": msg, "missing": missing}));
                }
            }
            return Ok(());
        }
        Cmd::TgChatId => return tg_chat_id(&cfg).await,
        Cmd::Sources { limit } => {
            let all = sources::collect(&http, &cfg.sources, &cfg.secrets.github_token).await;
            let trending = all.iter().filter(|c| c.source == sources::TRENDING).count();
            println!("{} tin, trong đó {trending} repo GitHub Trending ({})\n", all.len(), cfg.sources.trending_since);
            for c in all.iter().take(limit) {
                println!("[{}] {}\n    {}\n", c.source, c.title, sources::truncate(&c.summary, 140));
            }
            return Ok(());
        }
        Cmd::SourceImages { url } => {
            let page = media::fetch_source(&url).await?;
            println!("Trang: {} — {} ảnh ứng viên, {} ký tự chữ", page.title.trim(), page.images.len(), page.text.chars().count());
            let dir = base_dir.join("data").join("images");
            std::fs::create_dir_all(&dir)?;
            let stem = format!("thu-{}", chrono::Local::now().format("%H%M%S"));
            let imgs = media::source_images(&[page], &cfg.image, &cfg.image.font_family, &dir, &stem).await;
            if imgs.is_empty() {
                println!("Không có ảnh dùng được");
            }
            for p in imgs {
                println!("Ảnh: {}", p.display());
            }
            return Ok(());
        }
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
                llm: llm::Llm::new(cfg.secrets.anthropic_api_key.clone(), cfg.models.use_claude, cfg.llm.clone()),
                tg: telegram::Tg::new(&cfg.secrets.telegram_bot_token, cfg.telegram.chat_id),
                fb: facebook::Fb::new(http.clone(), &cfg.facebook.graph_version, &cfg.facebook.page_id, &cfg.secrets.facebook_page_token),
                http,
                base_dir,
                cfg,
                gen_lock: tokio::sync::Mutex::new(()),
            });
            match cmd {
                Cmd::Check => check(&app).await,
                Cmd::LlmTest => {
                    for (name, line) in app.llm.test_all().await {
                        println!("{name:<12} {line}");
                    }
                    if app.cfg.models.use_claude && !app.cfg.secrets.anthropic_api_key.is_empty() {
                        println!("Claude       (dự phòng khi các nhà trên hết lượt)");
                    }
                    Ok(())
                }
                Cmd::Post { id, action } => {
                    let p = app.db.get_post(id)?.context("Không tìm thấy bài")?;
                    match action.as_str() {
                        "send" => {
                            pipeline::send_for_approval(&app, id, None).await?;
                            println!("Đã gửi bài #{id} qua Telegram để duyệt");
                        }
                        "publish" => {
                            pipeline::publish(&app, id).await?;
                            println!("Đã đăng bài #{id}");
                        }
                        "approve" => {
                            println!("{}", pipeline::approve(&app, id).await?);
                        }
                        "reimage" => {
                            let n = pipeline::reimage(&app, id).await?;
                            println!("Đã làm lại ảnh bài #{id}: {n} ảnh");
                        }
                        "reject" => {
                            if !(app.db.transition(id, "pending", "rejected")?
                                || app.db.transition(id, "draft", "rejected")?
                                || app.db.transition(id, "approved", "rejected")?)
                            {
                                anyhow::bail!("Bài #{id} đang ở trạng thái '{}', không bỏ được", p.status);
                            }
                            if let Some(m) = p.tg_msg_id {
                                app.tg.remove_buttons(m).await;
                            }
                            println!("Đã bỏ bài #{id}");
                        }
                        other => anyhow::bail!("Thao tác không hợp lệ: {other}"),
                    }
                    Ok(())
                }
                Cmd::Batch { count } => {
                    let n = pipeline::run_batch(&app, count).await?;
                    println!("Đã viết {n} bài");
                    Ok(())
                }
                Cmd::Plan => {
                    println!("Lịch hôm nay: {}", schedule::today_summary(&app.db, &app.cfg.page));
                    println!("Lượt tới:     {}", schedule::next_slot(&app.db, &app.cfg.page).unwrap_or("-".into()));
                    Ok(())
                }
                Cmd::Once => {
                    let r = pipeline::run_once(&app).await;
                    app.llm.release().await;
                    r
                }
                Cmd::DryRun => {
                    let res = pipeline::generate(&app).await;
                    app.llm.release().await;
                    let id = res?;
                    let p = app.db.get_post(id)?.context("không thấy bài")?;
                    println!("\n===== BÀI #{} · {} điểm =====\n{}\n", p.id, p.score, p.body);
                    for img in p.images() {
                        println!("Ảnh: {}", img.display());
                    }
                    Ok(())
                }
                _ => run(app).await,
            }
        }
    }
}

async fn check(app: &App) -> Result<()> {
    print!("AI ……… ");
    match app
        .llm
        .ask(claude::Ask { model: &app.cfg.models.writer, system: "Trả lời đúng 1 từ.", user: "Nói: OK".into(), effort: "low", schema: None, tools: None })
        .await
    {
        Ok(a) => println!("✅ {} trả lời: {}", a.provider, a.text.trim().chars().take(20).collect::<String>()),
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
    let missing = app.fb.missing_scopes().await;
    if !missing.is_empty() {
        println!("   ⚠️  Token thiếu quyền: {} — chưa đăng bài được", missing.join(", "));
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
    let today = schedule::today_summary(&app.db, &app.cfg.page);
    tracing::info!(
        "pagepilot chạy — lịch hôm nay: {} — chế độ {}",
        if today.is_empty() { "-".into() } else { today.clone() },
        if app.auto_mode() { "TỰ ĐỘNG" } else { "DUYỆT QUA TELEGRAM" }
    );
    let _ = app
        .tg
        .send_text(&format!("🚀 pagepilot đã chạy.\nLịch hôm nay: {}\nGõ /help để xem lệnh.", if today.is_empty() { "hết lượt" } else { &today }))
        .await;
    tokio::spawn(scheduler(app.clone()));
    bot_loop(app).await
}

/// Kiểm tra lịch mỗi 30 giây theo giờ thực (máy ngủ dậy vẫn đúng, không lệch như sleep dài)
async fn scheduler(app: Arc<App>) {
    if let Some(n) = schedule::next_slot(&app.db, &app.cfg.page) {
        tracing::info!("Lượt tiếp theo: {n}");
    }
    loop {
        match schedule::check_due(&app.db, &app.cfg.page) {
            Some(schedule::Due::Run(t)) => {
                tracing::info!("Đến lượt {t}");
                spawn_slot(app.clone());
                if let Some(n) = schedule::next_slot(&app.db, &app.cfg.page) {
                    tracing::info!("Lượt tiếp theo: {n}");
                }
            }
            Some(schedule::Due::Skip(t)) => tracing::warn!("Bỏ lượt {t} vì trễ quá 2 tiếng (máy ngủ hoặc tắt)"),
            None => {}
        }
        if schedule::batch_due(&app.db, &app.cfg.page) {
            tracing::info!("Đến giờ viết lô ({})", app.cfg.page.batch_time);
            spawn_batch(app.clone(), None);
        }
        tokio::time::sleep(Duration::from_secs(30)).await;
    }
}

/// Đến khung giờ đăng: đăng bài đầu hàng chờ (chế độ lô) hoặc viết + gửi duyệt (không theo lô)
fn spawn_slot(app: Arc<App>) {
    tokio::spawn(async move {
        if let Err(e) = pipeline::publish_next(&app).await {
            tracing::error!("Lỗi lượt đăng: {e:#}");
            let _ = app.tg.send_text(&format!("❌ Lỗi lượt đăng: {e:#}")).await;
        }
    });
}

fn spawn_batch(app: Arc<App>, count: Option<usize>) {
    tokio::spawn(async move {
        if let Err(e) = pipeline::run_batch(&app, count).await {
            tracing::error!("Lỗi viết lô: {e:#}");
            let _ = app.tg.send_text(&format!("❌ Lỗi viết lô: {e:#}")).await;
        }
    });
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
                app.tg.answer_callback(cb_id, if app.cfg.page.batch_mode { "Đã duyệt" } else { "Đang đăng…" }).await;
                pipeline::approve(app, id).await?;
            }
            "now" => {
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
        "/batch" => {
            let n: Option<usize> = text.split_whitespace().nth(1).and_then(|x| x.parse().ok());
            app.tg.send_text("⏳ Bắt đầu viết lô…").await?;
            spawn_batch(app.clone(), n);
        }
        "/queue" => {
            let q = app.db.queue();
            let slots = schedule::upcoming(&app.db, &app.cfg.page);
            let lines: Vec<String> = slots
                .iter()
                .enumerate()
                .take(q.len().max(3))
                .map(|(i, (d, t))| match q.get(i) {
                    Some((id, title)) => format!("{t} {d} → #{id} {}", sources::truncate(title, 60)),
                    None => format!("{t} {d} → (trống)"),
                })
                .collect();
            app.tg.send_text(&format!("🗓 Hàng chờ đăng:\n{}", lines.join("\n"))).await?;
        }
        "/status" => {
            let (published, pending, today) = app.db.stats();
            let next = schedule::next_slot(&app.db, &app.cfg.page).unwrap_or("-".into());
            let today_plan = schedule::today_summary(&app.db, &app.cfg.page);
            app.tg
                .send_text(&format!(
                    "📊 Đã đăng: {published} (hôm nay {today})\n⏳ Chờ duyệt: {pending}\n📥 Trong hàng chờ: {}\n🗓 Lịch hôm nay: {today_plan}\n🕒 Lượt tới: {next}\n⚙️ Chế độ: {}{}",
                    app.db.queue().len(),
                    if app.auto_mode() { "tự động" } else { "duyệt tay" },
                    if app.cfg.page.batch_mode { format!(" · viết lô lúc {}", app.cfg.page.batch_time) } else { String::new() }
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
                    "Lệnh:\n/now – tạo 1 bài ngay\n/batch – viết lô ngay (vd /batch 3)\n/queue – xem hàng chờ đăng\n/status – thống kê\n/auto_on – tự duyệt bài đủ điểm\n/auto_off – quay lại duyệt tay\n\n\
                     Với mỗi bài: ✅ Duyệt (đăng theo lịch) / 🚀 Đăng ngay / 🔁 Viết lại / ❌ Bỏ, hoặc reply tin nhắn bài viết để yêu cầu sửa cụ thể.",
                )
                .await?;
        }
        _ => {}
    }
    Ok(())
}
