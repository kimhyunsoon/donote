//! 기억의 속성 검사. 받은 것만 고치는 모양(Patch)으로 읽고, 오류는 칸 이름을 앞에 적는다
use chrono::NaiveDate;
use serde_json::{Map, Value, json};

use super::body::{self, Body};
use super::{AREAS, BASES, KINDS, MAX_DUE_DAYS, SOURCES, day, secret};
use crate::docs::page;
use crate::docs::paths::Kind;
use crate::docs::values::{is_date, is_web_url, line};

pub const MIN_KEYS: usize = 3;
const MAX_KEYS: usize = 10;
const KEY_LEN: usize = 30;
/// 시작 묶음과 찾기 결과에 그대로 실리므로 짧게 둔다
const TITLE_LEN: usize = 80;
const MAX_SOURCES: usize = 20;
const NOTE_LEN: usize = 200;
pub const REASON_LEN: usize = 1000;
const PROPS_BYTES: usize = 4 * 1024;

#[derive(Default)]
pub struct Patch {
    pub kind: Option<String>,
    /// null 이면 지운다
    pub subtype: Option<Option<String>>,
    pub title: Option<String>,
    pub body: Option<Body>,
    pub areas: Option<Vec<String>>,
    pub keys: Option<Vec<String>>,
    pub sources: Option<Vec<Value>>,
    pub basis: Option<String>,
    pub security: Option<bool>,
    pub props: Option<Map<String, Value>>,
    pub review_due: Option<String>,
}

fn one_of(v: &Value, list: &[&str], key: &str, errors: &mut Vec<String>) -> Option<String> {
    match v.as_str().filter(|s| list.contains(s)) {
        Some(s) => Some(s.to_string()),
        None => {
            errors.push(format!("{key} 는 {} 중 하나여야 해요", list.join(", ")));
            None
        }
    }
}

fn words(v: &Value, key: &str, errors: &mut Vec<String>) -> Option<Vec<String>> {
    let Value::Array(a) = v else {
        errors.push(format!("{key} 는 글자의 목록이어야 해요"));
        return None;
    };
    let mut out: Vec<String> = vec![];
    for x in a {
        match x.as_str().map(str::trim) {
            Some(s) if !s.is_empty() => {
                if !out.iter().any(|o| o == s) {
                    out.push(s.to_string());
                }
            }
            _ => {
                errors.push(format!("{key} 에는 빈 것이 아닌 글자만 적어 주세요"));
                return None;
            }
        }
    }
    Some(out)
}

fn hangul(c: char) -> bool {
    matches!(c, '\u{AC00}'..='\u{D7A3}' | '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}')
}

/// 찾기 열쇠말. 띄어쓰기를 빼고 영문은 소문자로 맞춘다. 한글 낱말과 영어 낱말이 하나씩은 있어야
/// 어느 말로 찾아도 걸린다
fn keys(list: Vec<String>) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = vec![];
    for k in list {
        let k: String = k
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_lowercase();
        if k.chars().count() > KEY_LEN || k.chars().any(char::is_control) {
            return Err(format!("keys 의 낱말은 하나에 {KEY_LEN}자까지예요"));
        }
        if !out.contains(&k) {
            out.push(k);
        }
    }
    if out.len() < MIN_KEYS || out.len() > MAX_KEYS {
        return Err(format!(
            "keys 는 찾을 때 쓸 낱말 {MIN_KEYS}~{MAX_KEYS}개예요. 예: [\"배포\", \"deploy\", \"롤백\", \"rollback\"]"
        ));
    }
    let has_ko = out.iter().any(|k| k.chars().any(hangul));
    let has_en = out
        .iter()
        .any(|k| k.chars().any(|c| c.is_ascii_alphabetic()) && !k.chars().any(hangul));
    if !has_ko || !has_en {
        return Err("keys 에는 한글 낱말과 영어 낱말이 하나씩은 있어야 해요. 예: [\"배포\", \"deploy\", \"롤백\"]".into());
    }
    Ok(out)
}

/// 검토 기한. 오늘부터 정해진 날수 안이다
pub fn due(v: &Value, today: NaiveDate) -> Result<String, String> {
    let latest = super::after_days(today, MAX_DUE_DAYS);
    match v.as_str().and_then(day) {
        Some(d) if d >= today && d.format("%Y-%m-%d").to_string() <= latest => {
            Ok(d.format("%Y-%m-%d").to_string())
        }
        _ => Err(format!(
            "review_due 는 오늘({})부터 {latest} 까지의 YYYY-MM-DD 날짜여야 해요",
            today.format("%Y-%m-%d")
        )),
    }
}

/// 출처 하나. `at` 이 없으면 오늘이다
fn source(v: &Value, i: usize, today: NaiveDate, errors: &mut Vec<String>) -> Option<Value> {
    let at = format!("sources {}번째", i + 1);
    let Value::Object(m) = v else {
        errors.push(format!(
            "{at}: 출처는 {{\"kind\", \"ref\", \"at\", \"note\"}} 객체여야 해요"
        ));
        return None;
    };
    if let Some(k) = m
        .keys()
        .find(|k| !matches!(k.as_str(), "kind" | "ref" | "at" | "note"))
    {
        errors.push(format!(
            "{at}: 정의에 없는 키 {k}. kind, ref, at, note 만 써요"
        ));
        return None;
    }
    let kind = one_of(
        m.get("kind").unwrap_or(&Value::Null),
        &SOURCES,
        &format!("{at} kind"),
        errors,
    )?;
    let r = m
        .get("ref")
        .and_then(|r| line(Some(r), 2000))
        .filter(|s| !s.is_empty());
    let need = match kind.as_str() {
        "slack" | "web" => r
            .as_deref()
            .filter(|s| is_web_url(s))
            .map(|_| ())
            .ok_or("ref 에 메시지나 문서의 고유 주소(https://...)를 적어 주세요"),
        "page" => r
            .as_deref()
            .filter(|s| Kind::Page.is_id(s))
            .map(|_| ())
            .ok_or("ref 에 donote 페이지 id(p_ 로 시작)를 적어 주세요"),
        "repo" => r
            .as_deref()
            .map(|_| ())
            .ok_or("ref 에 저장소와 커밋이나 경로를 적어 주세요. 예: donote@e712661"),
        _ => Ok(()),
    };
    if let Err(why) = need {
        errors.push(format!("{at}({kind}): {why}"));
        return None;
    }
    let when = match m.get("at") {
        None | Some(Value::Null) => today.format("%Y-%m-%d").to_string(),
        Some(Value::String(s)) if is_date(s) => s.clone(),
        Some(_) => {
            errors.push(format!(
                "{at}: at 은 2026-12-01 또는 2026-12-01T13:00 모양이어야 해요"
            ));
            return None;
        }
    };
    let mut out = Map::new();
    out.insert("kind".into(), json!(kind));
    if let Some(r) = r {
        out.insert("ref".into(), json!(r));
    }
    out.insert("at".into(), json!(when));
    match m.get("note") {
        None | Some(Value::Null) => {}
        Some(n) => match line(Some(n), NOTE_LEN).filter(|s| !s.is_empty()) {
            Some(n) => {
                out.insert("note".into(), json!(n));
            }
            None => {
                errors.push(format!("{at}: note 는 {NOTE_LEN}자까지의 한 줄이에요"));
                return None;
            }
        },
    }
    Some(Value::Object(out))
}

/// 받은 칸만 읽는다. 종류에 따라 달라지는 검사(세부, 필수)는 합친 뒤에 한다
pub fn patch(args: &Value, today: NaiveDate) -> Result<Patch, Vec<String>> {
    let mut errors = vec![];
    let mut p = Patch::default();
    let get = |k: &str| args.get(k);
    if let Some(v) = get("kind") {
        p.kind = one_of(v, &KINDS, "kind", &mut errors);
    }
    match get("subtype") {
        None => {}
        Some(Value::Null) => p.subtype = Some(None),
        Some(Value::String(s)) => p.subtype = Some(Some(s.clone())),
        Some(_) => errors.push("subtype 은 글자나 null 이어야 해요".into()),
    }
    if let Some(v) = get("title") {
        match page::title(Some(v)).filter(|s| !s.is_empty() && s.chars().count() <= TITLE_LEN) {
            Some(t) => p.title = Some(t),
            None => errors.push(format!(
                "title 은 {TITLE_LEN}자까지의 빈 것이 아닌 한 줄이에요. 핵심만 '대상: 내용' 꼴로 줄여 주세요"
            )),
        }
    }
    match get("body") {
        None => {}
        Some(Value::Null) => {
            p.body = Some(Body {
                blocks: vec![],
                memories: vec![],
            })
        }
        Some(v) => match body::parse(v) {
            Ok(b) => p.body = Some(b),
            Err(e) => errors.extend(e),
        },
    }
    if let Some(v) = get("areas")
        && let Some(list) = words(v, "areas", &mut errors)
    {
        match list.iter().find(|a| !AREAS.contains(&a.as_str())) {
            Some(bad) => errors.push(format!(
                "areas 의 {bad} 는 없는 영역이에요. {} 중에서 골라 주세요",
                AREAS.join(", ")
            )),
            None if list.is_empty() => errors.push("areas 에 영역을 하나 이상 적어 주세요".into()),
            None => p.areas = Some(list),
        }
    }
    if let Some(v) = get("keys")
        && let Some(list) = words(v, "keys", &mut errors)
    {
        match keys(list) {
            Ok(list) => p.keys = Some(list),
            Err(e) => errors.push(e),
        }
    }
    if let Some(v) = get("sources") {
        match v.as_array() {
            Some(a) if !a.is_empty() && a.len() <= MAX_SOURCES => {
                let list: Vec<Value> = a
                    .iter()
                    .enumerate()
                    .filter_map(|(i, s)| source(s, i, today, &mut errors))
                    .collect();
                if list.len() == a.len() {
                    p.sources = Some(list);
                }
            }
            _ => errors.push(format!(
                "sources 는 출처 1~{MAX_SOURCES}개의 목록이어야 해요. 예: [{{\"kind\":\"conversation\"}}]"
            )),
        }
    }
    if let Some(v) = get("basis") {
        p.basis = one_of(v, &BASES, "basis", &mut errors);
    }
    match get("security") {
        None => {}
        Some(Value::Bool(b)) => p.security = Some(*b),
        Some(_) => errors.push("security 는 true 또는 false 여야 해요".into()),
    }
    match get("props") {
        None => {}
        Some(Value::Null) => p.props = Some(Map::new()),
        Some(Value::Object(m)) if Value::Object(m.clone()).to_string().len() <= PROPS_BYTES => {
            p.props = Some(m.clone())
        }
        Some(_) => errors.push(format!(
            "props 는 {}KB 까지의 객체여야 해요. 예: {{\"repo\":\"...\",\"url\":\"...\"}}",
            PROPS_BYTES / 1024
        )),
    }
    if let Some(v) = get("review_due") {
        match due(v, today) {
            Ok(d) => p.review_due = Some(d),
            Err(e) => errors.push(e),
        }
    }
    for k in ["title", "body", "keys", "sources", "props"] {
        if let Some(what) = get(k).and_then(secret::scan) {
            errors.push(secret::refusal(k, what));
        }
    }
    if errors.is_empty() {
        Ok(p)
    } else {
        Err(errors)
    }
}

/// 이유. 쓰기마다 이력에 남는다
pub fn reason(v: Option<&Value>, required: bool) -> Result<Option<String>, String> {
    let s = match v {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
        Some(_) => return Err("reason 은 글자여야 해요".into()),
    };
    match s {
        None if required => Err("reason 에 왜 그렇게 하는지 적어 주세요(이력에 남아요)".into()),
        Some(s)
            if s.chars().count() > REASON_LEN || s.chars().any(|c| c.is_control() && c != '\n') =>
        {
            Err(format!("reason 은 {REASON_LEN}자까지예요"))
        }
        Some(s) => match secret::find(&s) {
            Some(what) => Err(secret::refusal("reason", what)),
            None => Ok(Some(s)),
        },
        None => Ok(None),
    }
}
