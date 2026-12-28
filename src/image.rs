//! Bước 4: dựng ảnh bài đăng 1080x1350 (4:5, đẹp nhất trên feed Facebook)
//! từ template SVG, render bằng resvg — không cần trình duyệt hay dịch vụ ngoài.
//! 3 mẫu: dark | light | bold. Có watermark chữ và logo PNG tuỳ chọn.
use crate::config::ImageCfg;
use anyhow::{anyhow, Result};
use base64::Engine;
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
        let len = cur.chars().count() + usize::from(!cur.is_empty()) + word.chars().count();
        if len > max_chars && !cur.is_empty() {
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

fn hex_rgb(h: &str) -> (f32, f32, f32) {
    let h = h.trim_start_matches('#');
    let v = u32::from_str_radix(h, 16).unwrap_or(0);
    (((v >> 16) & 255) as f32 / 255.0, ((v >> 8) & 255) as f32 / 255.0, (v & 255) as f32 / 255.0)
}

fn luminance(h: &str) -> f32 {
    let f = |c: f32| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = hex_rgb(h);
    0.2126 * f(r) + 0.7152 * f(g) + 0.0722 * f(b)
}

/// Chữ đen hay trắng trên nền `bg` cho dễ đọc
fn on_color(bg: &str) -> &'static str {
    if luminance(bg) > 0.4 { "#111111" } else { "#ffffff" }
}

struct Palette {
    background: String,
    title: String,
    body: String,
    accent: String,
    muted_opacity: f32,
}

fn palette(cfg: &ImageCfg) -> Palette {
    match cfg.template.as_str() {
        "light" => Palette {
            background: "<rect width=\"1080\" height=\"1350\" fill=\"#ffffff\"/>".into(),
            title: "#111111".into(),
            body: "#374151".into(),
            accent: cfg.accent.clone(),
            muted_opacity: 0.7,
        },
        "bold" => {
            let fg = on_color(&cfg.accent);
            Palette {
                background: format!("<rect width=\"1080\" height=\"1350\" fill=\"{}\"/>", cfg.accent),
                title: fg.into(),
                body: fg.into(),
                accent: fg.into(),
                muted_opacity: 0.75,
            }
        }
        _ => Palette {
            background: format!(
                "<defs><linearGradient id=\"bg\" x1=\"0\" y1=\"0\" x2=\"1\" y2=\"1\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient></defs>\
                 <rect width=\"1080\" height=\"1350\" fill=\"url(#bg)\"/>\
                 <circle cx=\"1020\" cy=\"140\" r=\"260\" fill=\"{}\" fill-opacity=\"0.08\"/>",
                cfg.bg_from, cfg.bg_to, cfg.accent
            ),
            title: cfg.text.clone(),
            body: cfg.text.clone(),
            accent: cfg.accent.clone(),
            muted_opacity: 0.6,
        },
    }
}

fn logo_data_uri(path: &str) -> Option<String> {
    if path.trim().is_empty() {
        return None;
    }
    let bytes = std::fs::read(path.trim()).ok()?;
    let mime = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
    Some(format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
}

fn watermark(cfg: &ImageCfg, color: &str) -> String {
    let text = cfg.watermark_text.trim();
    if text.is_empty() {
        return String::new();
    }
    let op = cfg.watermark_opacity.clamp(0.05, 1.0);
    let t = esc(text);
    match cfg.watermark_position.as_str() {
        "diagonal" => format!(
            r#"<text x="540" y="675" font-size="76" font-weight="800" fill="{color}" fill-opacity="{:.2}" text-anchor="middle" transform="rotate(-30 540 675)">{t}</text>"#,
            op * 0.12
        ),
        "bottom-left" => format!(r#"<text x="{PAD}" y="1270" font-size="30" font-weight="700" fill="{color}" fill-opacity="{op:.2}">{t}</text>"#),
        "top-right" => format!(
            r#"<text x="{}" y="80" font-size="30" font-weight="700" fill="{color}" fill-opacity="{op:.2}" text-anchor="end">{t}</text>"#,
            W - PAD
        ),
        _ => format!(
            r#"<text x="{}" y="1270" font-size="30" font-weight="700" fill="{color}" fill-opacity="{op:.2}" text-anchor="end">{t}</text>"#,
            W - PAD
        ),
    }
}

pub fn build_svg(cfg: &ImageCfg, page_name: &str, title: &str, subtitle: &str, source: &str) -> String {
    let pal = palette(cfg);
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
        body += &format!(r#"<text x="{PAD}" y="{y:.0}" font-size="{title_px}" font-weight="800" fill="{}">{}</text>"#, pal.title, esc(l));
        y += title_lh;
    }
    y += 10.0;
    body += &format!(r#"<rect x="{PAD}" y="{:.0}" width="140" height="10" rx="5" fill="{}"/>"#, y - title_px * 0.6, pal.accent);
    y += 40.0;
    for l in &sub_lines {
        body += &format!(
            r#"<text x="{PAD}" y="{y:.0}" font-size="{sub_px}" fill="{}" fill-opacity="0.85">{}</text>"#,
            pal.body,
            esc(l)
        );
        y += sub_lh;
    }

    // Đầu ảnh: logo (nếu có) hoặc vạch màu + tên page
    let header = match logo_data_uri(&cfg.logo_path) {
        Some(uri) => format!(
            r#"<defs><clipPath id="lc"><circle cx="{cx}" cy="140" r="36"/></clipPath></defs>
<image href="{uri}" x="{x}" y="104" width="72" height="72" clip-path="url(#lc)" preserveAspectRatio="xMidYMid slice"/>
<text x="{nx}" y="155" font-size="40" font-weight="700" fill="{c}">{name}</text>"#,
            cx = PAD + 36,
            x = PAD,
            nx = PAD + 92,
            c = pal.title,
            name = esc(page_name)
        ),
        None => format!(
            r#"<rect x="{PAD}" y="110" width="18" height="60" rx="4" fill="{a}"/>
<text x="{nx}" y="155" font-size="40" font-weight="700" fill="{c}">{name}</text>"#,
            a = pal.accent,
            nx = PAD + 36,
            c = pal.title,
            name = esc(page_name)
        ),
    };

    // Nguồn ở góc trái dưới (dời lên nếu watermark cũng ở góc trái)
    let src_y = if cfg.watermark_position == "bottom-left" && !cfg.watermark_text.trim().is_empty() { 1210 } else { 1270 };

    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{W}" height="{H}" viewBox="0 0 {W} {H}" font-family="{font}">
{bg}
{header}
{body}
<text x="{PAD}" y="{src_y}" font-size="30" fill="{c}" fill-opacity="{mo}">{src}</text>
{wm}
</svg>"##,
        font = esc(&cfg.font_family),
        bg = pal.background,
        c = pal.body,
        mo = pal.muted_opacity,
        src = esc(source),
        wm = watermark(cfg, &pal.title),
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
