// PagePilot desktop (Tauri) — chạy được trên macOS và Windows.
// Giao diện HTML trong ../ui gọi các lệnh dưới đây; lõi là thư viện `pagepilot` (dùng chung với bản dòng lệnh).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use base64::Engine;
use pagepilot::config::Config;
use pagepilot::pipeline::App;
use pagepilot::{assistant, daemon, facebook, image, pipeline, radar, schedule, sources, telegram};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{Manager, RunEvent, State, WindowEvent};

// ---------------- Nhật ký (tracing → bộ nhớ, giao diện đọc dần) ----------------

#[derive(Default)]
struct LogState {
    lines: VecDeque<String>,
    total: u64,
}

#[derive(Clone, Default)]
struct LogSink(Arc<Mutex<LogState>>);

impl LogSink {
    fn push(&self, line: &str) {
        let mut st = self.0.lock().unwrap();
        st.lines.push_back(line.trim_end().to_string());
        st.total += 1;
        while st.lines.len() > 3000 {
            st.lines.pop_front();
        }
    }
    fn note(&self, msg: &str) {
        self.push(&format!("[{}] {msg}", chrono::Local::now().format("%H:%M")));
    }
}

impl std::io::Write for LogSink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        for line in String::from_utf8_lossy(buf).lines() {
            if !line.trim().is_empty() {
                self.push(line);
            }
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogSink {
    type Writer = LogSink;
    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

// ---------------- Trạng thái app ----------------

struct St {
    data_dir: PathBuf,
    logs: LogSink,
    daemon: Mutex<Option<tauri::async_runtime::JoinHandle<()>>>,
    busy: Mutex<Option<(String, tauri::async_runtime::JoinHandle<()>)>>,
}

impl St {
    fn cfg_path(&self) -> PathBuf {
        self.data_dir.join("config.toml")
    }
    fn ui_path(&self) -> PathBuf {
        self.data_dir.join("ui.json")
    }
    fn app(&self) -> Result<App, String> {
        Config::load_or_default(&self.cfg_path()).map_err(err)?;
        pagepilot::open_app(&self.cfg_path()).map_err(err)
    }
    fn ui(&self) -> Value {
        std::fs::read_to_string(self.ui_path()).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({}))
    }
    fn set_ui(&self, patch: Value) {
        let mut ui = self.ui();
        if let (Some(o), Some(p)) = (ui.as_object_mut(), patch.as_object()) {
            for (k, v) in p {
                o.insert(k.clone(), v.clone());
            }
        }
        let _ = std::fs::write(self.ui_path(), serde_json::to_string_pretty(&ui).unwrap_or_default());
    }
    fn running(&self) -> bool {
        self.daemon.lock().unwrap().as_ref().is_some_and(|h| !h.inner().is_finished())
    }
}

fn err(e: impl std::fmt::Display) -> String {
    format!("{e:#}")
}

fn data_url(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let mime = if path.extension().is_some_and(|e| e == "png") { "image/png" } else { "image/jpeg" };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

/// Chạy 1 tác vụ dài (mỗi lúc 1 tác vụ, huỷ được), trả kết quả JSON
async fn job<F>(st: &St, label: &str, fut: F) -> Result<Value, String>
where
    F: std::future::Future<Output = Result<Value, String>> + Send + 'static,
{
    if st.busy.lock().unwrap().as_ref().is_some_and(|(_, h)| !h.inner().is_finished()) {
        return Err("Đang chạy một tác vụ khác, chờ xong đã.".into());
    }
    st.logs.note(&format!("Bắt đầu: {label}"));
    let (tx, rx) = tokio::sync::oneshot::channel();
    let handle = tauri::async_runtime::spawn(async move {
        let _ = tx.send(fut.await);
    });
    *st.busy.lock().unwrap() = Some((label.to_string(), handle));
    let res = rx.await.unwrap_or_else(|_| Err("Đã huỷ".into()));
    *st.busy.lock().unwrap() = None;
    match &res {
        Ok(_) => st.logs.note(&format!("Xong: {label}")),
        Err(e) => st.logs.note(&format!("Lỗi {label}: {e}")),
    }
    res
}

// ---------------- Lệnh cho giao diện ----------------

#[tauri::command]
fn get_settings(st: State<St>) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    // PAGEPILOT_SCREEN=posts|settings|log|preview: mở thẳng màn hình đó (tiện kiểm thử)
    Ok(json!({"config": cfg, "ui": st.ui(), "data_dir": st.data_dir, "start": std::env::var("PAGEPILOT_SCREEN").ok()}))
}

#[tauri::command]
fn save_settings(st: State<St>, config: Value) -> Result<(), String> {
    let cfg: Config = serde_json::from_value(config).map_err(|e| format!("Cài đặt sai: {e}"))?;
    // "Tự duyệt bài đủ điểm" đổi trong app → ghi đè luôn lựa chọn /auto_on, /auto_off cũ từ Telegram (có hiệu lực ngay)
    if let Ok(old) = Config::load_or_default(&st.cfg_path()) {
        if old.page.auto_publish != cfg.page.auto_publish {
            if let Ok(app) = st.app() {
                let _ = app.db.set_setting("auto", if cfg.page.auto_publish { "1" } else { "0" });
            }
        }
    }
    cfg.save(&st.cfg_path()).map_err(err)
}

#[tauri::command]
fn save_examples(st: State<St>, text: String) -> Result<(), String> {
    let mut cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    let file = st.data_dir.join("style_examples.md");
    if text.trim().is_empty() {
        let _ = std::fs::remove_file(&file);
        cfg.page.examples_file = None;
    } else {
        std::fs::write(&file, text).map_err(err)?;
        cfg.page.examples_file = Some("style_examples.md".into());
    }
    cfg.save(&st.cfg_path()).map_err(err)
}

#[tauri::command]
fn get_examples(st: State<St>) -> String {
    std::fs::read_to_string(st.data_dir.join("style_examples.md")).unwrap_or_default()
}

#[tauri::command]
fn set_logo(st: State<St>, path: String) -> Result<String, String> {
    let src = PathBuf::from(path);
    let ext = if src.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) { "png" } else { "jpg" };
    let dest = st.data_dir.join(format!("logo.{ext}"));
    std::fs::copy(&src, &dest).map_err(err)?;
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
fn status(st: State<St>) -> Result<Value, String> {
    let app = st.app()?;
    let (published, pending, today) = app.db.stats();
    let queue = app.db.queue();
    let upcoming: Vec<Value> = schedule::upcoming(&app.db, &app.cfg.page)
        .into_iter()
        .enumerate()
        .take(8)
        .map(|(i, (day, time))| {
            let q = queue.get(i);
            json!({"day": day, "time": time, "post_id": q.map(|x| x.0), "title": q.map(|x| x.1.clone())})
        })
        .collect();
    let busy = st.busy.lock().unwrap().as_ref().filter(|(_, h)| !h.inner().is_finished()).map(|(l, _)| l.clone());
    Ok(json!({
        "running": st.running(),
        "busy": busy,
        "stats": {"published": published, "pending": pending, "today": today, "queue": queue.len()},
        "plan_today": schedule::today_summary(&app.db, &app.cfg.page),
        "upcoming": upcoming,
        "ui": st.ui(),
    }))
}

#[tauri::command]
fn posts(st: State<St>, filter: String) -> Result<Value, String> {
    let app = st.app()?;
    let rows = app.db.list_posts(200).map_err(err)?;
    let keep = |s: &str| match filter.as_str() {
        "unpublished" => matches!(s, "draft" | "pending" | "approved" | "low"),
        "published" => s == "published",
        _ => true,
    };
    Ok(Value::Array(rows.into_iter().filter(|r| keep(r["status"].as_str().unwrap_or(""))).collect()))
}

#[tauri::command]
fn post_detail(st: State<St>, id: i64) -> Result<Value, String> {
    let app = st.app()?;
    let p = app.db.get_post(id).map_err(err)?.ok_or("Không tìm thấy bài")?;
    let mut v = app.db.post_json(id).map_err(err)?;
    v["images"] = Value::Array(p.images().iter().filter_map(|x| data_url(x)).map(Value::String).collect());
    v["image_paths"] = Value::Array(p.images().iter().map(|x| Value::String(x.to_string_lossy().to_string())).collect());
    let slot = schedule::upcoming(&app.db, &app.cfg.page)
        .into_iter()
        .zip(app.db.queue())
        .find(|(_, (qid, _))| *qid == id)
        .map(|((d, t), _)| format!("{t} {d}"));
    v["slot"] = json!(slot);
    Ok(v)
}

#[tauri::command]
async fn post_action(st: State<'_, St>, id: i64, action: String) -> Result<Value, String> {
    let app = st.app()?;
    let label = match action.as_str() {
        "approve" => "Duyệt",
        "publish" => "Đăng",
        "send" => "Gửi duyệt",
        "reimage" => "Làm lại ảnh",
        "reject" => "Bỏ bài",
        _ => return Err("Thao tác không hợp lệ".into()),
    };
    job(&st, &format!("{label} bài #{id}"), async move {
        let msg = match action.as_str() {
            "approve" => pipeline::approve(&app, id).await.map_err(err)?,
            "publish" => {
                pipeline::publish(&app, id).await.map_err(err)?;
                format!("Đã đăng bài #{id}")
            }
            "send" => {
                pipeline::send_for_approval(&app, id, None).await.map_err(err)?;
                format!("Đã gửi bài #{id} qua Telegram")
            }
            "reimage" => format!("Đã làm lại ảnh: {} ảnh", pipeline::reimage(&app, id).await.map_err(err)?),
            _ => {
                let ok = app.db.transition(id, "pending", "rejected").map_err(err)?
                    || app.db.transition(id, "draft", "rejected").map_err(err)?
                    || app.db.transition(id, "approved", "rejected").map_err(err)?
                    || app.db.transition(id, "low", "rejected").map_err(err)?;
                if !ok {
                    return Err("Bài này không bỏ được".into());
                }
                format!("Đã bỏ bài #{id}")
            }
        };
        Ok(json!(msg))
    })
    .await
}

#[tauri::command]
async fn dry_run(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Tạo bài thử", async move {
        let r = pipeline::generate(&app).await;
        app.llm.release().await;
        Ok(json!(r.map_err(err)?))
    })
    .await
}

#[tauri::command]
async fn create_and_send(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Tạo & gửi duyệt", async move {
        pipeline::run_once(&app).await.map_err(err)?;
        Ok(json!(true))
    })
    .await
}

#[tauri::command]
async fn run_batch(st: State<'_, St>, count: Option<usize>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Viết lô", async move { Ok(json!(pipeline::run_batch(&app, count).await.map_err(err)?)) }).await
}

#[tauri::command]
async fn check(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Kiểm tra kết nối", async move {
        let rows = pagepilot::check(&app).await;
        Ok(Value::Array(rows.into_iter().map(|(n, ok, d)| json!({"name": n, "ok": ok, "detail": d})).collect()))
    })
    .await
}

#[tauri::command]
async fn llm_test(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Kiểm tra AI", async move {
        let mut rows: Vec<Value> = app.llm.test_all().await.into_iter().map(|(n, l)| json!({"name": n, "detail": l})).collect();
        if app.cfg.models.use_claude && !app.cfg.secrets.anthropic_api_key.is_empty() {
            rows.push(json!({"name": "Claude", "detail": "dự phòng khi các nhà trên hết lượt"}));
        }
        app.llm.release().await;
        Ok(Value::Array(rows))
    })
    .await
}

#[tauri::command]
fn preview_image(st: State<St>) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    let out = st.data_dir.join("data").join("preview.png");
    let _ = std::fs::create_dir_all(out.parent().unwrap());
    let svg = image::build_svg(&cfg.image, &cfg.page.name, "Repo mới giúp bạn tự động hoá Excel bằng AI", "Miễn phí, mã nguồn mở, cài trong 5 phút", "github.com");
    image::render(&svg, &out).map_err(err)?;
    Ok(json!(data_url(&out)))
}

#[tauri::command]
async fn tg_chat_id(st: State<'_, St>) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    job(&st, "Lấy chat_id", async move {
        let tg = telegram::Tg::new(&cfg.secrets.telegram_bot_token, 0);
        tg.get_me().await.map_err(|_| "Token bot Telegram sai".to_string())?;
        let (id, name) = tokio::time::timeout(std::time::Duration::from_secs(180), tg.wait_chat_id())
            .await
            .map_err(|_| "Hết 3 phút mà chưa thấy tin nhắn /start".to_string())?
            .map_err(err)?;
        Ok(json!({"id": id, "name": name}))
    })
    .await
}

#[tauri::command]
async fn fb_pages(st: State<'_, St>, app_id: String, app_secret: String, user_token: String) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    let res = job(&st, "Lấy danh sách page", async move {
        let http = reqwest_client();
        Ok(Value::Array(facebook::list_pages(&http, &cfg.facebook.graph_version, &app_id, &app_secret, &user_token).await.map_err(err)?))
    })
    .await?;
    st.set_ui(json!({"fb_pages": res}));
    Ok(res)
}

#[tauri::command]
async fn fb_page_info(st: State<'_, St>) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    if cfg.facebook.page_id.is_empty() || cfg.secrets.facebook_page_token.is_empty() {
        return Ok(json!(null));
    }
    let fb = facebook::Fb::new(reqwest_client(), &cfg.facebook.graph_version, &cfg.facebook.page_id, &cfg.secrets.facebook_page_token);
    let v = match fb.page_info().await {
        Ok(info) => json!({"name": info["name"], "followers": info["followers"], "picture": info["picture"], "issue": null}),
        Err(e) => {
            let missing = fb.missing_scopes().await;
            let msg = if missing.is_empty() { err(e) } else { format!("Token thiếu quyền: {}. Tạo lại user token đủ quyền rồi bấm \"Lấy danh sách page\".", missing.join(", ")) };
            json!({"issue": msg})
        }
    };
    st.set_ui(json!({"fb": v}));
    Ok(v)
}

fn reqwest_client() -> pagepilot::pipeline::Http {
    pagepilot::pipeline::Http::builder().user_agent("pagepilot/0.2").timeout(std::time::Duration::from_secs(60)).build().unwrap()
}

#[tauri::command]
async fn source_preview(st: State<'_, St>, limit: usize) -> Result<Value, String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    let all = sources::collect(&reqwest_client(), &cfg.sources, &cfg.secrets.github_token).await;
    Ok(Value::Array(all.into_iter().take(limit).map(|c| json!({"source": c.source, "title": c.title, "url": c.url, "summary": c.summary})).collect()))
}

// ---------------- Chăm khách ----------------

#[tauri::command]
async fn assistant_data(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    let mut v = assistant::summary_json(&app);
    // quyền token còn thiếu cho phần chăm khách
    if !app.cfg.facebook.page_id.is_empty() && !app.cfg.secrets.facebook_page_token.is_empty() {
        let mut need: Vec<&str> = vec![];
        need.extend(assistant::SCOPES_MESSAGES);
        need.extend(assistant::SCOPES_COMMENTS);
        v["missing"] = json!(app.fb.missing_of(&need).await);
    }
    Ok(v)
}

#[tauri::command]
fn save_knowledge(st: State<St>, text: String) -> Result<(), String> {
    let cfg = Config::load_or_default(&st.cfg_path()).map_err(err)?;
    std::fs::write(st.data_dir.join(&cfg.assistant.knowledge_file), text).map_err(err)
}

#[tauri::command]
async fn assistant_test(st: State<'_, St>, question: String, kind: String, post_id: Option<i64>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Thử trợ lý", async move {
        let ctx = match post_id.and_then(|id| app.db.post_material(id)) {
            Some((body, notes, sources)) if kind == "comment" => assistant::context_from(&body, Some((notes, sources))),
            _ if kind == "comment" => "BÀI ĐĂNG CỦA PAGE:\n(không có)".to_string(),
            _ => "LỊCH SỬ TIN NHẮN GẦN ĐÂY:\n(chưa có)".to_string(),
        };
        let d = assistant::decide(&app, &kind, &ctx, &question).await.map_err(err)?;
        Ok(serde_json::to_value(d).unwrap_or_default())
    })
    .await
}

#[tauri::command]
async fn answer_interaction(st: State<'_, St>, id: i64, text: Option<String>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Trả lời khách", async move { Ok(json!(assistant::answer_escalation(&app, id, text.as_deref()).await.map_err(err)?)) }).await
}

// ---------------- Radar ----------------

#[tauri::command]
fn radar_data(st: State<St>) -> Result<Value, String> {
    let app = st.app()?;
    Ok(json!({"hits": app.db.list_radar_hits(80)}))
}

#[tauri::command]
async fn radar_check(st: State<'_, St>) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Quét radar", async move { Ok(json!(radar::tick(&app).await.map_err(err)?)) }).await
}

#[tauri::command]
async fn radar_write(st: State<'_, St>, id: i64) -> Result<Value, String> {
    let app = st.app()?;
    job(&st, "Viết bài từ radar", async move {
        let (label, url, title) = app.db.radar_hit(id).ok_or("Không tìm thấy tin")?;
        let r = pipeline::generate_from_url(&app, &url, &title, &label).await;
        app.llm.release().await;
        Ok(json!(r.map_err(err)?))
    })
    .await
}

#[tauri::command]
fn start_daemon(st: State<St>) -> Result<(), String> {
    if st.running() {
        return Ok(());
    }
    let app = Arc::new(st.app()?);
    if !app.llm.available() {
        return Err("Chưa có AI để viết bài (thêm key Gemini/Groq, bật LM Studio, hoặc Claude)".into());
    }
    let logs = st.logs.clone();
    let h = tauri::async_runtime::spawn(async move {
        if let Err(e) = daemon::run(app).await {
            logs.note(&format!("Dừng vì lỗi: {e:#}"));
        }
    });
    *st.daemon.lock().unwrap() = Some(h);
    st.logs.note("Bắt đầu chạy");
    st.set_ui(json!({"was_running": true}));
    Ok(())
}

#[tauri::command]
fn stop_daemon(st: State<St>) {
    if let Some(h) = st.daemon.lock().unwrap().take() {
        h.abort();
        st.logs.note("Đã dừng");
    }
    st.set_ui(json!({"was_running": false}));
}

#[tauri::command]
fn cancel_task(st: State<St>) {
    if let Some((label, h)) = st.busy.lock().unwrap().take() {
        h.abort();
        st.logs.note(&format!("Đã huỷ: {label}"));
    }
}

#[tauri::command]
fn logs(st: State<St>, since: u64) -> Value {
    let s = st.logs.0.lock().unwrap();
    let first = s.total - s.lines.len() as u64;
    let from = since.max(first);
    let lines: Vec<&String> = s.lines.iter().skip((from - first) as usize).collect();
    json!({"lines": lines, "next": s.total})
}

#[tauri::command]
fn clear_logs(st: State<St>) {
    st.logs.0.lock().unwrap().lines.clear();
}

// ---------------- Khởi động ----------------

fn main() {
    let data_dir = pagepilot::default_data_dir();
    let _ = std::fs::create_dir_all(data_dir.join("data"));
    let log_sink = LogSink::default();
    tracing_subscriber::fmt()
        .with_ansi(false)
        .with_target(false)
        .with_writer(log_sink.clone())
        .with_env_filter(tracing_subscriber::EnvFilter::new("pagepilot=info"))
        .init();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        // tự cập nhật: tải bản mới từ repo pagepilot-releases (có chữ ký), cài rồi mở lại
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .manage(St { data_dir: data_dir.clone(), logs: log_sink.clone(), daemon: Mutex::new(None), busy: Mutex::new(None) })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            save_settings,
            save_examples,
            get_examples,
            set_logo,
            status,
            posts,
            post_detail,
            post_action,
            dry_run,
            create_and_send,
            run_batch,
            check,
            llm_test,
            preview_image,
            tg_chat_id,
            fb_pages,
            fb_page_info,
            source_preview,
            start_daemon,
            stop_daemon,
            cancel_task,
            logs,
            clear_logs,
            assistant_data,
            save_knowledge,
            assistant_test,
            answer_interaction,
            radar_data,
            radar_check,
            radar_write
        ])
        .setup(|app| {
            // Biểu tượng trên thanh menu (macOS) / khay hệ thống (Windows)
            let open = MenuItem::with_id(app, "open", "Mở PagePilot", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Thoát PagePilot", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("PagePilot")
                .menu(&menu)
                .on_menu_event(|app, ev| match ev.id.as_ref() {
                    "open" => show_main(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
            // Tự chạy lại nếu lần trước đang chạy
            let st = app.state::<St>();
            if st.ui()["was_running"].as_bool().unwrap_or(false) {
                let _ = start_daemon(st);
            }
            Ok(())
        })
        .on_window_event(|w, ev| {
            // Đóng cửa sổ = ẩn, app vẫn chạy nền (lịch đăng, bot Telegram)
            if let WindowEvent::CloseRequested { api, .. } = ev {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("không khởi động được PagePilot");

    app.run(|handle, ev| {
        #[cfg(target_os = "macos")]
        if let RunEvent::Reopen { .. } = ev {
            show_main(handle);
        }
        let _ = (handle, &ev);
    });
}

fn show_main(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
