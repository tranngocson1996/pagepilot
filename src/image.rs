//! Bước 4: dựng ảnh bài đăng 1080x1350 (tỉ lệ 4:5 đẹp nhất trên feed Facebook)
//! từ template SVG, render bằng resvg — không cần trình duyệt hay dịch vụ ngoài.
use crate::config::ImageCfg;
use anyhow::{anyhow, Result};
use resvg::{tiny_skia, usvg};
use std::path::Path;
use std::sync::OnceLock;

const W: u32 = 1080;
const H: u32 = 1350;
const PAD: u32 = 90;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Ngắt dòng theo số ký tự ước lượng từ cỡ chữ
fn wrap(text: &str, font_px: f32) -> Vec<String> {
    let max_chars = (((W - 2 * PAD) as f32) / (font_px * 0.52)).floor().max(8.0) as usize;
    let mut lines = vec![];
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let candidate_len = cur.chars().count() + if cur.is_empty() { 0 } else { 1 } + word.chars().count();
        if candidate_len > max_chars && !cur.is_empty() {
            lines.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn fontdb() -> std::sync::Arc<usvg::fontdb::Database> {
    static DB: OnceLock<std::sync::Arc<usvg::fontdb::Database>> = OnceLock::new();
    DB.get_or_init(|| {
        let mut db = usvg::fontdb::Database::new();
        db.load_system_fonts();
        std::sync::Arc::new(db)
    })
    .clone()
}

pub fn build_svg(cfg: &ImageCfg, page_name: &str, title: &str, subtitle: &str, source: &str) -> String {
    let title_px: f32 = match title.chars().count() {
        0..=40 => 96.0,
        41..=75 => 80.0,
        _ => 64.0,
    };
    let title_lines = wrap(title, title_px);
    let sub_px = 40.0;
    let sub_lines = wrap(subtitle, sub_px);

    let title_lh = title_px * 1.18;
    let sub_lh = sub_px * 1.4;
    let block_h = title_lines.len() as f32 * title_lh + 50.0 + sub_lines.len() as f32 * sub_lh;
    let mut y = ((H as f32 - block_h) / 2.0).max(260.0) + title_px;

    let mut body = String::new();
    for l in &title_lines {
        body += &format!(
            r#"<text x="{PAD}" y="{y:.0}" font-size="{title_px}" font-weight="800" fill="{}">{}</text>"#,
            cfg.text,
            esc(l)
        );
        y += title_lh;
    }
    y += 10.0;
    body += &format!(r#"<rect x="{PAD}" y="{:.0}" width="140" height="10" rx="5" fill="{}"/>"#, y - title_px * 0.6, cfg.accent);
    y += 40.0;
    for l in &sub_lines {
        body += &format!(
            r#"<text x="{PAD}" y="{y:.0}" font-size="{sub_px}" fill="{}" fill-opacity="0.85">{}</text>"#,
            cfg.text,
            esc(l)
        );
        y += sub_lh;
    }

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" font-family="{font}">
<defs><linearGradient id="bg" x1="0" y1="0" x2="1" y2="1">
<stop offset="0" stop-color="{from}"/><stop offset="1" stop-color="{to}"/></linearGradient></defs>
<rect width="{W}" height="{H}" fill="url(#bg)"/>
<circle cx="{cx}" cy="140" r="260" fill="{accent}" fill-opacity="0.08"/>
<rect x="{PAD}" y="110" width="18" height="60" rx="4" fill="{accent}"/>
<text x="{nx}" y="155" font-size="40" font-weight="700" fill="{text}">{name}</text>
{body}
<text x="{PAD}" y="{fy}" font-size="30" fill="{text}" fill-opacity="0.6">{src}</text>
</svg>"##,
        font = esc(&cfg.font_family),
        from = cfg.bg_from,
        to = cfg.bg_to,
        accent = cfg.accent,
        text = cfg.text,
        cx = W - 60,
        nx = PAD + 36,
        name = esc(page_name),
        fy = H - 80,
        src = esc(source),
    )
}

pub fn render(svg: &str, out: &Path) -> Result<()> {
    let mut opt = usvg::Options::default();
    opt.fontdb = fontdb();
    let tree = usvg::Tree::from_str(svg, &opt)?;
    let mut pixmap = tiny_skia::Pixmap::new(W, H).ok_or_else(|| anyhow!("không tạo được ảnh"))?;
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pixmap.as_mut());
    pixmap.save_png(out)?;
    Ok(())
}

pub fn domain(url: &str) -> String {
    url.split("//").nth(1).unwrap_or(url).split('/').next().unwrap_or("").trim_start_matches("www.").to_string()
}
