//! Chạy liên tục: lịch đăng + viết lô + bot Telegram. Dùng chung cho CLI và app desktop.
use crate::pipeline::{self, App};
use crate::{schedule, sources};
use anyhow::Result;
use serde_json::Value;
use std::sync::Arc;
use std::time::Duration;

// ---------------- chạy liên tục ----------------

pub async fn run(app: Arc<App>) -> Result<()> {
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
    if app.cfg.assistant.enabled {
        tokio::spawn(crate::assistant::run(app.clone()));
    }
    if app.cfg.radar.enabled && !app.cfg.radar.items.is_empty() {
        tokio::spawn(crate::radar::run(app.clone()));
    }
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
        // bạn lấy token Facebook mới trong Cài đặt → dùng ngay, không cần chạy lại
        if let Ok(c) = crate::config::Config::load(&app.cfg_path) {
            if !c.secrets.facebook_page_token.is_empty() && app.fb.set_creds(&c.facebook.page_id, &c.secrets.facebook_page_token) {
                tracing::info!("Đã nhận token Facebook mới từ Cài đặt");
            }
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
            "esc_ok" => {
                app.tg.answer_callback(cb_id, "Đang gửi…").await;
                let m = crate::assistant::answer_escalation(app, id, None).await?;
                if let Some(mid) = cb["message"]["message_id"].as_i64() {
                    app.tg.remove_buttons(mid).await;
                }
                app.tg.send_text(&format!("✅ {m}")).await?;
            }
            "esc_no" => {
                app.tg.answer_callback(cb_id, "Đã bỏ qua").await;
                app.db.set_interaction(id, "ignored", None);
                if let Some(mid) = cb["message"]["message_id"].as_i64() {
                    app.tg.remove_buttons(mid).await;
                }
            }
            "rw" => {
                app.tg.answer_callback(cb_id, "Đang viết bài…").await;
                let (label, url, title) = app.db.radar_hit(id).ok_or_else(|| anyhow::anyhow!("Không tìm thấy tin radar #{id}"))?;
                app.tg.send_text(&format!("✍️ Đang viết bài từ: {title}")).await?;
                let res = pipeline::generate_from_url(app, &url, &title, &label).await;
                app.llm.release().await;
                let pid = res?;
                let score = app.db.get_post(pid)?.map(|p| p.score).unwrap_or(0);
                if score < app.cfg.page.min_score {
                    app.db.set_status(pid, "low")?;
                    app.tg.send_text(&format!("🔁 Bài #{pid} viết lại {} vòng vẫn chỉ {score} điểm ({}), chưa đạt {} nên không gửi duyệt. Xem trong app nếu muốn.", app.cfg.page.max_rounds, app.db.score_log(pid), app.cfg.page.min_score)).await?;
                } else {
                    pipeline::deliver(app, pid).await?;
                }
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

    // Reply vào tin "Cần bạn trả lời" = câu trả lời gửi cho khách
    if let Some(reply_id) = msg["reply_to_message"]["message_id"].as_i64() {
        if let Some(iid) = app.db.interaction_by_tg(reply_id) {
            let m = crate::assistant::answer_escalation(app, iid, Some(text)).await?;
            app.tg.send_text(&format!("✅ {m}")).await?;
            return Ok(());
        }
    }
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
