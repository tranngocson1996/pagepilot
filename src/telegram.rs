//! Bước 5: gửi bài qua Telegram, nhận nút bấm duyệt.
use anyhow::{bail, Result};
use reqwest::multipart::{Form, Part};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

#[derive(Clone)]
pub struct Tg {
    http: reqwest::Client,
    base: String,
    pub chat_id: i64,
}

impl Tg {
    pub fn new(token: &str, chat_id: i64) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(90)).build().unwrap();
        Self { http, base: format!("https://api.telegram.org/bot{token}"), chat_id }
    }

    async fn call(&self, method: &str, body: Value) -> Result<Value> {
        let v: Value = self.http.post(format!("{}/{method}", self.base)).json(&body).send().await?.json().await?;
        if v["ok"] != true {
            bail!("Telegram {method} lỗi: {}", v["description"]);
        }
        Ok(v["result"].clone())
    }

    /// Chờ người dùng nhắn bot (vd /start) → (chat_id, tên). Dùng get_updates long-poll.
    pub async fn wait_chat_id(&self) -> Result<(i64, String)> {
        loop {
            for u in self.get_updates(0).await? {
                if let Some(chat) = u["message"]["chat"].as_object() {
                    let id = chat.get("id").and_then(|v| v.as_i64()).unwrap_or(0);
                    let name = chat.get("first_name").or(chat.get("title")).and_then(|v| v.as_str()).unwrap_or("").to_string();
                    return Ok((id, name));
                }
            }
        }
    }

    pub async fn get_me(&self) -> Result<Value> {
        self.call("getMe", json!({})).await
    }

    pub async fn send_text(&self, text: &str) -> Result<i64> {
        let r = self.call("sendMessage", json!({"chat_id": self.chat_id, "text": text, "disable_web_page_preview": true})).await?;
        Ok(r["message_id"].as_i64().unwrap_or(0))
    }

    pub async fn send_with_buttons(&self, text: &str, buttons: Value) -> Result<i64> {
        let r = self
            .call(
                "sendMessage",
                json!({"chat_id": self.chat_id, "text": text, "disable_web_page_preview": true,
                       "reply_markup": {"inline_keyboard": buttons}}),
            )
            .await?;
        Ok(r["message_id"].as_i64().unwrap_or(0))
    }

    pub async fn send_photo(&self, path: &Path, caption: &str) -> Result<i64> {
        let bytes = tokio::fs::read(path).await?;
        let form = Form::new()
            .text("chat_id", self.chat_id.to_string())
            .text("caption", caption.chars().take(1000).collect::<String>())
            .part("photo", Part::bytes(bytes).file_name("post").mime_str(if path.extension().is_some_and(|e| e == "png") { "image/png" } else { "image/jpeg" })?);
        let v: Value = self.http.post(format!("{}/sendPhoto", self.base)).multipart(form).send().await?.json().await?;
        if v["ok"] != true {
            bail!("Telegram sendPhoto lỗi: {}", v["description"]);
        }
        Ok(v["result"]["message_id"].as_i64().unwrap_or(0))
    }

    /// Gửi album nhiều ảnh (tối đa 10), chú thích gắn vào ảnh đầu
    pub async fn send_media_group(&self, paths: &[std::path::PathBuf], caption: &str) -> Result<()> {
        let mut form = Form::new().text("chat_id", self.chat_id.to_string());
        let mut media = vec![];
        for (i, p) in paths.iter().take(10).enumerate() {
            let bytes = tokio::fs::read(p).await?;
            let mime = if p.extension().is_some_and(|e| e == "png") { "image/png" } else { "image/jpeg" };
            form = form.part(format!("p{i}"), Part::bytes(bytes).file_name(format!("p{i}")).mime_str(mime)?);
            let mut m = json!({"type": "photo", "media": format!("attach://p{i}")});
            if i == 0 {
                m["caption"] = json!(caption.chars().take(1000).collect::<String>());
            }
            media.push(m);
        }
        form = form.text("media", serde_json::to_string(&media)?);
        let v: Value = self.http.post(format!("{}/sendMediaGroup", self.base)).multipart(form).send().await?.json().await?;
        if v["ok"] != true {
            bail!("Telegram sendMediaGroup lỗi: {}", v["description"]);
        }
        Ok(())
    }

    pub async fn remove_buttons(&self, message_id: i64) {
        let _ = self
            .call("editMessageReplyMarkup", json!({"chat_id": self.chat_id, "message_id": message_id, "reply_markup": {"inline_keyboard": []}}))
            .await;
    }

    pub async fn answer_callback(&self, id: &str, text: &str) {
        let _ = self.call("answerCallbackQuery", json!({"callback_query_id": id, "text": text})).await;
    }

    pub async fn get_updates(&self, offset: i64) -> Result<Vec<Value>> {
        let r = self
            .call("getUpdates", json!({"offset": offset, "timeout": 50, "allowed_updates": ["message", "callback_query"]}))
            .await?;
        Ok(r.as_array().cloned().unwrap_or_default())
    }
}
