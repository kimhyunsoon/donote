//! 옛 일정 문서 읽기
use serde_json::{Value, json};

use crate::docs::values::{DATE_HELP, is_date, show};
use crate::docs::{Object, json as strict};

pub const STATUSES: [&str; 3] = ["예정", "완료", "취소"];

pub struct Event {
    pub id: String,
    pub title: String,
    pub start: String,
    pub end: Option<String>,
    pub place: Option<String>,
    pub memo: Option<String>,
    pub status: Option<String>,
    pub done: bool,
}

pub struct Cal {
    pub title: String,
    pub events: Vec<Event>,
}

fn event(m: &Object, at: &str, errors: &mut Vec<String>) -> Option<Event> {
    let before = errors.len();
    let known = [
        "id", "title", "start", "end", "place", "memo", "status", "done",
    ];
    for k in m.keys().filter(|k| !known.contains(&k.as_str())) {
        errors.push(format!("{at}: 정의에 없는 키 {k}"));
    }
    let mut text = |k: &str, ok: &dyn Fn(&str) -> bool, why: &str| -> Option<String> {
        match m.get(k) {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) if s.trim().is_empty() => None,
            Some(Value::String(s)) if ok(s) => Some(s.clone()),
            Some(v) => {
                errors.push(format!("{at} {k}: {why}. 받은 값 {}", show(v)));
                None
            }
        }
    };
    let any = |_: &str| true;
    let id = text(
        "id",
        &|s| crate::docs::values::is_id(s, 'e'),
        "e_<id> 모양이어야 해요",
    );
    let title = text("title", &any, "글자여야 해요");
    let start = text("start", &is_date, DATE_HELP);
    let end = text("end", &is_date, DATE_HELP);
    let place = text("place", &any, "글자여야 해요");
    let memo = text("memo", &any, "글자여야 해요");
    let status = text(
        "status",
        &|s| STATUSES.contains(&s),
        "예정, 완료, 취소 중 하나여야 해요",
    );
    let done = match m.get("done") {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(v) => {
            errors.push(format!(
                "{at} done: 참이나 거짓이어야 해요. 받은 값 {}",
                show(v)
            ));
            false
        }
    };
    for (k, v) in [("id", &id), ("title", &title), ("start", &start)] {
        if v.is_none() {
            errors.push(format!("{at}: {k} 이(가) 필요해요"));
        }
    }
    if errors.len() > before {
        return None;
    }
    Some(Event {
        id: id?,
        title: title?,
        start: start?,
        end,
        place,
        memo,
        status,
        done,
    })
}

pub fn parse(text: &str) -> Result<Cal, Vec<String>> {
    let m = strict::parse_object(text).map_err(|e| vec![e])?;
    let mut errors = vec![];
    for k in m.keys().filter(|k| *k != "title" && *k != "events") {
        errors.push(format!("맨 바깥: 정의에 없는 키 {k}"));
    }
    let title = m.get("title").and_then(Value::as_str).unwrap_or("").trim();
    if title.is_empty() {
        errors.push("title 이 필요해요".into());
    }
    let none = json!([]);
    let mut events = vec![];
    for (i, e) in m
        .get("events")
        .unwrap_or(&none)
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        let at = format!("{}번째 일정", i + 1);
        match e.as_object() {
            Some(m) => events.extend(event(m, &at, &mut errors)),
            None => errors.push(format!("{at}: 객체여야 해요")),
        }
    }
    if !m.get("events").is_some_and(Value::is_array) {
        errors.push("events 목록이 필요해요".into());
    }
    if errors.is_empty() {
        Ok(Cal {
            title: title.to_string(),
            events,
        })
    } else {
        Err(errors)
    }
}
