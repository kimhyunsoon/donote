use std::sync::LazyLock;

use chrono::{NaiveDate, NaiveTime};
use regex::Regex;
use serde_json::Value;

static DATE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^([0-9]{4})-([0-9]{2})-([0-9]{2})(?:T([0-9]{2}):([0-9]{2}))?$").unwrap()
});
static ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z]_[a-z0-9]{1,20}$").unwrap());

pub const DATE_HELP: &str = "2026-12-01 또는 2026-12-01T13:00 모양의 실제 날짜여야 해요";

/// 날짜(`2026-12-01`) 또는 한국 시각(`2026-12-01T13:00`). 초와 시간대는 적지 않는다
pub fn is_date(s: &str) -> bool {
    let Some(c) = DATE.captures(s) else {
        return false;
    };
    let n = |i: usize| c[i].parse::<u32>().unwrap_or(0);
    let day = NaiveDate::from_ymd_opt(n(1) as i32, n(2), n(3)).is_some();
    let time = c.get(4).is_none() || NaiveTime::from_hms_opt(n(4), n(5), 0).is_some();
    day && time
}

pub fn has_time(s: &str) -> bool {
    s.len() > 10
}

pub fn is_id(s: &str, prefix: char) -> bool {
    s.starts_with(prefix) && ID.is_match(s)
}

pub fn is_web_url(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    let host = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"));
    host.is_some_and(|h| !h.is_empty() && !h.starts_with('/'))
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// 화면의 수(JS Number)와 어긋나지 않는 정수
pub fn safe_integer(v: &Value) -> Option<i64> {
    const MAX: i64 = 9_007_199_254_740_991;
    v.as_i64().filter(|n| (-MAX..=MAX).contains(n))
}

/// 숫자 열의 소수 자리 수 상한
pub const DECIMALS: i32 = 6;

/// 숫자 열의 값. 화면의 수(JS Number)와 어긋나지 않는 정수이거나 소수 6자리까지의 수
pub fn number(v: &Value) -> bool {
    if safe_integer(v).is_some() {
        return true;
    }
    let Some(n) = v.as_f64().filter(|n| n.is_finite()) else {
        return false;
    };
    let scaled = n * 10f64.powi(DECIMALS);
    n.abs() < 1e15 && (scaled - scaled.round()).abs() < 1e-6
}

/// 오류 문장에 넣을 값. 길면 자른다
pub fn show(v: &Value) -> String {
    let s = v.to_string();
    if s.chars().count() > 60 {
        format!("{}...", s.chars().take(60).collect::<String>())
    } else {
        s
    }
}

/// 한 줄 글자. 앞뒤 빈칸을 뗀다
pub fn line(v: Option<&Value>, max: usize) -> Option<String> {
    let s = v?.as_str()?.trim();
    (s.chars().count() <= max && !s.chars().any(char::is_control)).then(|| s.to_string())
}
