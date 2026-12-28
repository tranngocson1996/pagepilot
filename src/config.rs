use anyhow::{Context, Result};
use serde::Deserialize;
use std::path::Path;

#[derive(Debug, Deserialize, Clone)]
pub struct Config {
    pub page: Page,
    #[serde(default)]
    pub models: Models,
    #[serde(default)]
    pub sources: Sources,
    #[serde(default)]
    pub image: ImageCfg,
    pub facebook: Facebook,
    pub telegram: Telegram,
    #[serde(default)]
    pub secrets: Secrets,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Page {
    pub name: String,
    pub niche: String,
    #[serde(default = "d_language")]
    pub language: String,
    #[serde(default)]
    pub voice: String,
    #[serde(default = "d_length")]
    pub post_length: String,
    /// File chứa vài bài mẫu đúng giọng page (tuỳ chọn)
    #[serde(default)]
    pub examples_file: Option<String>,
    #[serde(default = "d_times")]
    pub post_times: Vec<String>,
    #[serde(default)]
    pub auto_publish: bool,
    #[serde(default = "d_min_score")]
    pub min_score: i64,
    #[serde(default = "d_rounds")]
    pub max_rounds: u32,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Models {
    pub picker: String,
    pub writer: String,
    pub judge: String,
    pub research_with_web_fetch: bool,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            picker: "claude-opus-5-5".into(),
            writer: "claude-opus-5-5".into(),
            judge: "claude-opus-5-5".into(),
            research_with_web_fetch: true,
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct Sources {
    #[serde(default)]
    pub rss: Vec<String>,
    #[serde(default = "d_hn")]
    pub hackernews_top: usize,
    #[serde(default = "d_gh")]
    pub github_new_repos: usize,
    #[serde(default = "d_gh_days")]
    pub github_days: i64,
}

impl Default for Sources {
    fn default() -> Self {
        Self { rss: vec![], hackernews_top: d_hn(), github_new_repos: d_gh(), github_days: d_gh_days() }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct ImageCfg {
    pub font_family: String,
    pub bg_from: String,
    pub bg_to: String,
    pub accent: String,
    pub text: String,
}

impl Default for ImageCfg {
    fn default() -> Self {
        Self {
            font_family: "Arial, Helvetica, DejaVu Sans, Noto Sans, sans-serif".into(),
            bg_from: "#0f172a".into(),
            bg_to: "#1e3a8a".into(),
            accent: "#facc15".into(),
            text: "#ffffff".into(),
        }
    }
}

#[derive(Debug, Deserialize, Clone)]
pub struct Facebook {
    pub page_id: String,
    #[serde(default = "d_graph")]
    pub graph_version: String,
}

#[derive(Debug, Deserialize, Clone)]
pub struct Telegram {
    pub chat_id: i64,
}

#[derive(Debug, Deserialize, Clone, Default)]
pub struct Secrets {
    #[serde(default)]
    pub anthropic_api_key: String,
    #[serde(default)]
    pub telegram_bot_token: String,
    #[serde(default)]
    pub facebook_page_token: String,
    #[serde(default)]
    pub github_token: String,
}

fn d_language() -> String { "Tiếng Việt".into() }
fn d_length() -> String { "150-250 từ".into() }
fn d_times() -> Vec<String> { vec!["07:30".into(), "12:00".into(), "20:30".into()] }
fn d_min_score() -> i64 { 80 }
fn d_rounds() -> u32 { 3 }
fn d_hn() -> usize { 30 }
fn d_gh() -> usize { 20 }
fn d_gh_days() -> i64 { 7 }
fn d_graph() -> String { "v24.0".into() }

impl Config {
    pub fn load(path: &Path) -> Result<Self> {
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("Không đọc được file cấu hình {}", path.display()))?;
        let mut cfg: Config = toml::from_str(&raw).context("config.toml sai định dạng")?;
        // Biến môi trường được ưu tiên hơn file
        let env = |k: &str, v: &mut String| {
            if let Ok(x) = std::env::var(k) {
                if !x.is_empty() {
                    *v = x;
                }
            }
        };
        env("ANTHROPIC_API_KEY", &mut cfg.secrets.anthropic_api_key);
        env("TELEGRAM_BOT_TOKEN", &mut cfg.secrets.telegram_bot_token);
        env("FACEBOOK_PAGE_TOKEN", &mut cfg.secrets.facebook_page_token);
        env("GITHUB_TOKEN", &mut cfg.secrets.github_token);
        Ok(cfg)
    }

    pub fn style_examples(&self, base: &Path) -> String {
        match &self.page.examples_file {
            Some(f) => std::fs::read_to_string(base.join(f)).unwrap_or_default(),
            None => String::new(),
        }
    }
}
