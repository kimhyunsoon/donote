//! 읽기 기록과 쓰임 신호. 사람이 기억을 고치지 않으므로 어떤 기억이 읽혔고 어떤 찾기가 빗나갔는지가
//! 정리와 개선의 근거다
use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{Duration, NaiveDate, Utc};
use rusqlite::Connection;
use serde_json::{Map, Value, json};

use super::body;
use super::store::{self, Result, Who};
use crate::core::dates::TZ;
use crate::core::db::{self, Row};
use crate::params;

/// 읽기 기록을 두는 날수
const KEEP_DAYS: i64 = 90;
/// 인자 하나를 남기는 길이
const ARG_MAX: usize = 100;
/// 한 줄에 남기는 기억 id 수
const IDS_MAX: usize = 100;
const DAYS_DEFAULT: i64 = 7;
const DAYS_MAX: i64 = 90;
const MISSED_SHOWN: usize = 30;
const TOP_SHOWN: usize = 20;
const UNREAD_SHOWN: usize = 50;
/// 계층마다 쓰임을 싣는 기억 수
const LAYER_SHOWN: usize = 30;
/// 사용자가 AI 를 바로잡은 일을 남긴 개선 후보의 찾기 낱말과 단계
pub const CORRECT_KEY: &str = "바로잡기";
const STAGES: [&str; 3] = ["따르기", "떠올리기", "남기기"];

/// 읽기 도구 호출 하나
pub struct Read<'a> {
    pub tool: &'a str,
    /// 남길 인자(글과 참거짓만, 길면 자른다)
    pub args: Value,
    /// 찾기 낱말 수. 낱말 없이 거르기만 했으면 0
    pub words: i64,
    pub ids: Vec<String>,
    pub total: Option<i64>,
    pub full: Option<i64>,
}

fn kst(at: chrono::DateTime<Utc>) -> String {
    at.with_timezone(&TZ)
        .format("%Y-%m-%dT%H:%M:%S")
        .to_string()
}

fn ago(days: i64) -> String {
    kst(Utc::now() - Duration::days(days))
}

/// 인자 중 남길 칸만 골라 짧게
pub fn picked(args: &Value, fields: &[&str]) -> Value {
    let mut out = Map::new();
    for f in fields {
        match args.get(*f) {
            Some(Value::String(x)) if !x.is_empty() => {
                out.insert(
                    (*f).into(),
                    json!(x.chars().take(ARG_MAX).collect::<String>()),
                );
            }
            Some(v @ (Value::Bool(_) | Value::Number(_))) => {
                out.insert((*f).into(), v.clone());
            }
            _ => {}
        }
    }
    Value::Object(out)
}

/// 남기기가 실패해도 도구 결과는 그대로 준다
pub fn record(c: &Connection, who: Who, r: &Read) {
    let ids: Vec<&String> = r.ids.iter().take(IDS_MAX).collect();
    let saved = db::run(
        c,
        "INSERT INTO pv_reads (user_id, key_id, tool, args, words, ids, total, full, at) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
        params![
            who.user,
            who.key,
            r.tool,
            r.args.to_string(),
            r.words,
            json!(ids).to_string(),
            r.total,
            r.full,
            kst(Utc::now())
        ],
    )
    .and_then(|_| {
        db::run(
            c,
            "DELETE FROM pv_reads WHERE at < ?",
            params![ago(KEEP_DAYS)],
        )
    });
    if let Err(e) = saved {
        tracing::error!("pensieve read log: {e}");
    }
}

/// 쓰는 Pensieve 도구. 연결 기다림을 읽기와 쓰기로 나눠 본다
const WRITE_TOOLS: [&str; 7] = [
    "pensieve_write",
    "pensieve_link",
    "pensieve_retire",
    "pensieve_extend",
    "pensieve_forget",
    "pensieve_cursor_set",
    "pensieve_setup",
];
/// 연결 기다림 p95 가 이 값(ms) 이상인 날을 따로 센다. 이어지면 Pensieve 전용 읽기 연결을 검토한다
const WAIT_SLOW_MS: f64 = 50.0;

/// 도구 하나가 DB 연결을 기다린 시간과 쥔 시간. 남기기가 실패해도 도구 결과는 그대로 준다
pub fn waited(c: &Connection, tool: &str, wait: std::time::Duration, held: std::time::Duration) {
    let saved = db::run(
        c,
        "INSERT INTO pv_waits (tool, wait_us, held_us, at) VALUES (?, ?, ?, ?)",
        params![
            tool,
            wait.as_micros() as i64,
            held.as_micros() as i64,
            kst(Utc::now())
        ],
    )
    .and_then(|_| {
        db::run(
            c,
            "DELETE FROM pv_waits WHERE at < ?",
            params![ago(KEEP_DAYS)],
        )
    });
    if let Err(e) = saved {
        tracing::error!("pensieve wait log: {e}");
    }
}

/// ms 를 소수 한 자리로. 글로 보낸 결과를 다시 읽어도 같은 값이 되도록 정수는 정수로 준다
fn ms_value(x: f64) -> Value {
    let x = (x * 10.0).round() / 10.0;
    if x.fract() == 0.0 {
        json!(x as i64)
    } else {
        json!(x)
    }
}

/// 정렬된 값의 p 분위(ms)
fn quantile(sorted: &[f64], p: f64) -> Value {
    if sorted.is_empty() {
        return json!(0);
    }
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    ms_value(sorted[i])
}

/// 기간 안의 연결 기다림: 읽기와 쓰기마다 횟수, 기다림 p50, p95, 가장 긴 것, 쥔 시간 p95, 날마다 기다림 p95
fn waits(c: &Connection, since: &str) -> Result<Value> {
    let rows = db::all(
        c,
        "SELECT tool, wait_us, held_us, substr(at, 1, 10) AS day FROM pv_waits WHERE at >= ? ORDER BY id",
        params![since],
    )?;
    let ms = |r: &Row, k: &str| db::int(r, k).unwrap_or(0) as f64 / 1000.0;
    let mut out = Map::new();
    for (name, write) in [("read", false), ("write", true)] {
        let part: Vec<&Row> = rows
            .iter()
            .filter(|r| WRITE_TOOLS.contains(&text(r, "tool")) == write)
            .collect();
        let mut wait: Vec<f64> = part.iter().map(|r| ms(r, "wait_us")).collect();
        let mut held: Vec<f64> = part.iter().map(|r| ms(r, "held_us")).collect();
        wait.sort_by(f64::total_cmp);
        held.sort_by(f64::total_cmp);
        let mut days: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
        for r in &part {
            days.entry(text(r, "day"))
                .or_default()
                .push(ms(r, "wait_us"));
        }
        let by_day: Vec<Value> = days
            .into_iter()
            .map(|(day, mut v)| {
                v.sort_by(f64::total_cmp);
                json!({ "day": day, "n": v.len(), "wait_p95_ms": quantile(&v, 0.95) })
            })
            .collect();
        let slow = by_day
            .iter()
            .filter(|d| d["wait_p95_ms"].as_f64().unwrap_or(0.0) >= WAIT_SLOW_MS)
            .count();
        out.insert(
            name.into(),
            json!({
                "n": part.len(),
                "wait_p50_ms": quantile(&wait, 0.5),
                "wait_p95_ms": quantile(&wait, 0.95),
                "wait_max_ms": ms_value(wait.last().copied().unwrap_or(0.0)),
                "held_p95_ms": quantile(&held, 0.95),
                "slow_days": slow,
                "by_day": by_day,
            }),
        );
    }
    Ok(Value::Object(out))
}

fn text<'a>(row: &'a Row, k: &str) -> &'a str {
    db::text(row, k).unwrap_or("")
}

fn parsed(row: &Row, k: &str) -> Value {
    serde_json::from_str(text(row, k)).unwrap_or(Value::Null)
}

fn ids_of(row: &Row) -> Vec<String> {
    serde_json::from_value(parsed(row, "ids")).unwrap_or_default()
}

fn top(counts: HashMap<String, i64>, n: usize) -> Vec<Value> {
    let mut list: Vec<(String, i64)> = counts.into_iter().collect();
    list.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    list.into_iter()
        .take(n)
        .map(|(id, n)| json!({ "id": id, "n": n }))
        .collect()
}

/// 본문에 적힌 기억 id
fn memory_ids(text: &str) -> Vec<String> {
    let mut out = vec![];
    for (i, _) in text.match_indices("m_") {
        let glued = text[..i]
            .chars()
            .next_back()
            .is_some_and(|ch| ch == '_' || ch.is_alphanumeric());
        if glued {
            continue;
        }
        let id: String = text[i..]
            .chars()
            .take_while(|ch| *ch == '_' || ch.is_ascii_alphanumeric())
            .collect();
        if id.len() > 2 && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// 후보를 겪은 날 중 `since_day` 부터인 날 수. 날짜가 적힌 출처가 없으면 만든 날
fn times(row: &Row, since_day: &str) -> i64 {
    let mut days: HashSet<String> = parsed(row, "sources")
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x["at"].as_str())
        .map(|d| d.chars().take(10).collect())
        .collect();
    if days.is_empty() {
        days.insert(text(row, "created_at").chars().take(10).collect());
    }
    days.iter().filter(|d| d.as_str() >= since_day).count() as i64
}

/// 기간 안의 읽기 기록과 바로잡기 후보를 모은 쓰임 신호
pub fn usage(c: &Connection, who: Who, args: &Value, today: NaiveDate) -> Result<Value> {
    let days = args
        .get("days")
        .and_then(Value::as_i64)
        .unwrap_or(DAYS_DEFAULT)
        .clamp(1, DAYS_MAX);
    let since = ago(days);
    let rows = db::all(
        c,
        "SELECT * FROM pv_reads WHERE user_id = ? AND at >= ? ORDER BY id",
        params![who.user, &since],
    )?;

    let mut tools: BTreeMap<String, i64> = BTreeMap::new();
    let mut sessions = 0;
    let mut by_cwd: BTreeMap<String, i64> = BTreeMap::new();
    let mut shown: HashSet<String> = HashSet::new();
    let mut found: HashMap<String, i64> = HashMap::new();
    let mut opened: HashMap<String, i64> = HashMap::new();
    let (mut searches, mut zero, mut no_full, mut filter_only) = (0, 0, 0, 0);
    let mut missed = vec![];
    // 훅의 읽기는 AI 가 고른 찾기와 섞지 않고 따로 센다
    let (mut hook_recalls, mut open_starts, mut compact_starts) = (0, 0, 0);
    let mut hooked: HashMap<String, i64> = HashMap::new();
    for r in &rows {
        let tool = text(r, "tool");
        *tools.entry(tool.into()).or_default() += 1;
        let a = parsed(r, "args");
        let ids = ids_of(r);
        match tool {
            "pensieve_guide" => {
                shown.extend(ids);
                if a.get("topic").is_none() {
                    sessions += 1;
                    let cwd = a["cwd"].as_str().unwrap_or("(없음)").to_string();
                    *by_cwd.entry(cwd).or_default() += 1;
                }
            }
            "pensieve_search" => {
                for id in ids {
                    *found.entry(id).or_default() += 1;
                }
                if db::int(r, "words").unwrap_or(0) == 0 {
                    filter_only += 1;
                    continue;
                }
                searches += 1;
                let total = db::int(r, "total").unwrap_or(0);
                if total == 0 {
                    zero += 1;
                }
                if db::int(r, "full").unwrap_or(0) == 0 {
                    no_full += 1;
                    missed.push(json!({ "at": text(r, "at"), "args": a, "total": total }));
                }
            }
            "pensieve_get" => {
                for id in ids {
                    *opened.entry(id).or_default() += 1;
                }
            }
            "hook_recall" => {
                hook_recalls += 1;
                for id in ids {
                    *hooked.entry(id).or_default() += 1;
                }
            }
            "hook_start" => {
                shown.extend(ids);
                // 압축은 이미 센 세션 안의 일이다. source 가 없는 기록도 압축 뒤의 것이다
                if matches!(a["source"].as_str(), None | Some("compact")) {
                    compact_starts += 1;
                } else {
                    open_starts += 1;
                    sessions += 1;
                    let cwd = a["cwd"].as_str().unwrap_or("(없음)").to_string();
                    *by_cwd.entry(cwd).or_default() += 1;
                }
            }
            _ => {}
        }
    }
    let recent: Vec<Value> = missed.into_iter().rev().take(MISSED_SHOWN).collect();
    let per = |n: i64| {
        if sessions == 0 {
            Value::Null
        } else {
            // 글로 보낸 결과를 다시 읽어도 같은 값이 되도록 정수는 정수로 준다
            let x = ((n as f64) / (sessions as f64) * 10.0).round() / 10.0;
            if x.fract() == 0.0 {
                json!(x as i64)
            } else {
                json!(x)
            }
        }
    };
    let gets: i64 = opened.values().sum();

    let entries = db::all(
        c,
        &format!(
            "SELECT e.* FROM pv_entries e WHERE {} ORDER BY e.updated_at, e.id",
            super::store::owned("e", 1)
        ),
        params![who.user],
    )?;
    let mut start_only: BTreeMap<String, i64> = BTreeMap::new();
    let mut untouched: BTreeMap<String, i64> = BTreeMap::new();
    let mut untouched_list = vec![];
    // 계층 기억은 이 계정의 읽기만으로 판단하지 않고 layers 에서 모든 계정의 읽기로 센다
    for e in entries
        .iter()
        .filter(|e| text(e, "status") == "valid" && text(e, "layer") == store::LAYER_PERSONAL)
    {
        let id = text(e, "id");
        if found.contains_key(id) || opened.contains_key(id) {
            continue;
        }
        let kind = text(e, "kind").to_string();
        if shown.contains(id) {
            *start_only.entry(kind).or_default() += 1;
        } else {
            *untouched.entry(kind).or_default() += 1;
            if untouched_list.len() < UNREAD_SHOWN {
                untouched_list.push(store::brief(e, today));
            }
        }
    }

    let since_day: String = since.chars().take(10).collect();
    let mut stages: BTreeMap<&str, i64> = BTreeMap::new();
    let mut about: HashMap<String, i64> = HashMap::new();
    let mut corrections = 0;
    for e in &entries {
        let keys: Vec<String> = serde_json::from_value(parsed(e, "keys")).unwrap_or_default();
        let candidate = text(e, "kind") == "case"
            && keys.iter().any(|k| k == CORRECT_KEY)
            && keys.iter().any(|k| k == store::IMPROVE_KEY);
        if !candidate {
            continue;
        }
        // 같은 일을 다시 겪으면 후보를 새로 쓰지 않고 출처를 더하므로 기간 안의 출처 날짜마다 한 번으로 센다
        let n = times(e, &since_day);
        if n == 0 {
            continue;
        }
        corrections += n;
        let stage = STAGES
            .iter()
            .find(|s| keys.iter().any(|k| k == *s))
            .copied()
            .unwrap_or("(없음)");
        *stages.entry(stage).or_default() += n;
        let id = text(e, "id");
        let blocks = body::load(db::text(e, "body"));
        let mut targets = body::memories(&blocks);
        for t in memory_ids(&body::plain(&blocks)) {
            if !targets.contains(&t) {
                targets.push(t);
            }
        }
        let linked = db::all(
            c,
            "SELECT src, dst FROM pv_links WHERE (src = ?1 OR dst = ?1) AND rel = 'related' AND retired_at IS NULL",
            params![id],
        )?;
        for l in &linked {
            let other = if text(l, "src") == id {
                text(l, "dst")
            } else {
                text(l, "src")
            };
            if !targets.iter().any(|t| t == other) {
                targets.push(other.to_string());
            }
        }
        for t in targets.into_iter().filter(|t| t != id) {
            *about.entry(t).or_default() += n;
        }
    }

    let mut out = json!({
        "days": days,
        "since": since,
        "calls": tools,
        "sessions": {
            "n": sessions,
            "by_cwd": by_cwd,
            "searches_per_session": per(searches),
            "gets_per_session": per(gets),
        },
        "searches": {
            "n": searches,
            "zero": zero,
            "no_full_match": no_full,
            "filter_only": filter_only,
            "missed": recent,
        },
        "opened": top(opened, TOP_SHOWN),
        "hooks": {
            "recall_calls": hook_recalls,
            "injected": hooked.values().sum::<i64>(),
            "injected_top": top(hooked, TOP_SHOWN),
            "open_starts": open_starts,
            "compact_starts": compact_starts,
        },
        "found": top(found, TOP_SHOWN),
        "unread": {
            "start_only": start_only,
            "untouched": untouched,
            "untouched_list": untouched_list,
        },
        "corrections": {
            "n": corrections,
            "by_stage": stages,
            "by_memory": top(about, TOP_SHOWN),
        },
    });
    if let Some(layers) = layer_usage(c, who, &since, today)? {
        out["layers"] = layers;
    }
    // 연결 기다림은 모든 계정의 호출을 합친 것이라 전체 계층의 오너에게만 준다
    if store::owns_all(c, who.user)? {
        out["db_wait"] = waits(c, &since)?;
    }
    Ok(out)
}

/// 기억 하나가 모든 계정에서 읽힌 수
#[derive(Default)]
struct Seen {
    found: i64,
    opened: i64,
    injected: i64,
    shown: bool,
}

/// 이 계정이 오너인 계층(전체, 팀)마다 기억별 쓰임. 모든 계정의 읽기를 합하되 남의 기록에서는
/// 도구와 기억 id 만 읽어 질의 글, 작업 폴더, 계정은 결과에 들어오지 않는다. 오너인 계층이 없으면 None
fn layer_usage(c: &Connection, who: Who, since: &str, today: NaiveDate) -> Result<Option<Value>> {
    let layers = db::all(
        c,
        "SELECT l.id, l.name FROM pv_layers l JOIN pv_members m ON m.layer = l.id \
         WHERE m.user_id = ? AND m.role = 'owner' ORDER BY l.id <> ?, l.name, l.id",
        params![who.user, store::LAYER_ALL],
    )?;
    if layers.is_empty() {
        return Ok(None);
    }
    let mut seen: HashMap<String, Seen> = HashMap::new();
    let mut per_layer = vec![];
    for l in &layers {
        let rows = db::all(
            c,
            "SELECT * FROM pv_entries WHERE layer = ? AND status = 'valid' ORDER BY updated_at, id",
            params![text(l, "id")],
        )?;
        for r in &rows {
            seen.insert(text(r, "id").to_string(), Seen::default());
        }
        per_layer.push(rows);
    }
    let reads = db::all(
        c,
        "SELECT tool, ids FROM pv_reads WHERE at >= ? AND tool IN \
         ('pensieve_guide', 'hook_start', 'pensieve_search', 'pensieve_get', 'hook_recall')",
        params![since],
    )?;
    for r in &reads {
        let tool = text(r, "tool");
        for id in ids_of(r) {
            // 오너인 계층의 기억만 센다. 남의 개인 기억과 다른 팀 기억의 id 는 버린다
            let Some(x) = seen.get_mut(&id) else {
                continue;
            };
            match tool {
                "pensieve_search" => x.found += 1,
                "pensieve_get" => x.opened += 1,
                "hook_recall" => x.injected += 1,
                _ => x.shown = true,
            }
        }
    }
    let mut out = vec![];
    for (l, rows) in layers.iter().zip(&per_layer) {
        let mut used = vec![];
        let mut start_only: BTreeMap<String, i64> = BTreeMap::new();
        let mut untouched: BTreeMap<String, i64> = BTreeMap::new();
        let mut untouched_list = vec![];
        for e in rows {
            let x = &seen[text(e, "id")];
            if x.found + x.opened > 0 || x.injected > 0 {
                used.push((x.found + x.opened + x.injected, e, x));
                if x.found + x.opened > 0 {
                    continue;
                }
            }
            let kind = text(e, "kind").to_string();
            if x.shown || x.injected > 0 {
                *start_only.entry(kind).or_default() += 1;
            } else {
                *untouched.entry(kind).or_default() += 1;
                if untouched_list.len() < UNREAD_SHOWN {
                    untouched_list.push(store::brief(e, today));
                }
            }
        }
        used.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| text(a.1, "id").cmp(text(b.1, "id")))
        });
        let top: Vec<Value> = used
            .iter()
            .take(LAYER_SHOWN)
            .map(|(_, e, x)| {
                json!({
                    "id": text(e, "id"),
                    "title": text(e, "title"),
                    "found": x.found,
                    "opened": x.opened,
                    "injected": x.injected,
                })
            })
            .collect();
        out.push(json!({
            "layer": text(l, "id"),
            "name": text(l, "name"),
            "memories": rows.len(),
            "used": top,
            "unread": {
                "start_only": start_only,
                "untouched": untouched,
                "untouched_list": untouched_list,
            },
        }));
    }
    Ok(Some(json!({
        "note": "이 계정이 오너인 계층의 기억을 모든 계정의 읽기로 센 횟수다. 기억의 쓸모를 판단하는 지표로만 쓴다(누가 읽었는지는 없다)",
        "list": out,
    })))
}

#[cfg(test)]
mod tests {
    use super::memory_ids;

    #[test]
    fn ids_in_text() {
        assert_eq!(
            memory_ids("m_abc12345 를 어김, m_abc12345 다시, item_zz, m_x9 와 m_"),
            vec!["m_abc12345".to_string(), "m_x9".to_string()]
        );
    }
}
