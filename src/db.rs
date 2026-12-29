use anyhow::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;
use std::sync::Mutex;

pub struct Db(Mutex<Connection>);

#[derive(Debug, Clone)]
pub struct Post {
    pub id: i64,
    pub source_url: String,
    pub source_title: String,
    pub angle: String,
    pub notes: String,
    pub body: String,
    pub image_path: String,
    pub score: i64,
    pub status: String,
    pub tg_msg_id: Option<i64>,
    /// Các link nguồn, mỗi dòng 1 link
    pub sources: String,
}

impl Post {
    /// Đường dẫn ảnh (bài có thể nhiều ảnh, lưu mỗi dòng 1 đường dẫn)
    pub fn images(&self) -> Vec<std::path::PathBuf> {
        self.image_path.lines().filter(|l| !l.trim().is_empty()).map(std::path::PathBuf::from).collect()
    }
}

fn now() -> String {
    chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string()
}

impl Db {
    pub fn open(path: &Path) -> Result<Self> {
        let c = Connection::open(path)?;
        c.execute_batch(
            "PRAGMA journal_mode=WAL;
             CREATE TABLE IF NOT EXISTS seen(url TEXT PRIMARY KEY, title TEXT, at TEXT);
             CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT);
             CREATE TABLE IF NOT EXISTS posts(
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                created_at TEXT, source_url TEXT, source_title TEXT, angle TEXT, notes TEXT,
                body TEXT, image_path TEXT, score INTEGER, rounds INTEGER,
                status TEXT, fb_id TEXT, tg_msg_id INTEGER, published_at TEXT);",
        )?;
        // cột thêm ở bản sau — lỗi "duplicate column" khi đã có thì bỏ qua
        let _ = c.execute("ALTER TABLE posts ADD COLUMN sources TEXT", []);
        let _ = c.execute("ALTER TABLE posts ADD COLUMN llm TEXT", []);
        let _ = c.execute("ALTER TABLE posts ADD COLUMN approved_at TEXT", []);
        let _ = c.execute("ALTER TABLE posts ADD COLUMN score_log TEXT", []);
        c.execute_batch(
            "CREATE TABLE IF NOT EXISTS seen_ids(kind TEXT, id TEXT, at TEXT, PRIMARY KEY(kind, id));
             CREATE TABLE IF NOT EXISTS interactions(
                id INTEGER PRIMARY KEY AUTOINCREMENT, created_at TEXT, kind TEXT, target TEXT,
                who TEXT, text TEXT, reply TEXT, status TEXT, reason TEXT, tg_msg_id INTEGER, context TEXT);
             CREATE TABLE IF NOT EXISTS radar_hits(
                id INTEGER PRIMARY KEY AUTOINCREMENT, created_at TEXT, label TEXT, url TEXT, title TEXT, summary TEXT, tg_msg_id INTEGER);",
        )?;
        Ok(Self(Mutex::new(c)))
    }

    pub fn is_seen(&self, url: &str) -> bool {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT 1 FROM seen WHERE url=?1", [url], |_| Ok(()))
            .optional()
            .ok()
            .flatten()
            .is_some()
    }

    pub fn mark_seen(&self, url: &str, title: &str) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute("INSERT OR IGNORE INTO seen(url,title,at) VALUES(?1,?2,?3)", params![url, title, now()])?;
        Ok(())
    }

    pub fn recent_titles(&self, n: i64) -> Vec<String> {
        let c = self.0.lock().unwrap();
        let mut st = match c.prepare("SELECT source_title FROM posts ORDER BY id DESC LIMIT ?1") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map([n], |r| r.get::<_, String>(0))
            .map(|it| it.filter_map(|x| x.ok()).collect())
            .unwrap_or_default()
    }

    pub fn get_setting(&self, key: &str) -> Option<String> {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT value FROM settings WHERE key=?1", [key], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute("INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2", [key, value])?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_post(&self, source_url: &str, source_title: &str, angle: &str, notes: &str, body: &str, image: &str, score: i64, rounds: u32, sources: &str, llm: &str) -> Result<i64> {
        let c = self.0.lock().unwrap();
        c.execute(
            "INSERT INTO posts(created_at,source_url,source_title,angle,notes,body,image_path,score,rounds,status,sources,llm)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,'draft',?10,?11)",
            params![now(), source_url, source_title, angle, notes, body, image, score, rounds, sources, llm],
        )?;
        Ok(c.last_insert_rowid())
    }

    pub fn update_draft(&self, id: i64, body: &str, image: &str, score: i64, rounds: u32) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute(
            "UPDATE posts SET body=?2, image_path=?3, score=?4, rounds=?5, status='draft' WHERE id=?1",
            params![id, body, image, score, rounds],
        )?;
        Ok(())
    }

    pub fn set_status(&self, id: i64, status: &str) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute("UPDATE posts SET status=?2 WHERE id=?1", params![id, status])?;
        Ok(())
    }

    /// Chuyển trạng thái chỉ khi đang ở `from` — chặn bấm duyệt 2 lần
    pub fn transition(&self, id: i64, from: &str, to: &str) -> Result<bool> {
        let c = self.0.lock().unwrap();
        let n = c.execute("UPDATE posts SET status=?3 WHERE id=?1 AND status=?2", params![id, from, to])?;
        Ok(n == 1)
    }

    pub fn set_published(&self, id: i64, fb_id: &str) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute(
            "UPDATE posts SET status='published', fb_id=?2, published_at=?3 WHERE id=?1",
            params![id, fb_id, now()],
        )?;
        Ok(())
    }

    /// Duyệt: bài nháp/chờ duyệt → "approved" (vào hàng chờ đăng)
    pub fn approve(&self, id: i64) -> Result<bool> {
        let c = self.0.lock().unwrap();
        let n = c.execute(
            "UPDATE posts SET status='approved', approved_at=?2 WHERE id=?1 AND status IN ('draft','pending')",
            params![id, now()],
        )?;
        Ok(n == 1)
    }

    /// Hàng chờ đăng: bài đã duyệt, cũ trước
    pub fn queue(&self) -> Vec<(i64, String)> {
        let c = self.0.lock().unwrap();
        let mut st = match c.prepare("SELECT id, source_title FROM posts WHERE status='approved' ORDER BY approved_at, id") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map(|it| it.filter_map(|x| x.ok()).collect()).unwrap_or_default()
    }

    /// Bài chưa đăng còn dùng được (đã duyệt + đang chờ duyệt + nháp)
    pub fn unpublished_count(&self) -> usize {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT COUNT(*) FROM posts WHERE status IN ('approved','pending','draft')", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize
    }

    pub fn pending_count(&self) -> usize {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT COUNT(*) FROM posts WHERE status='pending'", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize
    }

    pub fn set_images(&self, id: i64, images: &str) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute("UPDATE posts SET image_path=?2 WHERE id=?1", params![id, images])?;
        Ok(())
    }

    pub fn set_tg_msg(&self, id: i64, msg: i64) -> Result<()> {
        let c = self.0.lock().unwrap();
        c.execute("UPDATE posts SET tg_msg_id=?2 WHERE id=?1", params![id, msg])?;
        Ok(())
    }

    fn row(r: &rusqlite::Row) -> rusqlite::Result<Post> {
        Ok(Post {
            id: r.get(0)?,
            source_url: r.get(1)?,
            source_title: r.get(2)?,
            angle: r.get(3)?,
            notes: r.get(4)?,
            body: r.get(5)?,
            image_path: r.get(6)?,
            score: r.get(7)?,
            status: r.get(8)?,
            tg_msg_id: r.get(9)?,
            sources: r.get::<_, Option<String>>(10)?.unwrap_or_default(),
        })
    }

    const COLS: &'static str = "id,source_url,source_title,angle,notes,body,image_path,score,status,tg_msg_id,sources";

    pub fn get_post(&self, id: i64) -> Result<Option<Post>> {
        let c = self.0.lock().unwrap();
        Ok(c.query_row(&format!("SELECT {} FROM posts WHERE id=?1", Self::COLS), [id], Self::row).optional()?)
    }

    pub fn post_by_tg_msg(&self, msg: i64) -> Result<Option<Post>> {
        let c = self.0.lock().unwrap();
        Ok(c.query_row(&format!("SELECT {} FROM posts WHERE tg_msg_id=?1", Self::COLS), [msg], Self::row).optional()?)
    }

    /// Danh sách bài (mới trước) dạng JSON cho giao diện
    pub fn list_posts(&self, limit: i64) -> Result<Vec<serde_json::Value>> {
        let c = self.0.lock().unwrap();
        let mut st = c.prepare("SELECT id, source_title, score, status, created_at, COALESCE(llm,'') FROM posts ORDER BY id DESC LIMIT ?1")?;
        let rows = st
            .query_map([limit], |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "score": r.get::<_, i64>(2)?,
                    "status": r.get::<_, String>(3)?, "created": r.get::<_, String>(4)?, "llm": r.get::<_, String>(5)?,
                }))
            })?
            .filter_map(|x| x.ok())
            .collect();
        Ok(rows)
    }

    /// Chi tiết 1 bài dạng JSON
    pub fn post_json(&self, id: i64) -> Result<serde_json::Value> {
        let c = self.0.lock().unwrap();
        Ok(c.query_row(
            "SELECT id, source_title, score, status, created_at, body, COALESCE(sources, source_url), COALESCE(llm,''), COALESCE(rounds,0), COALESCE(fb_id,''), COALESCE(published_at,''), COALESCE(score_log,'') FROM posts WHERE id=?1",
            [id],
            |r| {
                Ok(serde_json::json!({
                    "id": r.get::<_, i64>(0)?, "title": r.get::<_, String>(1)?, "score": r.get::<_, i64>(2)?,
                    "status": r.get::<_, String>(3)?, "created": r.get::<_, String>(4)?, "body": r.get::<_, String>(5)?,
                    "sources": r.get::<_, String>(6)?.lines().filter(|l| !l.is_empty()).collect::<Vec<_>>(),
                    "llm": r.get::<_, String>(7)?, "rounds": r.get::<_, i64>(8)?, "fb_id": r.get::<_, String>(9)?,
                    "published_at": r.get::<_, String>(10)?,
                    "score_log": r.get::<_, String>(11)?,
                }))
            },
        )?)
    }

    // ---------- đánh dấu đã xử lý (tin nhắn, bình luận, mục radar…) ----------
    pub fn seen_id(&self, kind: &str, id: &str) -> bool {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT 1 FROM seen_ids WHERE kind=?1 AND id=?2", [kind, id], |_| Ok(())).optional().ok().flatten().is_some()
    }

    pub fn mark_id(&self, kind: &str, id: &str) {
        let c = self.0.lock().unwrap();
        let _ = c.execute("INSERT OR IGNORE INTO seen_ids(kind,id,at) VALUES(?1,?2,?3)", params![kind, id, now()]);
    }

    // ---------- lịch sử chăm khách ----------
    #[allow(clippy::too_many_arguments)]
    pub fn add_interaction(&self, kind: &str, target: &str, who: &str, text: &str, reply: &str, status: &str, reason: &str, context: &str) -> i64 {
        let c = self.0.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO interactions(created_at,kind,target,who,text,reply,status,reason,context) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![now(), kind, target, who, text, reply, status, reason, context],
        );
        c.last_insert_rowid()
    }

    pub fn set_interaction(&self, id: i64, status: &str, reply: Option<&str>) {
        let c = self.0.lock().unwrap();
        let _ = match reply {
            Some(r) => c.execute("UPDATE interactions SET status=?2, reply=?3 WHERE id=?1", params![id, status, r]),
            None => c.execute("UPDATE interactions SET status=?2 WHERE id=?1", params![id, status]),
        };
    }

    pub fn set_interaction_tg(&self, id: i64, tg: i64) {
        let c = self.0.lock().unwrap();
        let _ = c.execute("UPDATE interactions SET tg_msg_id=?2 WHERE id=?1", params![id, tg]);
    }

    /// (id, kind, target, text, reply, status)
    pub fn interaction(&self, id: i64) -> Option<(i64, String, String, String, String, String)> {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT id,COALESCE(kind,''),COALESCE(target,''),COALESCE(text,''),COALESCE(reply,''),COALESCE(status,'') FROM interactions WHERE id=?1", [id], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?))
        })
        .optional()
        .ok()
        .flatten()
    }

    pub fn interaction_by_tg(&self, tg: i64) -> Option<i64> {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT id FROM interactions WHERE tg_msg_id=?1", [tg], |r| r.get(0)).optional().ok().flatten()
    }

    pub fn list_interactions(&self, limit: i64) -> Vec<serde_json::Value> {
        let c = self.0.lock().unwrap();
        let Ok(mut st) = c.prepare("SELECT id,COALESCE(created_at,''),COALESCE(kind,''),COALESCE(who,''),COALESCE(text,''),COALESCE(reply,''),COALESCE(status,''),COALESCE(reason,'') FROM interactions ORDER BY id DESC LIMIT ?1") else { return vec![] };
        st.query_map([limit], |r| {
            Ok(serde_json::json!({"id": r.get::<_, i64>(0)?, "created": r.get::<_, String>(1)?, "kind": r.get::<_, String>(2)?,
                "who": r.get::<_, String>(3)?, "text": r.get::<_, String>(4)?, "reply": r.get::<_, String>(5)?,
                "status": r.get::<_, String>(6)?, "reason": r.get::<_, String>(7)?}))
        })
        .map(|it| it.filter_map(|x| x.ok()).collect())
        .unwrap_or_default()
    }

    // ---------- radar ----------
    pub fn add_radar_hit(&self, label: &str, url: &str, title: &str, summary: &str) -> i64 {
        let c = self.0.lock().unwrap();
        let _ = c.execute(
            "INSERT INTO radar_hits(created_at,label,url,title,summary) VALUES(?1,?2,?3,?4,?5)",
            params![now(), label, url, title, summary],
        );
        c.last_insert_rowid()
    }

    /// Bài do app viết, tìm theo id bài trên Facebook → (nội dung, ghi chú nguồn, link nguồn)
    pub fn post_by_fb_id(&self, fb_id: &str) -> Option<(String, String, String)> {
        let c = self.0.lock().unwrap();
        let tail = fb_id.rsplit('_').next().unwrap_or(fb_id).to_string();
        c.query_row(
            "SELECT COALESCE(body,''),COALESCE(notes,''),COALESCE(sources,source_url,'') FROM posts WHERE fb_id=?1 OR fb_id LIKE ?2 ORDER BY id DESC LIMIT 1",
            params![fb_id, format!("%_{tail}")],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .ok()
        .flatten()
    }

    pub fn set_score_log(&self, id: i64, log: &str) {
        let _ = self.0.lock().unwrap().execute("UPDATE posts SET score_log=?2 WHERE id=?1", params![id, log]);
    }

    pub fn score_log(&self, id: i64) -> String {
        self.0.lock().unwrap().query_row("SELECT COALESCE(score_log,'') FROM posts WHERE id=?1", [id], |r| r.get(0)).unwrap_or_default()
    }

    /// (nội dung, ghi chú nguồn, link nguồn) theo id bài trong app
    pub fn post_material(&self, id: i64) -> Option<(String, String, String)> {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT COALESCE(body,''),COALESCE(notes,''),COALESCE(sources,source_url,'') FROM posts WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .optional()
            .ok()
            .flatten()
    }

    pub fn radar_hit(&self, id: i64) -> Option<(String, String, String)> {
        let c = self.0.lock().unwrap();
        c.query_row("SELECT label,url,title FROM radar_hits WHERE id=?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).optional().ok().flatten()
    }

    pub fn list_radar_hits(&self, limit: i64) -> Vec<serde_json::Value> {
        let c = self.0.lock().unwrap();
        let Ok(mut st) = c.prepare("SELECT id,COALESCE(created_at,''),COALESCE(label,''),COALESCE(url,''),COALESCE(title,''),COALESCE(summary,'') FROM radar_hits ORDER BY id DESC LIMIT ?1") else { return vec![] };
        st.query_map([limit], |r| {
            Ok(serde_json::json!({"id": r.get::<_, i64>(0)?, "created": r.get::<_, String>(1)?, "label": r.get::<_, String>(2)?,
                "url": r.get::<_, String>(3)?, "title": r.get::<_, String>(4)?, "summary": r.get::<_, String>(5)?}))
        })
        .map(|it| it.filter_map(|x| x.ok()).collect())
        .unwrap_or_default()
    }

    pub fn stats(&self) -> (i64, i64, i64) {
        let c = self.0.lock().unwrap();
        let q = |s: &str| c.query_row(s, [], |r| r.get::<_, i64>(0)).unwrap_or(0);
        (
            q("SELECT COUNT(*) FROM posts WHERE status='published'"),
            q("SELECT COUNT(*) FROM posts WHERE status='pending'"),
            q("SELECT COUNT(*) FROM posts WHERE status='published' AND published_at >= date('now','localtime')"),
        )
    }
}
