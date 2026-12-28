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

    async fn upload_photo(&self, image: &Path, message: Option<&str>) -> Result<Value> {
        let bytes = tokio::fs::read(image).await?;
        let mime = if image.extension().is_some_and(|e| e == "png") { "image/png" } else { "image/jpeg" };
        let mut form = Form::new()
            .text("access_token", self.token.clone())
            .part("source", Part::bytes(bytes).file_name("photo").mime_str(mime)?);
        form = match message {
            Some(m) => form.text("message", m.to_string()),
            // ảnh tạm, chưa đăng — để gộp vào 1 bài nhiều ảnh
            None => form.text("published", "false"),
        };
        let v: Value = self.http.post(format!("{}/{}/photos", self.base, self.page_id)).multipart(form).send().await?.json().await?;
        Self::check(&v)?;
        Ok(v)
    }

    /// Đăng bài 1 hoặc nhiều ảnh. Trả về post id.
    pub async fn post_photos(&self, images: &[std::path::PathBuf], message: &str) -> Result<String> {
        match images {
            [] => {
                let v: Value = self
                    .http
                    .post(format!("{}/{}/feed", self.base, self.page_id))
                    .form(&[("message", message), ("access_token", self.token.as_str())])
                    .send()
                    .await?
                    .json()
                    .await?;
                Self::check(&v)?;
                Ok(v["id"].as_str().unwrap_or("").to_string())
            }
            [one] => self.post_photo(one, message).await,
            many => {
                let mut params: Vec<(String, String)> = vec![("message".into(), message.into()), ("access_token".into(), self.token.clone())];
                for (i, img) in many.iter().take(10).enumerate() {
                    let v = self.upload_photo(img, None).await?;
                    let fbid = v["id"].as_str().unwrap_or("").to_string();
                    params.push((format!("attached_media[{i}]"), serde_json::json!({"media_fbid": fbid}).to_string()));
                }
                let v: Value = self.http.post(format!("{}/{}/feed", self.base, self.page_id)).form(&params).send().await?.json().await?;
                Self::check(&v)?;
                Ok(v["id"].as_str().unwrap_or("").to_string())
            }
        }
    }

    /// Đăng 1 ảnh + nội dung lên Page. Trả về post id.
    pub async fn post_photo(&self, image: &Path, message: &str) -> Result<String> {
        let v = self.upload_photo(image, Some(message)).await?;
        Ok(v["post_id"].as_str().or(v["id"].as_str()).unwrap_or("").to_string())
    }

    /// Tên, ảnh đại diện, người theo dõi — JSON 1 dòng cho app macOS
    pub async fn page_info(&self) -> Result<Value> {
        let v: Value = self
            .http
            .get(format!("{}/{}", self.base, self.page_id))
            .query(&[("fields", "id,name,followers_count,fan_count,picture.type(large){url},link"), ("access_token", self.token.as_str())])
            .send()
            .await?
            .json()
            .await?;
        Self::check(&v)?;
        Ok(serde_json::json!({
            "id": v["id"],
            "name": v["name"],
            "followers": v["followers_count"].as_i64().or(v["fan_count"].as_i64()),
            "picture": v["picture"]["data"]["url"],
            "link": v["link"],
        }))
    }

    /// Quyền bắt buộc còn thiếu trong token (đọc qua debug_token)
    pub async fn missing_scopes(&self) -> Vec<String> {
        const REQUIRED: [&str; 3] = ["pages_show_list", "pages_manage_posts", "pages_read_engagement"];
        let v: Value = match self
            .http
            .get(format!("{}/debug_token", self.base))
            .query(&[("input_token", self.token.as_str()), ("access_token", self.token.as_str())])
            .send()
            .await
        {
            Ok(r) => r.json().await.unwrap_or(Value::Null),
            Err(_) => return vec![],
        };
        let scopes: Vec<String> = v["data"]["scopes"]
            .as_array()
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if scopes.is_empty() {
            return vec![];
        }
        REQUIRED.iter().filter(|r| !scopes.iter().any(|s| s == *r)).map(|r| r.to_string()).collect()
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

/// Đổi user token ngắn hạn → danh sách page {id, name, token} (token page không hết hạn)
pub async fn list_pages(http: &reqwest::Client, version: &str, app_id: &str, app_secret: &str, user_token: &str) -> Result<Vec<Value>> {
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
    let list: Vec<Value> = pages["data"]
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .map(|p| serde_json::json!({"id": p["id"], "name": p["name"], "token": p["access_token"]}))
        .collect();
    if list.is_empty() {
        bail!("Không thấy Page nào. Kiểm tra quyền pages_show_list / pages_manage_posts khi tạo token (Page thuộc Business portfolio thì thêm business_management).");
    }
    Ok(list)
}

/// Đổi user token ngắn hạn → token Page không hết hạn, in ra để dán vào config.
pub async fn exchange_tokens(http: &reqwest::Client, version: &str, app_id: &str, app_secret: &str, user_token: &str, json: bool) -> Result<()> {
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
        bail!("Không thấy Page nào. Kiểm tra quyền pages_show_list / pages_manage_posts khi tạo token (Page thuộc Business portfolio thì thêm business_management).");
    }
    if json {
        let out: Vec<Value> = list
            .iter()
            .map(|p| serde_json::json!({"id": p["id"], "name": p["name"], "token": p["access_token"]}))
            .collect();
        println!("JSON:{}", Value::Array(out));
        return Ok(());
    }
    println!("Các Page bạn quản lý (token dưới đây không hết hạn):\n");
    for p in list {
        println!("Page:      {}", p["name"].as_str().unwrap_or(""));
        println!("page_id  = \"{}\"", p["id"].as_str().unwrap_or(""));
        println!("token    = \"{}\"\n", p["access_token"].as_str().unwrap_or(""));
    }
    Ok(())
}
