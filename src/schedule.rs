//! Lịch đăng. Chế độ "random": mỗi ngày tự bốc N giờ ngẫu nhiên trong khung giờ,
//! cách nhau tối thiểu `min_gap_minutes`, lẻ phút (không tròn :00/:30) để tránh lịch máy móc.
//! Kế hoạch mỗi ngày lưu trong DB (`plan:YYYY-MM-DD`) nên khởi động lại không bốc lại.
use crate::config::Page;
use crate::db::Db;
use chrono::{Local, NaiveDate, NaiveTime, Timelike};
use rand::Rng;

fn parse_hm(s: &str) -> Option<u32> {
    let t = NaiveTime::parse_from_str(s.trim(), "%H:%M").ok()?;
    Some(t.hour() * 60 + t.minute())
}

pub fn fmt_hm(m: u32) -> String {
    format!("{:02}:{:02}", m / 60, m % 60)
}

/// Bốc `n` mốc phút trong [start, end): chia đều khung thành n đoạn, mỗi đoạn lấy 1 điểm ngẫu nhiên
/// cách mép đoạn ≥ gap/2 → hai bài liền nhau luôn cách ≥ gap, mà vẫn rải tự nhiên.
pub fn random_slots(start: u32, end: u32, n: u32, gap: u32, rng: &mut impl Rng) -> Vec<u32> {
    if n == 0 || end <= start {
        return vec![];
    }
    let span = end - start;
    // khung quá hẹp thì giảm số bài cho đủ khoảng cách
    let n = n.min((span / (gap.max(1) + 1)).max(1));
    let seg = span / n;
    let margin = (gap / 2).min(seg.saturating_sub(1) / 2);
    let mut out: Vec<u32> = (0..n)
        .map(|i| {
            let lo = start + i * seg + margin;
            let hi = (start + (i + 1) * seg).saturating_sub(margin).max(lo + 1);
            rng.gen_range(lo..hi)
        })
        .collect();
    out.sort_unstable();
    out
}

fn signature(p: &Page) -> String {
    if p.schedule_mode == "fixed" {
        format!("fixed:{}", p.post_times.join(","))
    } else {
        format!("random:{}:{}-{}:{}", p.posts_per_day, p.window_start, p.window_end, p.min_gap_minutes)
    }
}

/// Kế hoạch (phút trong ngày) cho `day`. Tạo mới nếu chưa có hoặc cấu hình đã đổi.
/// Nếu tạo giữa ngày hôm nay thì chỉ bốc trong phần khung giờ còn lại.
pub fn plan_for(db: &Db, p: &Page, day: NaiveDate) -> Vec<u32> {
    let key = format!("plan:{day}");
    let sig = signature(p);
    if let Some(v) = db.get_setting(&key) {
        if let Some((s, times)) = v.split_once('|') {
            if s == sig {
                return times.split(',').filter_map(parse_hm).collect();
            }
        }
    }
    let slots: Vec<u32> = if p.schedule_mode == "fixed" {
        let mut v: Vec<u32> = p.post_times.iter().filter_map(|t| parse_hm(t)).collect();
        v.sort_unstable();
        v
    } else {
        let (Some(mut start), Some(end)) = (parse_hm(&p.window_start), parse_hm(&p.window_end)) else {
            tracing::warn!("Khung giờ sai định dạng HH:MM");
            return vec![];
        };
        let now = Local::now();
        if day == now.date_naive() {
            start = start.max(now.hour() * 60 + now.minute() + 5);
        }
        random_slots(start, end, p.posts_per_day, p.min_gap_minutes, &mut rand::thread_rng())
    };
    let joined = slots.iter().map(|m| fmt_hm(*m)).collect::<Vec<_>>().join(",");
    let _ = db.set_setting(&key, &format!("{sig}|{joined}"));
    if p.schedule_mode != "fixed" {
        tracing::info!("Lịch ngẫu nhiên ngày {day}: {joined}");
    }
    slots
}

fn fired(db: &Db, day: NaiveDate) -> Vec<u32> {
    db.get_setting(&format!("fired:{day}"))
        .map(|v| v.split(',').filter_map(parse_hm).collect())
        .unwrap_or_default()
}

fn mark_fired(db: &Db, day: NaiveDate, m: u32) {
    let mut f = fired(db, day);
    f.push(m);
    let v = f.iter().map(|x| fmt_hm(*x)).collect::<Vec<_>>().join(",");
    let _ = db.set_setting(&format!("fired:{day}"), &v);
}

pub enum Due {
    /// Đến giờ đăng
    Run(String),
    /// Bỏ qua vì trễ quá lâu (máy ngủ/tắt)
    Skip(String),
}

/// Kiểm tra mốc đến hạn. Gọi định kỳ (30 giây/lần) — dựa trên giờ thực nên máy ngủ dậy vẫn đúng.
pub fn check_due(db: &Db, p: &Page) -> Option<Due> {
    let now = Local::now();
    let day = now.date_naive();
    let cur = now.hour() * 60 + now.minute();
    let done = fired(db, day);
    let slot = plan_for(db, p, day).into_iter().find(|m| *m <= cur && !done.contains(m))?;
    mark_fired(db, day, slot);
    if cur - slot > 120 {
        Some(Due::Skip(fmt_hm(slot)))
    } else {
        Some(Due::Run(fmt_hm(slot)))
    }
}

/// Mốc kế tiếp (để hiển thị)
pub fn next_slot(db: &Db, p: &Page) -> Option<String> {
    let now = Local::now();
    let day = now.date_naive();
    let cur = now.hour() * 60 + now.minute();
    let done = fired(db, day);
    if let Some(m) = plan_for(db, p, day).into_iter().find(|m| *m > cur && !done.contains(m)) {
        return Some(format!("{} hôm nay", fmt_hm(m)));
    }
    let tomorrow = day.succ_opt()?;
    plan_for(db, p, tomorrow).first().map(|m| format!("{} ngày mai", fmt_hm(*m)))
}

/// Đến giờ viết lô hôm nay chưa (mỗi ngày 1 lần; máy ngủ lỡ giờ thì chạy khi thức dậy, trước nửa đêm)
pub fn batch_due(db: &Db, p: &Page) -> bool {
    if !p.batch_mode {
        return false;
    }
    let Some(at) = parse_hm(&p.batch_time) else { return false };
    let now = Local::now();
    let cur = now.hour() * 60 + now.minute();
    let key = format!("batch:{}", now.date_naive());
    if cur < at || db.get_setting(&key).is_some() {
        return false;
    }
    let _ = db.set_setting(&key, &fmt_hm(cur));
    true
}

/// Các khung giờ đăng sắp tới (hôm nay còn lại + ngày mai), dạng ("hôm nay"/"ngày mai", "HH:MM")
pub fn upcoming(db: &Db, p: &Page) -> Vec<(String, String)> {
    let now = Local::now();
    let day = now.date_naive();
    let cur = now.hour() * 60 + now.minute();
    let done = fired(db, day);
    let mut out: Vec<(String, String)> =
        plan_for(db, p, day).into_iter().filter(|m| *m > cur && !done.contains(m)).map(|m| ("hôm nay".to_string(), fmt_hm(m))).collect();
    if let Some(t) = day.succ_opt() {
        out.extend(plan_for(db, p, t).into_iter().map(|m| ("ngày mai".to_string(), fmt_hm(m))));
    }
    out
}

pub fn today_summary(db: &Db, p: &Page) -> String {
    let day = Local::now().date_naive();
    let done = fired(db, day);
    plan_for(db, p, day)
        .iter()
        .map(|m| if done.contains(m) { format!("{}✓", fmt_hm(*m)) } else { fmt_hm(*m) })
        .collect::<Vec<_>>()
        .join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    #[test]
    fn slots_respect_gap_and_window() {
        for seed in 0..500 {
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
            let s = random_slots(7 * 60, 22 * 60, 4, 90, &mut rng);
            assert_eq!(s.len(), 4);
            assert!(s.iter().all(|m| *m >= 7 * 60 && *m < 22 * 60));
            assert!(s.windows(2).all(|w| w[1] - w[0] >= 90), "seed {seed}: {s:?}");
        }
    }

    #[test]
    fn narrow_window_reduces_count() {
        for seed in 0..200 {
            let mut rng = rand::rngs::StdRng::seed_from_u64(seed);
            let s = random_slots(20 * 60, 22 * 60, 5, 30, &mut rng);
            assert_eq!(s.len(), 3);
            assert!(s.windows(2).all(|w| w[1] - w[0] >= 30), "seed {seed}: {s:?}");
        }
    }

    #[test]
    fn differs_day_to_day() {
        let mut rng = rand::thread_rng();
        let a = random_slots(420, 1320, 3, 90, &mut rng);
        let b = random_slots(420, 1320, 3, 90, &mut rng);
        let c = random_slots(420, 1320, 3, 90, &mut rng);
        assert!(a != b || b != c);
    }
}
