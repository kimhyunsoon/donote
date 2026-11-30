use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value, json};

use super::target::{self, Link, Target, Use};
use super::values::{DATE_HELP, is_date, is_empty, is_id, is_safe_number, is_web_url, show, title};
use super::{Body, Parsed, json};

const TYPES: [&str; 9] = [
    "text", "number", "select", "multi", "date", "check", "url", "file", "doc",
];

static KEY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z][a-z0-9_]{0,39}$").unwrap());

struct Column {
    key: String,
    kind: String,
    options: Vec<String>,
}

type Object = Map<String, Value>;

fn unknown_keys(m: &Object, known: &[&str], at: &str, errors: &mut Vec<String>) {
    for k in m.keys().filter(|k| !known.contains(&k.as_str())) {
        errors.push(format!("{at}: 정의에 없는 키 {k}"));
    }
}

fn line(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::String(s)) if !s.trim().is_empty() && !s.contains(['\n', '\r']) => {
            Some(s.trim().to_string())
        }
        _ => None,
    }
}

fn column(v: &Value, at: &str, errors: &mut Vec<String>) -> Option<(Column, Object)> {
    let Value::Object(m) = v else {
        errors.push(format!("{at}: 객체여야 해요"));
        return None;
    };
    let before = errors.len();
    unknown_keys(m, &["key", "label", "type", "unit", "options"], at, errors);
    let key = line(m.get("key")).filter(|k| KEY.is_match(k) && k != "id");
    if key.is_none() {
        errors.push(format!(
            "{at}: key 는 영어 소문자로 시작하는 영어, 숫자, 밑줄이어야 하고 id 는 쓸 수 없어요"
        ));
    }
    let label = line(m.get("label"));
    if label.is_none() {
        errors.push(format!("{at}: label 은 비어 있지 않은 한 줄 글자여야 해요"));
    }
    let kind = line(m.get("type")).filter(|t| TYPES.contains(&t.as_str()));
    if kind.is_none() {
        errors.push(format!(
            "{at}: type 은 {} 중 하나여야 해요",
            TYPES.join(", ")
        ));
    }
    let (key, label, kind) = (key?, label?, kind?);
    let mut out = Map::new();
    out.insert("key".into(), json!(key));
    out.insert("label".into(), json!(label));
    out.insert("type".into(), json!(kind));

    if let Some(u) = m.get("unit").filter(|u| !is_empty(u)) {
        match line(Some(u)) {
            Some(u) if kind == "number" => {
                out.insert("unit".into(), json!(u));
            }
            Some(_) => errors.push(format!("{at}: unit 은 number 열에만 쓸 수 있어요")),
            None => errors.push(format!("{at}: unit 은 한 줄 글자여야 해요")),
        }
    }
    let mut options = vec![];
    let selectable = kind == "select" || kind == "multi";
    match m.get("options") {
        None if selectable => errors.push(format!("{at}: options 가 필요해요")),
        None => {}
        Some(_) if !selectable => errors.push(format!(
            "{at}: options 는 select, multi 열에만 쓸 수 있어요"
        )),
        Some(Value::Array(a)) if !a.is_empty() => {
            for o in a {
                match line(Some(o)) {
                    Some(o) if options.contains(&o) => {
                        errors.push(format!("{at}: 선택지 {o} 가 두 번 나와요"))
                    }
                    Some(o) => options.push(o),
                    None => {
                        errors.push(format!("{at}: 선택지는 비어 있지 않은 한 줄 글자여야 해요"))
                    }
                }
            }
            out.insert("options".into(), json!(options));
        }
        Some(_) => errors.push(format!("{at}: options 는 비어 있지 않은 목록이어야 해요")),
    }
    (errors.len() == before).then_some((Column { key, kind, options }, out))
}

fn view(v: &Value, columns: &[Column], at: &str, errors: &mut Vec<String>) -> Option<Value> {
    let Value::Object(m) = v else {
        errors.push(format!("{at}: 객체여야 해요"));
        return None;
    };
    unknown_keys(m, &["name", "kind", "date"], at, errors);
    let Some(name) = line(m.get("name")) else {
        errors.push(format!("{at}: name 은 비어 있지 않은 한 줄 글자여야 해요"));
        return None;
    };
    match line(m.get("kind")).as_deref() {
        Some("table") => {
            if m.contains_key("date") {
                errors.push(format!("{at}: date 는 calendar 보기에만 쓸 수 있어요"));
            }
            Some(json!({ "name": name, "kind": "table" }))
        }
        Some("calendar") => {
            let date = line(m.get("date"));
            let known = date
                .as_ref()
                .is_some_and(|d| columns.iter().any(|c| c.key == *d && c.kind == "date"));
            if !known {
                errors.push(format!("{at}: date 는 이 표의 date 열 key 여야 해요"));
            }
            Some(json!({ "name": name, "kind": "calendar", "date": date }))
        }
        _ => {
            errors.push(format!("{at}: kind 는 table, calendar 중 하나여야 해요"));
            None
        }
    }
}

/// 칸 하나. 어긋나면 이유를 돌려준다
pub fn cell(kind: &str, options: &[String], v: &Value) -> Result<(), String> {
    let text = v.as_str();
    let ok = |b: bool, why: &str| if b { Ok(()) } else { Err(why.to_string()) };
    let strings = || -> Option<Vec<&str>> { v.as_array()?.iter().map(Value::as_str).collect() };
    let distinct = |a: &[&str]| a.iter().collect::<HashSet<_>>().len() == a.len();
    match kind {
        "text" => ok(text.is_some(), "글자여야 해요"),
        "number" => ok(
            v.is_number() && is_safe_number(v),
            "따옴표 없는 수여야 해요 (정밀도를 잃는 큰 수는 쓸 수 없어요)",
        ),
        "check" => ok(v.is_boolean(), "true 또는 false 여야 해요"),
        "date" => ok(text.is_some_and(is_date), DATE_HELP),
        "url" => ok(
            text.is_some_and(is_web_url),
            "http:// 또는 https:// 로 시작하는 주소여야 해요",
        ),
        "select" => match text {
            None => Err("선택지 글자 하나여야 해요".into()),
            Some(s) if options.iter().any(|o| o == s) => Ok(()),
            Some(_) => Err(format!("선택지에 없어요 (가능: {})", options.join(", "))),
        },
        "multi" => match strings() {
            None => Err("선택지 글자의 목록이어야 해요".into()),
            Some(a) if !a.iter().all(|s| options.iter().any(|o| o == s)) => {
                Err(format!("선택지에 없어요 (가능: {})", options.join(", ")))
            }
            Some(a) => ok(distinct(&a), "같은 선택지가 두 번 나와요"),
        },
        "file" => match strings() {
            Some(a) if a.iter().all(|s| matches!(target::of(s), Target::File(_))) => {
                ok(distinct(&a), "같은 파일이 두 번 나와요")
            }
            _ => Err("[\"file:<id>\"] 모양의 목록이어야 해요".into()),
        },
        "doc" => ok(
            text.is_some_and(|s| matches!(target::of(s), Target::Doc(_))),
            "/ 로 시작하는 마크다운 문서 경로여야 해요",
        ),
        _ => Err("알 수 없는 열 종류예요".into()),
    }
}

/// id 를 확인하고 겹치면 오류. 새 항목은 id 가 없을 수 있다
pub fn item_id(
    m: &Object,
    prefix: char,
    at: &str,
    seen: &mut HashSet<String>,
    errors: &mut Vec<String>,
) -> Option<String> {
    let v = m.get("id").filter(|v| !is_empty(v))?;
    match v.as_str() {
        Some(s) if is_id(s, prefix) => {
            if !seen.insert(s.to_string()) {
                errors.push(format!("{at}: id {s} 가 두 번 나와요"));
            }
            Some(s.to_string())
        }
        _ => {
            errors.push(format!(
                "{at}: id 모양이 아니에요 ({}). 새 항목은 id 를 적지 마세요",
                show(v)
            ));
            None
        }
    }
}

fn row(
    v: &Value,
    columns: &[Column],
    at: &str,
    seen: &mut HashSet<String>,
    links: &mut Vec<Link>,
    errors: &mut Vec<String>,
) -> Option<Value> {
    let Value::Object(m) = v else {
        errors.push(format!("{at}: 객체여야 해요"));
        return None;
    };
    let id = item_id(m, 'r', at, seen, errors);
    let at = match &id {
        Some(id) => format!("{at}({id})"),
        None => at.to_string(),
    };
    for k in m.keys() {
        if k != "id" && !columns.iter().any(|c| c.key == *k) {
            errors.push(format!("{at}: 정의에 없는 키 {k}"));
        }
    }
    let mut out = Map::new();
    if let Some(id) = id {
        out.insert("id".into(), json!(id));
    }
    for c in columns {
        let Some(v) = m.get(&c.key).filter(|v| !is_empty(v)) else {
            continue;
        };
        let at = format!("{at} {}", c.key);
        if let Err(why) = cell(&c.kind, &c.options, v) {
            errors.push(format!("{at}: {why}. 받은 값 {}", show(v)));
            continue;
        }
        let mut link = |raw: &str, used| {
            links.push(Link {
                at: at.clone(),
                raw: raw.to_string(),
                target: target::of(raw),
                used,
            })
        };
        match c.kind.as_str() {
            "doc" => link(v.as_str().unwrap_or(""), Use::DocCell),
            "file" => v
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .for_each(|s| link(s, Use::FileCell)),
            _ => {}
        }
        out.insert(c.key.clone(), v.clone());
    }
    Some(Value::Object(out))
}

fn list<'a>(m: &'a Object, key: &str, errors: &mut Vec<String>) -> &'a [Value] {
    match m.get(key) {
        Some(Value::Array(a)) => a,
        Some(_) => {
            errors.push(format!("{key} 는 목록이어야 해요"));
            &[]
        }
        None => &[],
    }
}

pub fn parse(text: &str) -> Result<Parsed, Vec<String>> {
    let m = json::parse_object(text).map_err(|e| vec![e])?;
    let mut errors = vec![];
    unknown_keys(
        &m,
        &["title", "columns", "views", "rows"],
        "맨 바깥",
        &mut errors,
    );
    let title = title(m.get("title"), &mut errors);

    let raw_columns = list(&m, "columns", &mut errors);
    let mut columns: Vec<Column> = vec![];
    let mut out_columns = vec![];
    for (i, c) in raw_columns.iter().enumerate() {
        let at = format!("{}번째 열", i + 1);
        if let Some((c, out)) = column(c, &at, &mut errors) {
            if columns.iter().any(|p| p.key == c.key) {
                errors.push(format!("{at}: key {} 가 두 번 나와요", c.key));
            }
            columns.push(c);
            out_columns.push(Value::Object(out));
        }
    }
    if raw_columns.is_empty() {
        errors.push("columns 에 열이 하나 이상 있어야 해요".into());
    }
    // 열이 틀렸으면 행의 오류는 모두 그 결과라 열부터 알린다
    if !errors.is_empty() {
        return Err(errors);
    }

    let views: Vec<Value> = list(&m, "views", &mut errors)
        .iter()
        .enumerate()
        .filter_map(|(i, v)| view(v, &columns, &format!("{}번째 보기", i + 1), &mut errors))
        .collect();

    let mut seen = HashSet::new();
    let mut links = vec![];
    if !m.contains_key("rows") {
        errors.push("rows 가 필요해요 (없으면 빈 목록)".into());
    }
    let rows: Vec<Value> = list(&m, "rows", &mut errors)
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let at = format!("{}번째 행", i + 1);
            row(r, &columns, &at, &mut seen, &mut links, &mut errors)
        })
        .collect();
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut out = Map::new();
    out.insert("title".into(), json!(title));
    out.insert("columns".into(), Value::Array(out_columns));
    if !views.is_empty() {
        out.insert("views".into(), Value::Array(views));
    }
    out.insert("rows".into(), Value::Array(rows));
    Ok(Parsed {
        title,
        body: Body::Data(Value::Object(out)),
        links,
    })
}

/// 행 하나가 한 줄인 모양
pub fn format(v: &Value) -> String {
    v.as_object().map(json::document).unwrap_or_default()
}
