//! Radar: theo dõi nguồn công khai bạn quan tâm (RSS, trang web, GitHub) → báo Telegram, có nút "Viết bài từ tin này".
//! Lần đầu thêm 1 nguồn chỉ ghi nhận hiện trạng (không báo dồn), từ lần sau mới báo cái mới.
use crate::claude::Ask;
use crate::config::RadarItem;
use crate::pipeline::App;
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::hash::{Hash, Hasher};

/// Một thứ mới phát hiện
pub struct Hit {
    pub title: String,
    pub url: String,
    pub summary: String,
}

fn kind_of(item: &RadarItem) -> String {
    if item.kind != "auto" && !item.kind.is_empty() {
        return item.kind.clone();
    }
    let u = item.url.to_lowercase();
    if u.contains("github.com/") {
        "github".into()
    } else if u.ends_with(".xml") || u.ends_with(".rss") || u.contains("/feed") || u.contains("/rss") || u.contains("atom") {
        "rss".into()
    } else {
        "web".into()
    }
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Macintosh) Chrome/131 pagepilot-radar")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .unwrap()
}

async fn check_rss(app: &App, item: &RadarItem, first: bool) -> Result<Vec<Hit>> {
    let bytes = http().get(&item.url).send().await?.bytes().await?;
    let feed = feed_rs::parser::parse(&bytes[..]).map_err(|e| anyhow!("RSS không đọc được: {e}"))?;
    let mut hits = vec![];
    for e in feed.entries.into_iter().take(15) {
        let Some(link) = e.links.first().map(|l| l.href.clone()) else { continue };
        let key = format!("{}|{link}", item.url);
        if app.db.seen_id("radar", &key) {
            continue;
        }
        app.db.mark_id("radar", &key);
        if first {
            continue;
        }
        let summary = e.summary.map(|s| crate::sources::strip_html(&s.content)).unwrap_or_default();
        hits.push(Hit { title: e.title.map(|t| t.content).unwrap_or_default(), url: link, summary: crate::sources::truncate(&summary, 300) });
    }
    Ok(hits)
}

async fn check_github(app: &App, item: &RadarItem, first: bool) -> Result<Vec<Hit>> {
    let u = reqwest::Url::parse(&item.url)?;
    let parts: Vec<&str> = u.path().trim_matches('/').split('/').filter(|p| !p.is_empty()).collect();
    let client = http();
    let token = app.cfg.secrets.github_token.clone();
    let get = |url: String| {
        let mut rb = client.get(url).header("Accept", "application/vnd.github+json");
        if !token.is_empty() {
            rb = rb.bearer_auth(&token);
        }
        rb
    };
    let mut hits = vec![];
    match parts.as_slice() {
        // repo → bản phát hành mới
        [owner, repo, ..] => {
            let v: Value = get(format!("https://api.github.com/repos/{owner}/{repo}/releases?per_page=5")).send().await?.json().await?;
            for r in v.as_array().cloned().unwrap_or_default() {
                let tag = r["tag_name"].as_str().unwrap_or("").to_string();
                let key = format!("{owner}/{repo}@{tag}");
                if tag.is_empty() || app.db.seen_id("radar", &key) {
                    continue;
                }
                app.db.mark_id("radar", &key);
                if first {
                    continue;
                }
                let body = r["body"].as_str().unwrap_or("");
                hits.push(Hit {
                    title: format!("{owner}/{repo} ra bản {tag}{}", r["name"].as_str().filter(|n| !n.is_empty()).map(|n| format!(" — {n}")).unwrap_or_default()),
                    url: r["html_url"].as_str().unwrap_or(&item.url).to_string(),
                    summary: crate::sources::truncate(&crate::sources::strip_html(body), 400),
                });
            }
        }
        // người dùng / tổ chức → repo mới
        [owner] => {
            let v: Value = get(format!("https://api.github.com/users/{owner}/repos?sort=created&direction=desc&per_page=10")).send().await?.json().await?;
            for r in v.as_array().cloned().unwrap_or_default() {
                let name = r["full_name"].as_str().unwrap_or("").to_string();
                if name.is_empty() || app.db.seen_id("radar", &name) {
                    continue;
                }
                app.db.mark_id("radar", &name);
                if first {
                    continue;
                }
                hits.push(Hit {
                    title: format!("{owner} vừa tạo repo {name}"),
                    url: r["html_url"].as_str().unwrap_or("").to_string(),
                    summary: r["description"].as_str().unwrap_or("").to_string(),
                });
            }
        }
        _ => return Err(anyhow!("Link GitHub không hợp lệ")),
    }
    Ok(hits)
}

async fn check_web(app: &App, item: &RadarItem, first: bool) -> Result<Vec<Hit>> {
    let page = crate::media::fetch_source(&item.url).await?;
    let text = page.text.trim().to_string();
    if text.chars().count() < 50 {
        return Err(anyhow!("Trang không có nội dung đọc được"));
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    let hash = h.finish().to_string();
    let key_hash = format!("radar_hash:{}", item.url);
    let key_text = format!("radar_text:{}", item.url);
    let old_hash = app.db.get_setting(&key_hash);
    let old_text = app.db.get_setting(&key_text).unwrap_or_default();
    let _ = app.db.set_setting(&key_hash, &hash);
    let _ = app.db.set_setting(&key_text, &text);
    if first || old_hash.is_none() || old_hash.as_deref() == Some(hash.as_str()) {
        return Ok(vec![]);
    }
    let summary = if app.cfg.radar.summarize {
        let user = format!("BẢN CŨ:\n{}\n\nBẢN MỚI:\n{}", crate::sources::truncate(&old_text, 3500), crate::sources::truncate(&text, 3500));
        let sys = "So sánh 2 phiên bản nội dung một trang web. Nêu ngắn gọn bằng tiếng Việt (tối đa 3 gạch đầu dòng) điều gì MỚI hoặc THAY ĐỔI đáng chú ý (giá, sản phẩm, tính năng, bài viết mới). Thay đổi vặt (ngày giờ, quảng cáo) thì trả lời đúng một chữ: KHÔNG.";
        match app.llm.ask(Ask { model: &app.cfg.models.picker, system: sys, user, effort: "low", schema: None, tools: None }).await {
            Ok(a) if a.text.trim().eq_ignore_ascii_case("không") || a.text.trim().eq_ignore_ascii_case("KHÔNG.") => return Ok(vec![]),
            Ok(a) => a.text.trim().to_string(),
            Err(_) => "Nội dung trang đã thay đổi.".into(),
        }
    } else {
        "Nội dung trang đã thay đổi.".into()
    };
    Ok(vec![Hit { title: if page.title.trim().is_empty() { item.label.clone() } else { page.title.trim().to_string() }, url: item.url.clone(), summary }])
}

/// Kiểm tra mọi nguồn 1 lượt, báo Telegram, trả về số mục mới
pub async fn tick(app: &App) -> Result<usize> {
    let mut total = 0;
    for item in &app.cfg.radar.items {
        if item.url.trim().is_empty() {
            continue;
        }
        let init_key = format!("radar_init:{}", item.url);
        let first = app.db.get_setting(&init_key).is_none();
        let res = match kind_of(item).as_str() {
            "rss" => check_rss(app, item, first).await,
            "github" => check_github(app, item, first).await,
            _ => check_web(app, item, first).await,
        };
        match res {
            Ok(hits) => {
                if first {
                    let _ = app.db.set_setting(&init_key, "1");
                    tracing::info!("Radar: bắt đầu theo dõi {}", item.label);
                }
                for h in hits {
                    total += 1;
                    let id = app.db.add_radar_hit(&item.label, &h.url, &h.title, &h.summary);
                    let msg = format!("📡 {} — {}\n\n{}\n\n{}", item.label, h.title, if h.summary.is_empty() { "" } else { &h.summary }, h.url);
                    let _ = app
                        .tg
                        .send_with_buttons(&msg, json!([[{"text": "📝 Viết bài từ tin này", "callback_data": format!("rw:{id}")}]]))
                        .await;
                }
            }
            Err(e) => tracing::warn!("Radar {}: {e:#}", item.label),
        }
    }
    Ok(total)
}

pub async fn run(app: std::sync::Arc<App>) {
    let mins = app.cfg.radar.interval_minutes.max(5);
    tracing::info!("Radar: bật, theo dõi {} nguồn, mỗi {mins} phút", app.cfg.radar.items.len());
    loop {
        match tick(&app).await {
            Ok(n) if n > 0 => tracing::info!("Radar: {n} mục mới"),
            Ok(_) => {}
            Err(e) => tracing::warn!("Radar lỗi: {e:#}"),
        }
        tokio::time::sleep(std::time::Duration::from_secs(mins * 60)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kind() {
        let it = |u: &str| RadarItem { label: "x".into(), url: u.into(), kind: "auto".into() };
        assert_eq!(kind_of(&it("https://github.com/opendatalab/MinerU")), "github");
        assert_eq!(kind_of(&it("https://the-decoder.com/feed/")), "rss");
        assert_eq!(kind_of(&it("https://competitor.vn/bang-gia")), "web");
    }
}
