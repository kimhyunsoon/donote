//! 글 조각. 글자, 서식 있는 글자, 사용자 멘션, 페이지 참조, 파일, 리마인더, 아이콘
//! 서식 있는 글자는 {"s": 글자, "b": true, "code": true} 이고 b(굵게)와 code(글 속 코드)는 켠 것만 적는다
use serde_json::{Map, Value, json};

use super::Object;
use super::paths::Kind;
use super::values::{has_time, is_date, safe_integer, show};

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    /// 페이지를 가리키기만 한다
    Page(String),
    /// 하위 페이지의 자리. 페이지의 page 블럭이나 표 칸의 child 조각이다
    Child(String),
    Table {
        id: String,
        calendar: bool,
    },
    File(String),
    User(i64),
    /// Pensieve 기억. 페이지와 표에는 쓸 수 없다
    Memory(String),
}

pub struct Ref {
    /// 오류 문장 앞에 붙는 위치
    pub at: String,
    pub target: Target,
}

pub const REMIND_HELP: &str = "2026-12-01T14:00 모양의 실제 시각이어야 해요";
pub const BY_HELP: &str = "by 는 리마인더를 건 사용자 번호여야 해요";

/// 리마인더를 건 사람. 없는 사용자여도 문서는 받고 알릴 때 건너뛴다
pub fn is_owner(v: &Value) -> bool {
    safe_integer(v).is_some_and(|n| n > 0)
}

pub fn is_moment(s: &str) -> bool {
    is_date(s) && has_time(s)
}

/// 올린 파일의 id 모양
pub fn is_file_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// 서식 있는 글자의 서식 (굵게, 글 속 코드)
type Marks = (bool, bool);

/// 서식 있는 글자 조각이면 글자와 서식
pub fn styled(m: &Object) -> Option<(&str, Marks)> {
    let s = m.get("s")?.as_str()?;
    let on = |k: &str| m.get(k) == Some(&Value::Bool(true));
    Some((s, (on("b"), on("code"))))
}

/// 글자 조각이면 그 글자(서식이 있어도)
pub fn text_of(v: &Value) -> Option<&str> {
    match v {
        Value::String(s) => Some(s),
        Value::Object(m) => styled(m).map(|(s, _)| s),
        _ => None,
    }
}

/// 저장하는 모양의 글자 조각. 서식이 없으면 문자열이다
fn styled_piece(s: &str, (b, code): Marks) -> Value {
    if !b && !code {
        return Value::String(s.into());
    }
    let mut m = Map::new();
    m.insert("s".into(), Value::String(s.into()));
    if b {
        m.insert("b".into(), Value::Bool(true));
    }
    if code {
        m.insert("code".into(), Value::Bool(true));
    }
    Value::Object(m)
}

fn marks_of(v: &Value) -> Option<Marks> {
    match v {
        Value::String(_) => Some((false, false)),
        Value::Object(m) => styled(m).map(|(_, k)| k),
        _ => None,
    }
}

fn check_styled(m: &Object) -> Result<(&str, Marks), &'static str> {
    const HELP: &str = "서식 있는 글자는 s(글자)와 켠 서식 b, code(true)만 있는 객체여야 해요";
    if m.keys().any(|k| !matches!(k.as_str(), "s" | "b" | "code")) {
        return Err(HELP);
    }
    if m.iter()
        .any(|(k, v)| k != "s" && v != &Value::Bool(true) && v != &Value::Bool(false))
    {
        return Err(HELP);
    }
    styled(m).ok_or(HELP)
}

/// 조각 목록을 저장하는 모양으로. 서식이 같은 이웃 글자는 합치고 빈 글자는 뺀다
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
        let found = match p {
            Value::String(s) => Some(Ok((s.as_str(), (false, false)))),
            Value::Object(m) if m.contains_key("s") => Some(check_styled(m)),
            _ => None,
        };
        if let Some(found) = found {
            let (s, marks) = match found {
                Ok(x) => x,
                Err(why) => {
                    errors.push(format!("{at}: {why}. 받은 값 {}", show(p)));
                    continue;
                }
            };
            if let Err(why) = text(s, breaks) {
                errors.push(format!("{at}: {why}"));
                continue;
            }
            if s.is_empty() {
                continue;
            }
            let joined = match out.last() {
                Some(last) if marks_of(last) == Some(marks) => {
                    text_of(last).map(|t| format!("{t}{s}"))
                }
                _ => None,
            };
            match joined {
                Some(t) => *out.last_mut().expect("last") = styled_piece(&t, marks),
                None => out.push(styled_piece(s, marks)),
            }
            continue;
        }
        match p {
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
        // 서식 있는 글자는 서식을 풀어 글자로 둔다
        if let Some(s) = text_of(p) {
            match text(s, true) {
                Ok(()) => joined.push_str(s),
                Err(why) => errors.push(format!("{at}: {why}")),
            }
            continue;
        }
        errors.push(format!(
            "{at}: 코드에는 글자만 쓸 수 있어요. 멘션이나 파일 같은 조각은 글자로 바꿔 주세요. 받은 값 {}",
            show(p)
        ));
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
    const HELP: &str = "글 조각은 글자이거나, s 와 서식(b, code)이 있는 객체이거나, user, page, child, file, remind, icon 가운데 하나만 있는 객체여야 해요. remind 에는 건 사람 by 를 함께 적을 수 있어요";
    if let Some(at) = m.get("remind") {
        let by = m.get("by");
        if m.len() != 1 + usize::from(by.is_some()) {
            return Err(HELP);
        }
        if by.is_some_and(|by| !is_owner(by)) {
            return Err(BY_HELP);
        }
        return match at.as_str().filter(|s| is_moment(s)) {
            Some(_) => Ok(None),
            None => Err("remind 는 2026-12-01T14:00 모양의 실제 시각이어야 해요"),
        };
    }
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
        "child" => match v.as_str().filter(|s| Kind::Page.is_id(s)) {
            Some(id) => Ok(Some(Target::Child(id.into()))),
            None => Err("child 는 페이지 id 여야 해요"),
        },
        "file" => match v.as_str().filter(|s| is_file_id(s)) {
            Some(id) => Ok(Some(Target::File(id.into()))),
            None => Err("file 은 파일 id 여야 해요"),
        },
        "memory" => match v.as_str().filter(|s| super::values::is_id(s, 'm')) {
            Some(id) => Ok(Some(Target::Memory(id.into()))),
            None => Err("memory 는 기억 id(m_ 로 시작)여야 해요"),
        },
        "icon" => match v.as_str().filter(|s| super::page::is_icon(s)) {
            Some(_) => Ok(None),
            None => Err("icon 은 아이콘 이름이어야 해요"),
        },
        _ => Err(HELP),
    }
}

/// 글자만. 페이지 참조는 제목으로, 파일은 이름으로 바꾼다
pub fn plain(
    list: &[Value],
    title: &dyn Fn(&str) -> Option<String>,
    file: &dyn Fn(&str) -> Option<String>,
) -> String {
    let mut out = String::new();
    for p in list {
        match p {
            Value::String(s) => out.push_str(s),
            Value::Object(m) => {
                if let Some((s, _)) = styled(m) {
                    out.push_str(s);
                } else if let Some(t) = (m.get("page").or_else(|| m.get("child")))
                    .and_then(Value::as_str)
                    .and_then(title)
                {
                    out.push_str(&t);
                } else if let Some(n) = m.get("file").and_then(Value::as_str).and_then(file) {
                    out.push_str(&n);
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
