//! 글 조각. 글자, 사용자 멘션, 페이지 참조, 파일, 리마인더, 아이콘
use serde_json::{Map, Value, json};

use super::Object;
use super::paths::Kind;
use super::values::{has_time, is_date, safe_integer, show};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    /// 페이지를 가리키기만 한다
    Page(String),
    /// 하위 페이지의 자리
    Child(String),
    Table {
        id: String,
        calendar: bool,
    },
    File(String),
    User(i64),
}

pub struct Ref {
    /// 오류 문장 앞에 붙는 위치
    pub at: String,
    pub target: Target,
}

pub const REMIND_HELP: &str = "2026-12-01T14:00 모양의 실제 시각이어야 해요";

pub fn is_moment(s: &str) -> bool {
    is_date(s) && has_time(s)
}

/// 올린 파일의 id 모양
pub fn is_file_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 조각 목록을 저장하는 모양으로. 이웃한 글자는 합치고 빈 글자는 뺀다
pub fn pieces(
    v: Option<&Value>,
    breaks: bool,
    at: &str,
    refs: &mut Vec<Ref>,
    errors: &mut Vec<String>,
) -> Vec<Value> {
    let list = match v {
        None => return vec![],
        Some(Value::Array(a)) => a,
        Some(v) => {
            errors.push(format!(
                "{at}: 글은 조각의 목록이어야 해요. 받은 값 {}",
                show(v)
            ));
            return vec![];
        }
    };
    let mut out: Vec<Value> = vec![];
    for p in list {
        match p {
            Value::String(s) => {
                if let Err(why) = text(s, breaks) {
                    errors.push(format!("{at}: {why}"));
                    continue;
                }
                if s.is_empty() {
                    continue;
                }
                if let Some(Value::String(last)) = out.last_mut() {
                    last.push_str(s);
                } else {
                    out.push(p.clone());
                }
            }
            Value::Object(m) => match piece(m) {
                Ok(target) => {
                    if let Some(target) = target {
                        refs.push(Ref {
                            at: at.to_string(),
                            target,
                        });
                    }
                    out.push(p.clone());
                }
                Err(why) => errors.push(format!("{at}: {why}. 받은 값 {}", show(p))),
            },
            p => errors.push(format!("{at}: 글 조각이 아니에요. 받은 값 {}", show(p))),
        }
    }
    out
}

/// 코드 블럭의 글. 글자 조각만 있고 줄바꿈과 탭을 쓴다
pub fn code(v: Option<&Value>, at: &str, errors: &mut Vec<String>) -> Vec<Value> {
    let list = match v {
        None => return vec![],
        Some(Value::Array(a)) => a,
        Some(v) => {
            errors.push(format!(
                "{at}: 코드는 글자 조각의 목록이어야 해요. 받은 값 {}",
                show(v)
            ));
            return vec![];
        }
    };
    let mut joined = String::new();
    for p in list {
        match p {
            Value::String(s) => match text(s, true) {
                Ok(()) => joined.push_str(s),
                Err(why) => errors.push(format!("{at}: {why}")),
            },
            p => errors.push(format!(
                "{at}: 코드에는 글자만 쓸 수 있어요. 멘션이나 파일 같은 조각은 글자로 바꿔 주세요. 받은 값 {}",
                show(p)
            )),
        }
    }
    of_text(&joined).as_array().cloned().unwrap_or_default()
}

fn text(s: &str, breaks: bool) -> Result<(), &'static str> {
    for c in s.chars() {
        match c {
            '\n' if breaks => {}
            '\n' => return Err("여기에는 줄바꿈을 쓸 수 없어요"),
            '\t' => {}
            c if c.is_control() => return Err("글에 제어 문자를 쓸 수 없어요"),
            _ => {}
        }
    }
    Ok(())
}

fn piece(m: &Object) -> Result<Option<Target>, &'static str> {
    const HELP: &str =
        "글 조각은 글자이거나 user, page, file, remind, icon 가운데 하나만 있는 객체여야 해요";
    let (Some((k, v)), 1) = (m.iter().next(), m.len()) else {
        return Err(HELP);
    };
    match k.as_str() {
        "user" => match safe_integer(v) {
            Some(id) => Ok(Some(Target::User(id))),
            None => Err("user 는 사용자 번호여야 해요"),
        },
        "page" => match v.as_str().filter(|s| Kind::Page.is_id(s)) {
            Some(id) => Ok(Some(Target::Page(id.into()))),
            None => Err("page 는 페이지 id 여야 해요"),
        },
        "file" => match v.as_str().filter(|s| is_file_id(s)) {
            Some(id) => Ok(Some(Target::File(id.into()))),
            None => Err("file 은 파일 id 여야 해요"),
        },
        "remind" => match v.as_str().filter(|s| is_moment(s)) {
            Some(_) => Ok(None),
            None => Err("remind 는 2026-12-01T14:00 모양의 실제 시각이어야 해요"),
        },
        "icon" => match v.as_str().filter(|s| super::page::is_icon(s)) {
            Some(_) => Ok(None),
            None => Err("icon 은 아이콘 이름이어야 해요"),
        },
        _ => Err(HELP),
    }
}

/// 글자만. 페이지 참조는 제목으로 바꾼다
pub fn plain(list: &[Value], title: &dyn Fn(&str) -> Option<String>) -> String {
    let mut out = String::new();
    for p in list {
        match p {
            Value::String(s) => out.push_str(s),
            Value::Object(m) => {
                if let Some(t) = m.get("page").and_then(Value::as_str).and_then(title) {
                    out.push_str(&t);
                }
            }
            _ => {}
        }
    }
    out
}

pub fn list<'a>(m: &'a Map<String, Value>, key: &str) -> &'a [Value] {
    m.get(key).and_then(Value::as_array).map_or(&[], |a| a)
}

pub fn of_text(s: &str) -> Value {
    if s.is_empty() { json!([]) } else { json!([s]) }
}
