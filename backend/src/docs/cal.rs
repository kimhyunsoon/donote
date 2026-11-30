use std::collections::HashSet;

use serde_json::{Map, Value, json};

use super::table::item_id;
use super::values::{DATE_HELP, has_time, is_date, is_empty, show, title};
use super::{Body, Parsed, json};

pub const STATUSES: [&str; 3] = ["예정", "완료", "취소"];
const KEYS: [&str; 8] = [
    "id", "title", "start", "end", "place", "memo", "status", "done",
];

fn event(
    v: &Value,
    at: &str,
    seen: &mut HashSet<String>,
    errors: &mut Vec<String>,
) -> Option<Value> {
    let Value::Object(m) = v else {
        errors.push(format!("{at}: 객체여야 해요"));
        return None;
    };
    let id = item_id(m, 'e', at, seen, errors);
    let at = match &id {
        Some(id) => format!("{at}({id})"),
        None => at.to_string(),
    };
    for k in m.keys().filter(|k| !KEYS.contains(&k.as_str())) {
        errors.push(format!("{at}: 정의에 없는 키 {k}"));
    }
    let mut out = Map::new();
    if let Some(id) = id {
        out.insert("id".into(), json!(id));
    }
    for key in &KEYS[1..] {
        let Some(v) = m.get(*key).filter(|v| !is_empty(v)) else {
            if *key == "title" || *key == "start" {
                errors.push(format!("{at}: {key} 이(가) 필요해요"));
            }
            continue;
        };
        let s = v.as_str();
        let (ok, why) = match *key {
            "title" => (
                s.is_some_and(|s| !s.contains(['\n', '\r'])),
                "한 줄 글자여야 해요".to_string(),
            ),
            "start" | "end" => (s.is_some_and(is_date), DATE_HELP.to_string()),
            "status" => (
                s.is_some_and(|s| STATUSES.contains(&s)),
                format!("{} 중 하나여야 해요", STATUSES.join(", ")),
            ),
            "done" => (v.is_boolean(), "true 또는 false 여야 해요".to_string()),
            _ => (s.is_some(), "글자여야 해요".to_string()),
        };
        if ok {
            out.insert((*key).into(), v.clone());
        } else {
            errors.push(format!("{at} {key}: {why}. 받은 값 {}", show(v)));
        }
    }
    if let (Some(start), Some(end)) = (
        out.get("start").and_then(Value::as_str),
        out.get("end").and_then(Value::as_str),
    ) {
        if has_time(start) != has_time(end) {
            errors.push(format!(
                "{at}: start 와 end 는 둘 다 날짜이거나 둘 다 시각이어야 해요"
            ));
        } else if end < start {
            errors.push(format!("{at}: 끝({end})이 시작({start})보다 빨라요"));
        }
    }
    Some(Value::Object(out))
}

pub fn parse(text: &str) -> Result<Parsed, Vec<String>> {
    let m = json::parse_object(text).map_err(|e| vec![e])?;
    let mut errors = vec![];
    for k in m.keys().filter(|k| *k != "title" && *k != "events") {
        errors.push(format!("맨 바깥: 정의에 없는 키 {k}"));
    }
    let title = title(m.get("title"), &mut errors);
    let mut seen = HashSet::new();
    let events: Vec<Value> = match m.get("events") {
        Some(Value::Array(a)) => a
            .iter()
            .enumerate()
            .filter_map(|(i, e)| event(e, &format!("{}번째 일정", i + 1), &mut seen, &mut errors))
            .collect(),
        _ => {
            errors.push("events 목록이 필요해요 (없으면 빈 목록)".into());
            vec![]
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Parsed {
        body: Body::Data(json!({ "title": title, "events": events })),
        title,
        links: vec![],
    })
}

/// 일정 하나가 한 줄인 모양
pub fn format(v: &Value) -> String {
    v.as_object().map(json::document).unwrap_or_default()
}
