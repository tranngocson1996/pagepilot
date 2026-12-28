//! Bước 1a: gom tin từ RSS, Hacker News, GitHub (repo mới nhiều sao).
use crate::config::Sources;
use futures::future::join_all;
use serde_json::Value;

#[derive(Debug, Clone)]
pub struct Candidate {
    pub url: String,
    pub title: String,
    pub source: String,
    pub summary: String,
}

pub fn strip_html(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            c if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out.replace("&amp;", "&").replace("&quot;", "\"").replace("&#39;", "'").replace("&nbsp;", " ");
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n).collect::<String>() + "…"
    }
}

async fn rss(http: &reqwest::Client, url: &str) -> Vec<Candidate> {
    let bytes = match http.get(url).send().await {
        Ok(r) => match r.bytes().await {
            Ok(b) => b,
            Err(_) => return vec![],
        },
        Err(e) => {
            tracing::warn!("RSS {url} lỗi: {e}");
            return vec![];
        }
    };
    let feed = match feed_rs::parser::parse(&bytes[..]) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("RSS {url} không đọc được: {e}");
            return vec![];
        }
    };
    let src = feed.title.map(|t| t.content).unwrap_or_else(|| url.to_string());
    feed.entries
        .into_iter()
        .take(15)
        .filter_map(|e| {
            let link = e.links.first()?.href.clone();
            let title = e.title.map(|t| t.content).unwrap_or_default();
            let summary = e
                .summary
                .map(|s| s.content)
                .or_else(|| e.content.and_then(|c| c.body))
                .unwrap_or_default();
            Some(Candidate { url: link, title: strip_html(&title), source: src.clone(), summary: truncate(&strip_html(&summary), 300) })
        })
        .collect()
}

async fn hackernews(http: &reqwest::Client, n: usize) -> Vec<Candidate> {
    if n == 0 {
        return vec![];
    }
    let ids: Vec<u64> = match http.get("https://hacker-news.firebaseio.com/v0/topstories.json").send().await {
        Ok(r) => r.json().await.unwrap_or_default(),
        Err(e) => {
            tracing::warn!("Hacker News lỗi: {e}");
            return vec![];
        }
    };
    let futs = ids.into_iter().take(n).map(|id| async move {
        let v: Value = http
            .get(format!("https://hacker-news.firebaseio.com/v0/item/{id}.json"))
            .send()
            .await
            .ok()?
            .json()
            .await
            .ok()?;
        let title = v["title"].as_str()?.to_string();
        let url = v["url"].as_str().map(String::from).unwrap_or(format!("https://news.ycombinator.com/item?id={id}"));
        let score = v["score"].as_i64().unwrap_or(0);
        let comments = v["descendants"].as_i64().unwrap_or(0);
        Some(Candidate { url, title, source: "Hacker News".into(), summary: format!("{score} điểm, {comments} bình luận trên HN") })
    });
    join_all(futs).await.into_iter().flatten().collect()
}

async fn github(http: &reqwest::Client, n: usize, days: i64, token: &str) -> Vec<Candidate> {
    if n == 0 {
        return vec![];
    }
    let since = (chrono::Local::now() - chrono::Duration::days(days)).format("%Y-%m-%d");
    let url = format!("https://api.github.com/search/repositories?q=created:%3E{since}&sort=stars&order=desc&per_page={n}");
    let mut rb = http.get(url).header("Accept", "application/vnd.github+json");
    if !token.is_empty() {
        rb = rb.bearer_auth(token);
    }
    let v: Value = match rb.send().await {
        Ok(r) => r.json().await.unwrap_or(Value::Null),
        Err(e) => {
            tracing::warn!("GitHub lỗi: {e}");
            return vec![];
        }
    };
    v["items"]
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|it| {
                    Some(Candidate {
                        url: it["html_url"].as_str()?.to_string(),
                        title: it["full_name"].as_str()?.to_string(),
                        source: "GitHub (repo mới)".into(),
                        summary: format!(
                            "{} — ⭐{} — {}",
                            it["description"].as_str().unwrap_or(""),
                            it["stargazers_count"].as_i64().unwrap_or(0),
                            it["language"].as_str().unwrap_or("?")
                        ),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

pub async fn collect(http: &reqwest::Client, s: &Sources, gh_token: &str) -> Vec<Candidate> {
    let rss_futs = join_all(s.rss.iter().map(|u| rss(http, u)));
    let (rss_all, hn, gh) = tokio::join!(rss_futs, hackernews(http, s.hackernews_top), github(http, s.github_new_repos, s.github_days, gh_token));
    let mut all: Vec<Candidate> = rss_all.into_iter().flatten().collect();
    all.extend(hn);
    all.extend(gh);
    // bỏ trùng URL
    let mut seen = std::collections::HashSet::new();
    all.retain(|c| !c.title.is_empty() && seen.insert(c.url.clone()));
    all
}
