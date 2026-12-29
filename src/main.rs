use pagepilot::{config, daemon, facebook, image, media, pipeline, schedule, sources, telegram};

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use pipeline::App;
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
    /// Thử AI trả lời 1 bình luận dưới 1 bài của app (không gửi gì lên Facebook)
    ReplyTest {
        #[arg(long)]
        post: i64,
        #[arg(long)]
        text: String,
    },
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
            let app = Arc::new(pagepilot::open_app(&cli.config)?);
            match cmd {
                Cmd::Check => check(&app).await,
                Cmd::ReplyTest { post, text } => {
                    let (body, notes, sources) = app.db.post_material(post).context("Không tìm thấy bài")?;
                    let ctx = pagepilot::assistant::context_from(&body, Some((notes, sources)));
                    let d = pagepilot::assistant::decide(&app, "comment", &ctx, &text).await?;
                    println!("{}", serde_json::to_string_pretty(&d)?);
                    Ok(())
                }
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
                _ => daemon::run(app).await,
            }
        }
    }
}

async fn check(app: &App) -> Result<()> {
    for (name, ok, detail) in pagepilot::check(app).await {
        println!("{} {name:<9} {detail}", if ok { "✅" } else { "❌" });
    }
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

