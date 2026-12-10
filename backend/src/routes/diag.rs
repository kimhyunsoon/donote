//! 화면이 보낸 진단 기록. 저장하지 않고 서버 로그에만 남긴다
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{Map, Value, json};

use crate::core::app::{HResult, Reply, Req, Routes, require_auth};

/// 한 번에 받는 기록
const PER_CALL: usize = 20;
/// 사용자마다 한 시간에 남기는 기록
const PER_HOUR: usize = 100;
/// 기록 하나의 키
const KEYS: usize = 16;
/// 글 값의 길이
const TEXT: usize = 300;
const HOUR: Duration = Duration::from_secs(3600);

static LEFT: Mutex<Option<HashMap<i64, (Instant, usize)>>> = Mutex::new(None);

fn cut(s: &str, max: usize) -> String {
    let one: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    match one.char_indices().nth(max) {
        Some((i, _)) => format!("{}...", &one[..i]),
        None => one,
    }
}

/// 기록 하나를 한 줄로. 키는 짧은 영문만, 값은 글자와 수와 참거짓만 남긴다
pub fn line(entry: &Value) -> Option<String> {
    let Value::Object(m) = entry else {
        return None;
    };
    let mut out = Map::new();
    for (k, v) in m.iter().take(KEYS) {
        if k.is_empty() || k.len() > 20 || !k.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        let v = match v {
            Value::String(s) => json!(cut(s, TEXT)),
            Value::Number(_) | Value::Bool(_) => v.clone(),
            _ => continue,
        };
        out.insert(k.clone(), v);
    }
    (!out.is_empty()).then(|| Value::Object(out).to_string())
}

/// 이 사용자가 지금 남길 수 있는 수
fn allow(user: i64, want: usize, now: Instant) -> usize {
    let mut left = LEFT.lock().unwrap_or_else(|e| e.into_inner());
    let map = left.get_or_insert_with(HashMap::new);
    map.retain(|_, (from, _)| now.duration_since(*from) < HOUR);
    let (_, used) = map.entry(user).or_insert((now, 0));
    let n = want.min(PER_HOUR.saturating_sub(*used));
    *used += n;
    n
}

/// `{entries: [기록]}`
async fn take(req: Req) -> HResult {
    let Some(Value::Array(list)) = req.body().and_then(|b| b.get("entries").cloned()) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let user = req.user_id().unwrap_or(0);
    let lines: Vec<String> = list.iter().take(PER_CALL).filter_map(line).collect();
    let n = allow(user, lines.len(), Instant::now());
    let ua = cut(req.header("user-agent").unwrap_or(""), 160);
    for l in &lines[..n] {
        tracing::warn!(target: "diag", "diag user={user} ua=\"{ua}\" {l}");
    }
    Ok(Reply::ok(json!({ "ok": true })))
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("POST", "", "/api/diag", auth, take);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_only_short_plain_values() {
        let e = json!({ "kind": "error", "msg": "a\nb", "n": 3, "ok": true, "obj": { "x": 1 }, "bad key": "x" });
        assert_eq!(
            line(&e).unwrap(),
            r#"{"kind":"error","msg":"a b","n":3,"ok":true}"#
        );
        let long = "가".repeat(400);
        let l = line(&json!({ "msg": long })).unwrap();
        assert!(l.chars().count() < 320 && l.contains("..."));
        assert_eq!(line(&json!("x")), None);
        assert_eq!(line(&json!({ "obj": [] })), None);
    }

    #[test]
    fn each_user_has_an_hourly_limit() {
        let t = Instant::now();
        assert_eq!(allow(-7, 60, t), 60);
        assert_eq!(allow(-7, 60, t), 40);
        assert_eq!(allow(-7, 1, t), 0);
        assert_eq!(allow(-8, 1, t), 1);
        assert_eq!(allow(-7, 5, t + HOUR), 5);
    }
}
