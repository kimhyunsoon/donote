//! 문서 형식, 검사기, 저장소. 형식 검사는 DB 와 설정에 기대지 않는 순수 함수다
pub mod changes;
pub mod check;
pub mod content;
pub mod edit;
pub mod json;
pub mod library;
pub mod markdown;
pub mod merge;
pub mod mix;
pub mod notice;
pub mod owner;
pub mod page;
pub mod paths;
pub mod repo;
pub mod scan;
pub mod table;
pub mod table_edit;
pub mod target;
pub mod values;

use serde_json::{Map, Value};

use content::Ref;
use page::Page;
use paths::Kind;
use table::Table;

pub type Object = Map<String, Value>;

pub enum Body {
    Page(Page),
    Table(Table),
}

/// 파일 하나만 보고 알 수 있는 것을 모두 확인한 결과. 가리키는 것이 있는지는 저장소 전체를 봐야 안다
pub struct Parsed {
    pub body: Body,
    pub refs: Vec<Ref>,
}

impl Parsed {
    pub fn to_text(&self) -> String {
        match &self.body {
            Body::Page(p) => p.to_text(),
            Body::Table(t) => t.to_text(),
        }
    }

    /// 페이지의 블럭, 표의 행
    pub fn items(&self) -> &[Object] {
        match &self.body {
            Body::Page(p) => &p.blocks,
            Body::Table(t) => &t.rows,
        }
    }

    pub fn items_mut(&mut self) -> &mut Vec<Object> {
        match &mut self.body {
            Body::Page(p) => &mut p.blocks,
            Body::Table(t) => &mut t.rows,
        }
    }

    pub fn page(&self) -> Option<&Page> {
        match &self.body {
            Body::Page(p) => Some(p),
            Body::Table(_) => None,
        }
    }

    pub fn table(&self) -> Option<&Table> {
        match &self.body {
            Body::Table(t) => Some(t),
            Body::Page(_) => None,
        }
    }
}

pub fn parse(kind: Kind, text: &str) -> Result<Parsed, Vec<String>> {
    match kind {
        Kind::Page => page::parse(text),
        Kind::Table => table::parse(text),
    }
}

/// 블럭과 행의 id 앞 글자
pub fn item_prefix(kind: Kind) -> char {
    match kind {
        Kind::Page => 'b',
        Kind::Table => 'r',
    }
}

pub fn id_of(m: &Object) -> Option<&str> {
    m.get("id").and_then(Value::as_str)
}

/// 한 줄에 하나씩
fn to_lines<'a>(head: &Object, items: impl Iterator<Item = &'a Object>) -> String {
    let mut out = line(head);
    for i in items {
        out.push_str(&line(i));
    }
    out
}

fn line(m: &Object) -> String {
    // Map 을 글자로 쓰는 일은 실패하지 않는다
    format!("{}\n", serde_json::to_string(m).unwrap_or_default())
}

/// 글을 줄로 나눈다. 첫 줄은 머리, 나머지는 항목이고 번호는 1부터 센다
fn read_lines(text: &str, errors: &mut Vec<String>) -> Option<(Object, Vec<(usize, Object)>)> {
    let mut head = None;
    let mut items = vec![];
    let body = text.strip_suffix('\n').unwrap_or(text);
    for (i, raw) in body.split('\n').enumerate() {
        let n = i + 1;
        match json::parse_object(raw) {
            Ok(m) if i == 0 => head = Some(m),
            Ok(m) => items.push((n, m)),
            Err(e) => errors.push(format!("{n}번째 줄: {e}")),
        }
    }
    Some((head?, items))
}

fn unknown_keys(m: &Object, known: &[&str], at: &str, errors: &mut Vec<String>) {
    for k in m.keys().filter(|k| !known.contains(&k.as_str())) {
        errors.push(format!("{at}: 정의에 없는 키 {k}"));
    }
}

fn version(m: &Object, errors: &mut Vec<String>) {
    if m.get("v") != Some(&Value::from(1)) {
        errors.push("1번째 줄: v 는 1 이어야 해요".into());
    }
}

/// 항목의 id. 없으면 None 이고, 모양이 틀리거나 이 파일에서 겹치면 오류다
fn item_id(
    m: &Object,
    prefix: char,
    at: &str,
    seen: &mut std::collections::HashSet<String>,
    errors: &mut Vec<String>,
) -> Option<String> {
    let v = m.get("id").filter(|v| !v.is_null())?;
    match v.as_str() {
        Some(s) if values::is_id(s, prefix) => {
            if !seen.insert(s.to_string()) {
                errors.push(format!("{at}: id {s} 가 두 번 나와요"));
            }
            Some(s.to_string())
        }
        _ => {
            errors.push(format!(
                "{at}: id 모양이 아니에요 ({}). 새 항목은 id 를 적지 마세요",
                values::show(v)
            ));
            None
        }
    }
}
