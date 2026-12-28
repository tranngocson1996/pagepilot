//! Bước 6: đăng lên Facebook Page qua Graph API.
use anyhow::{bail, Result};
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use std::path::Path;

pub struct Fb {
    http: reqwest::Client,
    base: String,
    page_id: String,
    token: String,
}

impl Fb {
    pub fn new(http: reqwest::Client, version: &str, page_id: &str, token: &str) -> Self {
        Self { http, base: format!("https://graph.facebook.com/{version}"), page_id: page_id.into(), token: token.into() }
    }

    fn check(v: &Value) -> Result<()> {
        if let Some(e) = v.get("error") {
            bail!("Facebook lỗi: {} (code {})", e["message"].as_str().unwrap_or("?"), e["code"]);
        }
        Ok(())
    }

    /// Đăng ảnh + nội dung lên Page. Trả về post id.
    pub async fn post_photo(&self, image: &Path, message: &str) -> Result<String> {
        let bytes = tokio::fs::read(image).await?;
        let form = Form::new()
            .text("message", message.to_string())
            .text("access_token", self.token.clone())
            .part("source", Part::bytes(bytes).file_name("post.png").mime_str("image/png")?);
        let v: Value = self.http.post(format!("{}/{}/photos", self.base, self.page_id)).multipart(form).send().await?.json().await?;
        Self::check(&v)?;
        Ok(v["post_id"].as_str().or(v["id"].as_str()).unwrap_or("").to_string())
    }

    pub async fn page_name(&self) -> Result<String> {
        let v: Value = self
            .http
            .get(format!("{}/{}", self.base, self.page_id))
            .query(&[("fields", "name"), ("access_token", self.token.as_str())])
            .send()
            .await?
            .json()
            .await?;
        Self::check(&v)?;
        Ok(v["name"].as_str().unwrap_or("").to_string())
    }
}

/// Đổi user token ngắn hạn → token Page không hết hạn, in ra để dán vào config.
pub async fn exchange_tokens(http: &reqwest::Client, version: &str, app_id: &str, app_secret: &str, user_token: &str) -> Result<()> {
    let base = format!("https://graph.facebook.com/{version}");
    let v: Value = http
        .get(format!("{base}/oauth/access_token"))
        .query(&[("grant_type", "fb_exchange_token"), ("client_id", app_id), ("client_secret", app_secret), ("fb_exchange_token", user_token)])
        .send()
        .await?
        .json()
        .await?;
    Fb::check(&v)?;
    let long_user = v["access_token"].as_str().unwrap_or_default().to_string();
    let pages: Value = http
        .get(format!("{base}/me/accounts"))
        .query(&[("access_token", long_user.as_str()), ("fields", "id,name,access_token")])
        .send()
        .await?
        .json()
        .await?;
    Fb::check(&pages)?;
    let list = pages["data"].as_array().cloned().unwrap_or_default();
    if list.is_empty() {
        bail!("Không thấy Page nào. Kiểm tra quyền pages_show_list / pages_manage_posts khi tạo token.");
    }
    println!("Các Page bạn quản lý (token dưới đây không hết hạn):\n");
    for p in list {
        println!("Page:      {}", p["name"].as_str().unwrap_or(""));
        println!("page_id  = \"{}\"", p["id"].as_str().unwrap_or(""));
        println!("token    = \"{}\"\n", p["access_token"].as_str().unwrap_or(""));
    }
    Ok(())
}
