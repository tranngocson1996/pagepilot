//! Đọc bài nguồn (chữ + ảnh thật), tải ảnh, đóng watermark kiểu
//! "@tenpage" góc trái dưới + "Fb Tên Page" góc phải dưới + chữ mờ phủ khắp ảnh.
use crate::config::ImageCfg;
use anyhow::{anyhow, Result};
use base64::Engine;
use image::GenericImageView;
use reqwest::Url;
use resvg::{tiny_skia, usvg};
use scraper::{Html, Selector};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

const UA: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_0) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36";

#[derive(Debug, Default, Clone)]
pub struct SourcePage {
    pub url: String,
    pub title: String,
    pub site: String,
    pub text: String,
    pub images: Vec<String>,
}

fn http() -> reqwest::Client {
    reqwest::Client::builder()
        .user_agent(UA)
        .timeout(Duration::from_secs(25))
        .build()
        .unwrap()
}

fn sel(s: &str) -> Selector {
    Selector::parse(s).unwrap()
}

fn meta(doc: &Html, keys: &[&str]) -> Option<String> {
    for k in keys {
        for q in [format!("meta[property=\"{k}\"]"), format!("meta[name=\"{k}\"]")] {
            if let Some(v) = doc.select(&sel(&q)).find_map(|e| e.value().attr("content")) {
                if !v.trim().is_empty() {
                    return Some(v.trim().to_string());
                }
            }
        }
    }
    None
}

fn is_junk_image(u: &str) -> bool {
    let l = u.to_lowercase();
    l.ends_with(".svg")
        || l.starts_with("data:")
        || ["logo", "icon", "avatar", "sprite", "pixel", "badge", "emoji", "gravatar", "spinner", "placeholder", "/ads/", "doubleclick", "shields.io", "badge.fury"]
            .iter()
            .any(|k| l.contains(k))
}

/// Đọc 1 trang: tiêu đề, đoạn văn chính, danh sách ảnh (ảnh đại diện trước, rồi ảnh trong bài)
pub async fn fetch_source(url: &str) -> Result<SourcePage> {
    let client = http();
    let base = Url::parse(url)?;

    // GitHub: đọc README thô cho chắc
    if base.host_str() == Some("github.com") {
        let parts: Vec<&str> = base.path().trim_matches('/').split('/').collect();
        if parts.len() >= 2 {
            let mut page = fetch_html(&client, url, &base).await.unwrap_or_default();
            for branch in ["HEAD", "main", "master"] {
                let raw = format!("https://raw.githubusercontent.com/{}/{}/{branch}/README.md", parts[0], parts[1]);
                if let Ok(r) = client.get(&raw).send().await {
                    if r.status().is_success() {
                        let md = r.text().await.unwrap_or_default();
                        page.images.extend(readme_images(&md, parts[0], parts[1], branch));
                        page.text = md.chars().take(7000).collect();
                        break;
                    }
                }
            }
            page.url = url.to_string();
            dedup(&mut page.images);
            return Ok(page);
        }
    }
    let mut page = fetch_html(&client, url, &base).await?;
    dedup(&mut page.images);
    Ok(page)
}

fn dedup(v: &mut Vec<String>) {
    let mut seen = std::collections::HashSet::new();
    v.retain(|x| seen.insert(x.split('?').next().unwrap_or(x).to_string()));
}

fn readme_images(md: &str, owner: &str, repo: &str, branch: &str) -> Vec<String> {
    let mut out = vec![];
    let mut push = |src: &str| {
        let src = src.trim();
        if src.is_empty() || is_junk_image(src) {
            return;
        }
        let full = if src.starts_with("http") {
            src.to_string()
        } else {
            format!("https://raw.githubusercontent.com/{owner}/{repo}/{branch}/{}", src.trim_start_matches("./").trim_start_matches('/'))
        };
        out.push(full);
    };
    // ![alt](src)
    let mut rest = md;
    while let Some(i) = rest.find("![") {
        rest = &rest[i + 2..];
        if let Some(j) = rest.find("](") {
            let after = &rest[j + 2..];
            if let Some(k) = after.find(')') {
                push(after[..k].split_whitespace().next().unwrap_or(""));
            }
        }
    }
    // <img src="...">
    let doc = Html::parse_fragment(md);
    for e in doc.select(&sel("img")) {
        if let Some(s) = e.value().attr("src") {
            push(s);
        }
    }
    out.truncate(6);
    out
}

async fn fetch_html(client: &reqwest::Client, url: &str, base: &Url) -> Result<SourcePage> {
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(anyhow!("HTTP {}", resp.status()));
    }
    let html = resp.text().await?;
    let doc = Html::parse_document(&html);
    let mut page = SourcePage { url: url.to_string(), ..Default::default() };
    page.title = meta(&doc, &["og:title", "twitter:title"])
        .or_else(|| doc.select(&sel("title")).next().map(|t| t.text().collect::<String>()))
        .unwrap_or_default();
    page.site = meta(&doc, &["og:site_name"]).unwrap_or_else(|| base.host_str().unwrap_or("").trim_start_matches("www.").to_string());
    if let Some(og) = meta(&doc, &["og:image", "og:image:url", "twitter:image", "twitter:image:src"]) {
        if let Ok(u) = base.join(&og) {
            page.images.push(u.to_string());
        }
    }
    // vùng nội dung chính
    let root = ["article", "main", "[itemprop=articleBody]", ".post-content", ".entry-content", "body"]
        .iter()
        .find_map(|q| doc.select(&sel(q)).next());
    if let Some(root) = root {
        let mut paras = vec![];
        for p in root.select(&sel("p, h2, h3, li, pre")) {
            let t = p.text().collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
            if t.chars().count() > 30 {
                paras.push(t);
            }
        }
        page.text = paras.join("\n").chars().take(7000).collect();
        for img in root.select(&sel("img")) {
            let v = img.value();
            let src = v.attr("data-src").or(v.attr("data-original")).or(v.attr("src")).unwrap_or("");
            // ảnh quá nhỏ theo thuộc tính width → bỏ
            if v.attr("width").and_then(|w| w.trim_end_matches("px").parse::<u32>().ok()).is_some_and(|w| w < 300) {
                continue;
            }
            if src.is_empty() || is_junk_image(src) {
                continue;
            }
            if let Ok(u) = base.join(src) {
                page.images.push(u.to_string());
            }
            if page.images.len() >= 10 {
                break;
            }
        }
    }
    if page.text.is_empty() {
        page.text = meta(&doc, &["og:description", "description"]).unwrap_or_default();
    }
    Ok(page)
}

/// Hai ảnh có phải cùng một bức (khác cỡ/khác cắt) không: cắt giữa về cùng tỉ lệ, thu 16×16 xám, so chênh lệch trung bình
pub fn similar(a: &image::DynamicImage, b: &image::DynamicImage) -> bool {
    // đo thực tế: ảnh trùng (khác cắt) 0–16, ảnh khác nhau ≥ 21
    similarity_diff(a, b) < 18.0
}

fn thumb16(i: &image::GrayImage) -> image::GrayImage {
    image::imageops::resize(i, 16, 16, image::imageops::FilterType::Triangle)
}

fn mean_diff(x: &image::GrayImage, y: &image::GrayImage) -> f32 {
    let d: u32 = x.pixels().zip(y.pixels()).map(|(p, q)| (p.0[0] as i32 - q.0[0] as i32).unsigned_abs()).sum();
    d as f32 / (x.width() * x.height()) as f32
}

/// Dò ảnh `small` nằm ở đâu trong `big` (cắt lệch, phóng to): trượt khung nhiều cỡ, lấy chênh lệch nhỏ nhất
fn best_match(big: &image::GrayImage, small: &image::GrayImage) -> f32 {
    let target = thumb16(small);
    let ar = small.width() as f32 / small.height() as f32;
    let (bw, bh) = (big.width() as f32, big.height() as f32);
    let mut best = f32::MAX;
    for scale in [1.0f32, 0.9, 0.8, 0.7, 0.6, 0.5] {
        let (mut w, mut h) = (bw * scale, bw * scale / ar);
        if h > bh * scale {
            h = bh * scale;
            w = h * ar;
        }
        if w < 8.0 || h < 8.0 || w > bw || h > bh {
            continue;
        }
        let step = (w.min(h) / 12.0).max(1.0);
        let mut y = 0.0;
        while y + h <= bh + 0.5 {
            let mut x = 0.0;
            while x + w <= bw + 0.5 {
                let win = image::imageops::crop_imm(big, x as u32, y as u32, (w as u32).min(big.width() - x as u32), (h as u32).min(big.height() - y as u32)).to_image();
                best = best.min(mean_diff(&thumb16(&win), &target));
                x += step;
            }
            y += step;
        }
    }
    best
}

/// Chênh lệch nhỏ nhất (0–255) khi dò ảnh này trong ảnh kia, cả hai chiều
pub fn similarity_diff(a: &image::DynamicImage, b: &image::DynamicImage) -> f32 {
    let small = |i: &image::DynamicImage| i.resize(96, 96, image::imageops::FilterType::Triangle).to_luma8();
    let (x, y) = (small(a), small(b));
    best_match(&x, &y).min(best_match(&y, &x))
}

/// Tải ảnh, bỏ ảnh nhỏ/lạ/trùng, giữ tối đa `max`
pub async fn download_images(urls: &[String], max: usize) -> Vec<image::DynamicImage> {
    let client = http();
    let mut out = vec![];
    for u in urls {
        if out.len() >= max {
            break;
        }
        let Ok(resp) = client.get(u).send().await else { continue };
        if !resp.status().is_success() {
            continue;
        }
        let Ok(bytes) = resp.bytes().await else { continue };
        if bytes.len() > 15_000_000 {
            continue;
        }
        let Ok(img) = image::load_from_memory(&bytes) else { continue };
        let (w, h) = img.dimensions();
        // bỏ ảnh nhỏ hoặc quá dẹt (banner, thanh ngang)
        if w < 480 || h < 270 || (w as f32 / h as f32) > 3.2 || (h as f32 / w as f32) > 3.2 {
            continue;
        }
        for o in &out {
            tracing::debug!("độ khác với ảnh trước: {:.1}", similarity_diff(o, &img));
        }
        if out.iter().any(|o| similar(o, &img)) {
            tracing::debug!("Bỏ ảnh trùng: {u}");
            continue;
        }
        out.push(img);
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Lớp watermark SVG cho khung w×h (dùng chung cho ảnh nguồn và ảnh tự tạo)
pub fn watermark_svg(cfg: &ImageCfg, w: u32, h: u32) -> String {
    let fs = (w as f32 * 0.042).clamp(20.0, 64.0);
    let pad = (w as f32 * 0.03).max(14.0);
    let y = h as f32 - pad;
    let stroke = (fs * 0.14).max(2.0);
    let style = format!(
        r##"font-size="{fs:.0}" font-weight="800" fill="#ffffff" stroke="#000000" stroke-opacity="0.75" stroke-width="{stroke:.1}" paint-order="stroke" stroke-linejoin="round""##
    );
    let mut out = String::new();
    let left = cfg.watermark_text.trim();
    let right = cfg.watermark_right.trim();
    if cfg.watermark_tile && !(left.is_empty() && right.is_empty()) {
        let t = esc(if left.is_empty() { right } else { left });
        let tfs = (w as f32 * 0.035).clamp(16.0, 48.0);
        let step_x = (w as f32 / 3.0).max(200.0);
        let step_y = (h as f32 / 5.0).max(120.0);
        let op = (cfg.watermark_opacity * 0.22).clamp(0.05, 0.25);
        let mut yy = step_y * 0.6;
        let mut row = 0;
        while yy < h as f32 {
            let mut xx = if row % 2 == 0 { 0.0 } else { step_x / 2.0 };
            while xx < w as f32 {
                out += &format!(
                    r##"<text x="{xx:.0}" y="{yy:.0}" font-size="{tfs:.0}" font-weight="700" fill="#ffffff" fill-opacity="{op:.2}" transform="rotate(-20 {xx:.0} {yy:.0})">{t}</text>"##
                );
                xx += step_x;
            }
            yy += step_y;
            row += 1;
        }
    }
    if !left.is_empty() {
        out += &format!(r#"<text x="{pad:.0}" y="{y:.0}" {style}>{}</text>"#, esc(left));
    }
    if !right.is_empty() {
        out += &format!(r#"<text x="{:.0}" y="{y:.0}" text-anchor="end" {style}>{}</text>"#, w as f32 - pad, esc(right));
    }
    if let Some(uri) = logo_uri(&cfg.logo_path) {
        let lw = (w as f32 * 0.16).clamp(60.0, 240.0);
        out += &format!(
            r#"<image href="{uri}" x="{:.0}" y="{pad:.0}" width="{lw:.0}" height="{lw:.0}" opacity="0.9" preserveAspectRatio="xMaxYMin meet"/>"#,
            w as f32 - pad - lw
        );
    }
    out
}

fn logo_uri(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    let bytes = std::fs::read(path.trim()).ok()?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn fontdb() -> std::sync::Arc<usvg::fontdb::Database> {
    use std::sync::OnceLock;
    static DB: OnceLock<std::sync::Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    })
    .clone()
}

/// Đóng watermark lên ảnh thật, lưu JPEG (nhẹ, Facebook nhận tốt)
pub fn stamp(img: &image::DynamicImage, cfg: &ImageCfg, font_family: &str, out: &Path) -> Result<()> {
    let img = if img.width() > 1600 { img.resize(1600, 1600 * 4, image::imageops::FilterType::Lanczos3) } else { img.clone() };
    let (w, h) = img.dimensions();
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
    let uri = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{}"><image href="{uri}" x="0" y="0" width="{w}" height="{h}"/>{}</svg>"#,
        esc(font_family),
        watermark_svg(cfg, w, h)
    );
    let mut opt = usvg::Options::default();
    opt.fontdb = fontdb();
    let tree = usvg::Tree::from_str(&svg, &opt)?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| anyhow!("không tạo được ảnh"))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let rgba = image::RgbaImage::from_raw(w, h, pixmap.data().to_vec()).ok_or_else(|| anyhow!("lỗi chuyển ảnh"))?;
    let rgb = image::DynamicImage::ImageRgba8(rgba).to_rgb8();
    let mut f = std::fs::File::create(out)?;
    let mut enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut f, 88);
    enc.encode_image(&rgb)?;
    Ok(())
}

// ---------------- Chụp README GitHub ----------------

/// Tìm Chrome/Edge/Brave/Chromium trên máy
pub fn find_browser(custom: &str) -> Option<PathBuf> {
    if !custom.trim().is_empty() {
        let p = PathBuf::from(custom.trim());
        return p.exists().then_some(p);
    }
    #[cfg(windows)]
    {
        let roots = ["PROGRAMFILES", "PROGRAMFILES(X86)", "LOCALAPPDATA"].iter().filter_map(|k| std::env::var(k).ok()).collect::<Vec<_>>();
        let rels = [
            r"Google\Chrome\Application\chrome.exe",
            r"Microsoft\Edge\Application\msedge.exe",
            r"BraveSoftware\Brave-Browser\Application\brave.exe",
            r"Chromium\Application\chrome.exe",
        ];
        for r in &roots {
            for rel in &rels {
                let p = PathBuf::from(r).join(rel);
                if p.exists() {
                    return Some(p);
                }
            }
        }
        return None;
    }
    #[allow(unreachable_code)]
    let candidates = [
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
        "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
        "/Applications/Chromium.app/Contents/MacOS/Chromium",
        "/usr/bin/chromium",
        "/usr/bin/chromium-browser",
        "/usr/bin/google-chrome",
        "/usr/bin/microsoft-edge",
        "/snap/bin/chromium",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

fn fmt_stars(n: i64) -> String {
    if n >= 1000 {
        format!("{:.1}k", n as f64 / 1000.0).replace(".0k", "k")
    } else {
        n.to_string()
    }
}

/// README dạng HTML (GitHub render sẵn) + số sao → trang HTML giao diện tối → chụp bằng trình duyệt chạy ngầm
pub async fn readme_screenshot(owner: &str, repo: &str, browser: &Path, workdir: &Path) -> Result<image::DynamicImage> {
    let client = http();
    let api = format!("https://api.github.com/repos/{owner}/{repo}");
    let info: serde_json::Value = client.get(&api).header("Accept", "application/vnd.github+json").send().await?.json().await?;
    let stars = info["stargazers_count"].as_i64().unwrap_or(0);
    let html = client
        .get(format!("{api}/readme"))
        .header("Accept", "application/vnd.github.html")
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let page = format!(
        r##"<!doctype html><html><head><meta charset="utf-8">
<base href="https://raw.githubusercontent.com/{owner}/{repo}/HEAD/">
<link rel="stylesheet" href="https://cdn.jsdelivr.net/npm/github-markdown-css@5/github-markdown-dark.css">
<style>
body{{margin:0;background:#0d1117}}
.hd{{display:flex;justify-content:space-between;align-items:center;border-bottom:1px solid #30363d;padding:14px 36px;color:#e6edf3;font:600 15px -apple-system,BlinkMacSystemFont,"Segoe UI",sans-serif}}
.hd .tab{{border-bottom:2px solid #f78166;padding-bottom:12px;margin-bottom:-15px}}
.star{{border:1px solid #30363d;border-radius:6px;padding:5px 12px;background:#21262d;font-weight:500}}
.markdown-body{{box-sizing:border-box;padding:28px 40px;font-size:17px}}
</style></head><body>
<div class="hd"><span class="tab">README</span><span class="star">★ Star {stars}</span></div>
<article class="markdown-body">{html}</article></body></html>"##,
        stars = fmt_stars(stars)
    );
    std::fs::create_dir_all(workdir)?;
    let html_path = workdir.join("readme.html");
    let shot = workdir.join("readme.png");
    let _ = std::fs::remove_file(&shot);
    std::fs::write(&html_path, page)?;
    let file_url = Url::from_file_path(&html_path).map_err(|_| anyhow!("đường dẫn file sai"))?.to_string();
    let mut cmd = tokio::process::Command::new(browser);
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let status = tokio::time::timeout(
        Duration::from_secs(60),
        cmd
            .args([
                "--headless=new",
                "--disable-gpu",
                "--hide-scrollbars",
                "--no-first-run",
                "--no-default-browser-check",
                "--force-device-scale-factor=1",
                "--window-size=1100,1380",
                "--virtual-time-budget=10000",
            ])
            // hồ sơ riêng, không đụng trình duyệt của bạn
            .arg(format!("--user-data-dir={}", workdir.join("browser-profile").display()))
            .arg(format!("--screenshot={}", shot.display()))
            .arg(&file_url)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status(),
    )
    .await
    .map_err(|_| anyhow!("trình duyệt chụp quá lâu"))??;
    if !status.success() || !shot.exists() {
        return Err(anyhow!("trình duyệt không chụp được"));
    }
    Ok(image::open(&shot)?)
}

/// Đặt ảnh vào khung cửa sổ macOS (thanh tiêu đề có 3 chấm đỏ-vàng-xanh)
pub fn mac_frame(img: &image::DynamicImage) -> Result<image::DynamicImage> {
    let (iw, ih) = img.dimensions();
    let pad = 22u32;
    let bar = 46u32;
    let w = iw + pad * 2;
    let h = ih + bar + pad;
    let mut png = Vec::new();
    img.write_to(&mut Cursor::new(&mut png), image::ImageFormat::Png)?;
    let uri = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&png));
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<rect width="{w}" height="{h}" fill="#161616"/>
<rect x="1" y="1" width="{iw2}" height="{ih2}" rx="14" fill="#1f1f1f" stroke="#3a3a3a"/>
<circle cx="30" cy="23" r="7.5" fill="#ff5f57"/><circle cx="54" cy="23" r="7.5" fill="#febc2e"/><circle cx="78" cy="23" r="7.5" fill="#28c840"/>
<image href="{uri}" x="{pad}" y="{bar}" width="{iw}" height="{ih}"/>
</svg>"##,
        iw2 = w - 2,
        ih2 = h - 2
    );
    let opt = usvg::Options::default();
    let tree = usvg::Tree::from_str(&svg, &opt)?;
    let mut pixmap = tiny_skia::Pixmap::new(w, h).ok_or_else(|| anyhow!("không tạo được khung"))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    let rgba = image::RgbaImage::from_raw(w, h, pixmap.data().to_vec()).ok_or_else(|| anyhow!("lỗi khung"))?;
    Ok(image::DynamicImage::ImageRgba8(rgba))
}

fn github_repo(url: &str) -> Option<(String, String)> {
    let u = Url::parse(url).ok()?;
    if u.host_str()? != "github.com" {
        return None;
    }
    let parts: Vec<&str> = u.path().trim_matches('/').split('/').collect();
    (parts.len() >= 2 && !parts[0].is_empty()).then(|| (parts[0].to_string(), parts[1].to_string()))
}

/// Ảnh thật cho bài: tải từ các trang nguồn, đóng watermark, trả về đường dẫn
pub async fn source_images(pages: &[SourcePage], cfg: &ImageCfg, font_family: &str, dir: &Path, stem: &str) -> Vec<PathBuf> {
    let mut out = vec![];
    // Repo GitHub: ảnh đầu là README chụp trong khung cửa sổ Mac
    if cfg.readme_screenshot {
        if let Some((owner, repo)) = pages.iter().find_map(|p| github_repo(&p.url)) {
            match find_browser(&cfg.browser_path) {
                Some(browser) => match readme_screenshot(&owner, &repo, &browser, &dir.join(".shot")).await.and_then(|i| mac_frame(&i)) {
                    Ok(framed) => {
                        let path = dir.join(format!("{stem}-0.jpg"));
                        match stamp(&framed, cfg, font_family, &path) {
                            Ok(()) => out.push(path),
                            Err(e) => tracing::warn!("Không đóng được watermark README: {e:#}"),
                        }
                    }
                    Err(e) => tracing::warn!("Không chụp được README {owner}/{repo}: {e:#}"),
                },
                None => tracing::info!("Không thấy Chrome/Edge → bỏ qua chụp README"),
            }
        }
    }
    let mut urls = vec![];
    // xen kẽ: ảnh chính của từng nguồn trước, rồi ảnh phụ
    let max_len = pages.iter().map(|p| p.images.len()).max().unwrap_or(0);
    for i in 0..max_len {
        for p in pages {
            if let Some(u) = p.images.get(i) {
                urls.push(u.clone());
            }
        }
    }
    dedup(&mut urls);
    let imgs = download_images(&urls, cfg.max_images.max(1).saturating_sub(out.len())).await;
    for (i, img) in imgs.iter().enumerate() {
        let path = dir.join(format!("{stem}-{}.jpg", i + 1));
        match stamp(img, cfg, font_family, &path) {
            Ok(()) => out.push(path),
            Err(e) => tracing::warn!("Không đóng được watermark: {e:#}"),
        }
    }
    out
}

/// "https://www.youtube.com/watch?v=x" → "https://www. youtube. com/watch?v=x" (Facebook không nhận là link)
pub fn break_link(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else { return url.to_string() };
    let (host, path) = rest.split_once('/').map(|(h, p)| (h, format!("/{p}"))).unwrap_or((rest, String::new()));
    format!("{scheme}://{}{path}", host.split('.').collect::<Vec<_>>().join(". "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaks_links_like_sample() {
        assert_eq!(break_link("https://www.youtube.com/watch?v=VeMA9WGKxOg"), "https://www. youtube. com/watch?v=VeMA9WGKxOg");
        assert_eq!(break_link("https://nghien.ai/viec-lam"), "https://nghien. ai/viec-lam");
    }

    #[test]
    fn detects_same_photo_with_different_crop() {
        // ảnh gốc 1200x800 có hoạ tiết, bản "og" là cắt giữa 1200x630 rồi thu nhỏ — phải nhận là trùng
        let orig = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(1200, 800, |x, y| image::Rgb([(x / 5) as u8, (y / 4) as u8, ((x + y) / 9) as u8])));
        let og = orig.crop_imm(0, 85, 1200, 630).resize(600, 315, image::imageops::FilterType::Triangle);
        assert!(similar(&orig, &og));
        // cắt lệch góc + phóng to (kiểu ảnh đại diện của báo)
        let zoom = orig.crop_imm(180, 120, 900, 473).resize(1200, 630, image::imageops::FilterType::Triangle);
        assert!(similar(&orig, &zoom), "diff {}", similarity_diff(&orig, &zoom));
        let other = image::DynamicImage::ImageRgb8(image::RgbImage::from_fn(1200, 800, |x, y| image::Rgb([255 - (y / 4) as u8, (x / 5) as u8, 40])));
        assert!(!similar(&orig, &other));
    }

    #[test]
    fn repo_from_url() {
        assert_eq!(github_repo("https://github.com/opendatalab/MinerU"), Some(("opendatalab".into(), "MinerU".into())));
        assert_eq!(github_repo("https://example.com/a/b"), None);
        assert_eq!(fmt_stars(86_612), "86.6k");
        assert_eq!(fmt_stars(7_000), "7k");
    }

    #[test]
    fn readme_imgs() {
        let md = "# X\n![demo](./docs/demo.png)\n![badge](https://img.shields.io/x.svg)\n<img src=\"https://example.com/shot.jpg\" width=\"600\">";
        let v = readme_images(md, "o", "r", "main");
        assert_eq!(v, vec!["https://raw.githubusercontent.com/o/r/main/docs/demo.png", "https://example.com/shot.jpg"]);
    }
}
