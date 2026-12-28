//! Chuỗi nhà cung cấp AI: thử lần lượt các nhà miễn phí (API chuẩn OpenAI: Gemini, Groq,
//! OpenRouter, Ollama…), lỗi hoặc hết lượt thì chuyển nhà kế tiếp, cuối cùng mới tới Claude.
use crate::claude::{Ask, Claude};
use crate::config::LlmProvider;
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

pub struct Llm {
    claude: Claude,
    use_claude: bool,
    has_claude_key: bool,
    providers: Vec<LlmProvider>,
    http: reqwest::Client,
    /// model đã chọn cho từng nhà (khi model = "auto")
    resolved: Mutex<HashMap<String, String>>,
    /// nhà đã hết lượt / lỗi xác thực hôm nay → bỏ qua tới hết ngày
    exhausted: Mutex<HashMap<String, chrono::NaiveDate>>,
}

pub struct Answer {
    pub text: String,
    pub provider: String,
}

enum Fail {
    /// chuyển sang nhà khác
    Next(String),
    /// nhà này hết lượt hôm nay
    Exhausted(String),
}

fn strip_think(s: &str) -> String {
    // một số model (Qwen, DeepSeek…) trả kèm <think>…</think>
    let mut out = s.to_string();
    while let (Some(a), Some(b)) = (out.find("<think>"), out.find("</think>")) {
        if b < a {
            break;
        }
        out.replace_range(a..b + "</think>".len(), "");
    }
    out.trim().to_string()
}

/// Lấy object JSON đầu tiên trong câu trả lời (model hay bọc trong ```json … ```)
pub fn extract_json(s: &str) -> Result<Value> {
    let s = strip_think(s);
    let start = s.find('{').ok_or_else(|| anyhow!("không thấy JSON"))?;
    let end = s.rfind('}').ok_or_else(|| anyhow!("JSON không đóng"))?;
    Ok(serde_json::from_str(&s[start..=end])?)
}

fn schema_ok(v: &Value, schema: &Value) -> bool {
    schema["required"]
        .as_array()
        .map(|req| req.iter().filter_map(|k| k.as_str()).all(|k| !v[k].is_null()))
        .unwrap_or(true)
}

/// Chọn model hợp lý từ danh sách của nhà cung cấp
fn pick_model(base_url: &str, ids: &[String]) -> Option<String> {
    const SKIP: [&str; 14] =
        ["embed", "tts", "audio", "whisper", "image", "vision-preview", "guard", "live", "moderation", "transcribe", "lite", "8b", "nano", "1b"];
    let usable: Vec<&String> = ids.iter().filter(|m| !SKIP.iter().any(|k| m.to_lowercase().contains(k))).collect();
    let prefs: &[&str] = if base_url.contains("generativelanguage") {
        &["flash"]
    } else if base_url.contains("openrouter") {
        &[":free"]
    } else if base_url.contains("groq") {
        &["gpt-oss-120b", "llama-3.3-70b", "70b", "qwen", "llama"]
    } else {
        &[]
    };
    for p in prefs {
        let mut hits: Vec<&&String> = usable.iter().filter(|m| m.contains(p)).collect();
        if base_url.contains("generativelanguage") {
            // ưu tiên bản ổn định (không preview/exp), số phiên bản cao nhất
            hits.retain(|m| m.contains("gemini") && !m.contains("preview") && !m.contains("exp"));
            hits.sort();
            if let Some(m) = hits.last() {
                return Some(m.trim_start_matches("models/").to_string());
            }
            continue;
        }
        if base_url.contains("openrouter") {
            for good in ["deepseek", "qwen", "llama-3.3-70b", "gemini", "gpt-oss", "mistral"] {
                if let Some(m) = hits.iter().find(|m| m.contains(good)) {
                    return Some(m.to_string());
                }
            }
        }
        if let Some(m) = hits.first() {
            return Some(m.to_string());
        }
    }
    usable.first().map(|m| m.trim_start_matches("models/").to_string())
}

impl Llm {
    pub fn new(claude_key: String, use_claude: bool, providers: Vec<LlmProvider>) -> Self {
        let http = reqwest::Client::builder().timeout(Duration::from_secs(300)).build().unwrap();
        Self {
            has_claude_key: !claude_key.is_empty(),
            claude: Claude::new(claude_key),
            use_claude,
            providers: providers.into_iter().filter(|p| p.enabled && !p.base_url.trim().is_empty()).collect(),
            http,
            resolved: Mutex::new(HashMap::new()),
            exhausted: Mutex::new(HashMap::new()),
        }
    }

    /// Có ít nhất 1 nguồn AI dùng được
    pub fn available(&self) -> bool {
        !self.providers.is_empty() || (self.use_claude && self.has_claude_key)
    }

    fn is_exhausted(&self, name: &str) -> bool {
        let today = chrono::Local::now().date_naive();
        self.exhausted.lock().unwrap().get(name).is_some_and(|d| *d == today)
    }

    fn mark_exhausted(&self, name: &str, why: &str) {
        tracing::warn!("{name}: {why} — chuyển nhà khác tới hết hôm nay");
        self.exhausted.lock().unwrap().insert(name.to_string(), chrono::Local::now().date_naive());
    }

    pub async fn list_models(&self, p: &LlmProvider) -> Result<Vec<String>> {
        let mut rb = self.http.get(format!("{}/models", p.base_url.trim_end_matches('/'))).timeout(Duration::from_secs(30));
        if !p.api_key.is_empty() {
            rb = rb.bearer_auth(&p.api_key);
        }
        let resp = rb.send().await?;
        let status = resp.status();
        let v: Value = resp.json().await.unwrap_or(Value::Null);
        if !status.is_success() {
            bail!("HTTP {status}: {}", v["error"]["message"].as_str().unwrap_or(""));
        }
        let arr = v["data"].as_array().or(v["models"].as_array()).cloned().unwrap_or_default();
        Ok(arr.iter().filter_map(|m| m["id"].as_str().or(m["name"].as_str()).map(String::from)).collect())
    }

    async fn model_for(&self, p: &LlmProvider) -> Result<String> {
        if p.model.trim() != "auto" && !p.model.trim().is_empty() {
            return Ok(p.model.trim().to_string());
        }
        if let Some(m) = self.resolved.lock().unwrap().get(&p.name) {
            return Ok(m.clone());
        }
        let ids = self.list_models(p).await?;
        let m = pick_model(&p.base_url, &ids).ok_or_else(|| anyhow!("không có model dùng được"))?;
        tracing::info!("{}: tự chọn model {m}", p.name);
        self.resolved.lock().unwrap().insert(p.name.clone(), m.clone());
        Ok(m)
    }

    async fn call_openai(&self, p: &LlmProvider, a: &Ask<'_>) -> std::result::Result<String, Fail> {
        let model = self.model_for(p).await.map_err(|e| Fail::Next(format!("không chọn được model: {e:#}")))?;
        let mut system = a.system.to_string();
        if let Some(schema) = &a.schema {
            system += &format!(
                "\n\nCHỈ trả về MỘT object JSON hợp lệ, không markdown, không giải thích, đúng schema sau:\n{}",
                serde_json::to_string(schema).unwrap_or_default()
            );
        }
        let mut use_format = a.schema.is_some();
        let url = format!("{}/chat/completions", p.base_url.trim_end_matches('/'));
        let mut attempt = 0;
        loop {
            attempt += 1;
            let mut body = json!({
                "model": model,
                "messages": [{"role": "system", "content": system}, {"role": "user", "content": a.user}],
                "max_tokens": 8192,
            });
            if use_format {
                body["response_format"] = json!({"type": "json_object"});
            }
            let mut rb = self.http.post(&url).json(&body);
            if !p.api_key.is_empty() {
                rb = rb.bearer_auth(&p.api_key);
            }
            let resp = match rb.send().await {
                Ok(r) => r,
                Err(e) if attempt < 2 => {
                    tracing::warn!("{}: lỗi mạng {e}, thử lại", p.name);
                    tokio::time::sleep(Duration::from_secs(3)).await;
                    continue;
                }
                Err(e) => return Err(Fail::Next(format!("lỗi mạng: {e}"))),
            };
            let status = resp.status().as_u16();
            let retry_after = resp.headers().get("retry-after").and_then(|h| h.to_str().ok()).and_then(|s| s.parse::<u64>().ok());
            let text = resp.text().await.unwrap_or_default();
            if (200..300).contains(&status) {
                let v: Value = serde_json::from_str(&text).map_err(|e| Fail::Next(format!("phản hồi lạ: {e}")))?;
                let content = v["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
                if content.trim().is_empty() {
                    return Err(Fail::Next("trả lời rỗng".into()));
                }
                return Ok(strip_think(&content));
            }
            let low = text.to_lowercase();
            match status {
                429 if ["quota", "per day", "daily", "exhausted", "billing", "credits"].iter().any(|k| low.contains(k)) => {
                    return Err(Fail::Exhausted("hết lượt miễn phí".into()))
                }
                429 if attempt < 3 => {
                    let wait = retry_after.unwrap_or(15).min(45);
                    tracing::warn!("{}: bị giới hạn tốc độ, chờ {wait}s", p.name);
                    tokio::time::sleep(Duration::from_secs(wait)).await;
                }
                401 | 403 => return Err(Fail::Exhausted(format!("key không hợp lệ (HTTP {status})"))),
                402 => return Err(Fail::Exhausted("hết credit".into())),
                400 if use_format => {
                    // model không hỗ trợ response_format → bỏ đi, giữ hướng dẫn JSON trong prompt
                    use_format = false;
                }
                404 => {
                    self.resolved.lock().unwrap().remove(&p.name);
                    return Err(Fail::Next(format!("không có model {model}")));
                }
                s if s >= 500 && attempt < 2 => tokio::time::sleep(Duration::from_secs(5)).await,
                _ => return Err(Fail::Next(format!("HTTP {status}: {}", text.chars().take(200).collect::<String>()))),
            }
        }
    }

    /// Hỏi theo chuỗi nhà cung cấp. `a.tools` (web_fetch…) chỉ Claude hỗ trợ.
    pub async fn ask(&self, a: Ask<'_>) -> Result<Answer> {
        let mut errors = vec![];
        if a.tools.is_none() {
            for p in &self.providers {
                if self.is_exhausted(&p.name) {
                    continue;
                }
                for _try in 0..2 {
                    match self.call_openai(p, &a).await {
                        Ok(text) => {
                            if let Some(schema) = &a.schema {
                                match extract_json(&text) {
                                    Ok(v) if schema_ok(&v, schema) => {
                                        return Ok(Answer { text: v.to_string(), provider: p.name.clone() });
                                    }
                                    _ => {
                                        tracing::warn!("{}: JSON sai định dạng, thử lại", p.name);
                                        errors.push(format!("{}: JSON sai", p.name));
                                        continue;
                                    }
                                }
                            }
                            return Ok(Answer { text, provider: p.name.clone() });
                        }
                        Err(Fail::Exhausted(why)) => {
                            self.mark_exhausted(&p.name, &why);
                            errors.push(format!("{}: {why}", p.name));
                            break;
                        }
                        Err(Fail::Next(why)) => {
                            tracing::warn!("{}: {why}", p.name);
                            errors.push(format!("{}: {why}", p.name));
                            break;
                        }
                    }
                }
            }
        }
        if self.use_claude && self.has_claude_key {
            let text = self.claude.ask(a).await?;
            return Ok(Answer { text, provider: "Claude".into() });
        }
        if errors.is_empty() {
            bail!("Chưa cấu hình nhà cung cấp AI nào (thêm key Gemini/Groq/OpenRouter hoặc Claude)");
        }
        bail!("Mọi nhà cung cấp AI đều lỗi: {}", errors.join("; "))
    }

    pub async fn ask_json(&self, a: Ask<'_>) -> Result<(Value, String)> {
        let ans = self.ask(a).await?;
        let v = extract_json(&ans.text).map_err(|e| anyhow!("JSON không hợp lệ từ {}: {e}", ans.provider))?;
        Ok((v, ans.provider))
    }

    /// Kiểm tra từng nhà: in tên, model, trạng thái
    pub async fn test_all(&self) -> Vec<(String, String)> {
        let mut out = vec![];
        for p in &self.providers {
            let a = Ask { model: "", system: "Trả lời đúng 1 từ.", user: "Nói: OK".into(), effort: "low", schema: None, tools: None };
            let line = match self.call_openai(p, &a).await {
                Ok(t) => {
                    let m = self.model_for(p).await.unwrap_or_default();
                    format!("✅ {m} → {}", t.chars().take(20).collect::<String>())
                }
                Err(Fail::Exhausted(w)) | Err(Fail::Next(w)) => format!("❌ {w}"),
            };
            out.push((p.name.clone(), line));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_from_fenced_and_think() {
        let v = extract_json("<think>hmm {x}</think>\n```json\n{\"score\": 85, \"fixes\": \"a\"}\n```").unwrap();
        assert_eq!(v["score"], 85);
    }

    #[test]
    fn picks_gemini_flash_stable() {
        let ids: Vec<String> = ["models/gemini-2.0-flash", "models/gemini-2.5-flash", "models/gemini-2.5-flash-lite", "models/gemini-3-flash-preview", "models/text-embedding-004"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(pick_model("https://generativelanguage.googleapis.com/v1beta/openai", &ids).as_deref(), Some("gemini-2.5-flash"));
    }

    #[test]
    fn picks_openrouter_free() {
        let ids: Vec<String> = ["openai/gpt-5", "deepseek/deepseek-chat:free", "meta-llama/llama-3.3-70b-instruct:free"].iter().map(|s| s.to_string()).collect();
        assert_eq!(pick_model("https://openrouter.ai/api/v1", &ids).as_deref(), Some("deepseek/deepseek-chat:free"));
    }
}
