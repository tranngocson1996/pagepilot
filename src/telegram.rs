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
            .part("photo", Part::bytes(bytes).file_name("post.png").mime_str("image/png")?);
        let v: Value = self.http.post(format!("{}/sendPhoto", self.base)).multipart(form).send().await?.json().await?;
        if v["ok"] != true {
            bail!("Telegram sendPhoto lỗi: {}", v["description"]);
        }
        Ok(v["result"]["message_id"].as_i64().unwrap_or(0))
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
