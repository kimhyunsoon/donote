//! 표 하나. 첫 줄은 열, 다음부터 행 하나가 한 줄이다
use std::collections::HashSet;

use serde_json::{Value, json};

use super::content::{self, Ref};
use super::values::{DATE_HELP, is_date, is_id, line, number, safe_integer, show};
use super::{Body, Object, Parsed, item_id, read_lines, to_lines, unknown_keys, version};

/// 열 종류와 자동 이름
pub const TYPES: [(&str, &str); 5] = [
    ("money", "숫자"),
    ("content", "내용"),
    ("check", "상태"),
    ("datetime", "일시"),
    ("kind", "구분"),
];
/// 숫자 열의 예전 자동 이름. 이미 있는 열은 이 이름을 지킨다
const OLD_MONEY: &str = "금액";
pub const COLORS: i64 = 12;
const MAX_NAME: usize = 100;

#[derive(Clone)]
pub struct Table {
    pub cols: Vec<Object>,
    pub rows: Vec<Object>,
}

impl Table {
    pub fn head(&self) -> Object {
        let mut m = Object::new();
        m.insert("v".into(), json!(1));
        m.insert(
            "cols".into(),
            self.cols.iter().cloned().map(Value::Object).collect(),
        );
        m
    }

    pub fn to_text(&self) -> String {
        to_lines(&self.head(), self.rows.iter())
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.rows.iter().position(|r| super::id_of(r) == Some(id))
    }

    pub fn col(&self, id: &str) -> Option<&Object> {
        self.cols.iter().find(|c| super::id_of(c) == Some(id))
    }

    pub fn has_datetime(&self) -> bool {
        self.cols.iter().any(|c| type_of(c) == "datetime")
    }

    /// 칸이 가진 페이지(child 조각). 놓인 순서다
    pub fn children(&self) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for r in &self.rows {
            for v in r.values() {
                let Some(list) = v.as_array() else { continue };
                let ids = list
                    .iter()
                    .filter_map(|p| p.get("child")?.as_str())
                    .filter(|id| !out.iter().any(|o| o == id))
                    .map(String::from)
                    .collect::<Vec<_>>();
                out.extend(ids);
            }
        }
        out
    }
}

pub fn type_of(col: &Object) -> &str {
    col.get("t").and_then(Value::as_str).unwrap_or("")
}

/// `일시`, `일시2` 처럼 종류 이름 뒤에 2부터 세는 번호
fn is_auto_name(name: &str, base: &str) -> bool {
    match name.strip_prefix(base) {
        Some("") => true,
        Some(n) => n.parse::<u32>().is_ok_and(|v| v >= 2 && v.to_string() == n),
        None => false,
    }
}

fn kinds(v: Option<&Value>, at: &str, errors: &mut Vec<String>) -> Vec<Value> {
    let Some(Value::Array(a)) = v else {
        errors.push(format!("{at}: kinds 목록이 필요해요 (없으면 빈 목록)"));
        return vec![];
    };
    let (mut ids, mut names) = (HashSet::new(), HashSet::new());
    let mut out = vec![];
    for (i, k) in a.iter().enumerate() {
        let at = format!("{at} {}번째 구분", i + 1);
        let Value::Object(m) = k else {
            errors.push(format!("{at}: 객체여야 해요"));
            continue;
        };
        unknown_keys(m, &["id", "name", "color"], &at, errors);
        let id = m
            .get("id")
            .and_then(Value::as_str)
            .filter(|s| is_id(s, 'k'));
        let name = line(m.get("name"), MAX_NAME).filter(|n| !n.is_empty());
        let color = m
            .get("color")
            .and_then(safe_integer)
            .filter(|n| (1..=COLORS).contains(n));
        match id {
            None => errors.push(format!("{at}: id 는 k_<id> 모양이어야 해요")),
            Some(id) if !ids.insert(id) => errors.push(format!("{at}: id {id} 가 두 번 나와요")),
            _ => {}
        }
        match &name {
            None => errors.push(format!("{at}: name 은 비어 있지 않은 한 줄 글자여야 해요")),
            Some(n) if !names.insert(n.clone()) => {
                errors.push(format!("{at}: 이름 {n} 이 두 번 나와요"))
            }
            _ => {}
        }
        if color.is_none() {
            errors.push(format!(
                "{at}: color 는 1 부터 {COLORS} 까지의 번호여야 해요"
            ));
        }
        out.push(json!({ "id": id, "name": name, "color": color }));
    }
    out
}

fn column(v: &Value, at: &str, errors: &mut Vec<String>) -> Option<Object> {
    let Value::Object(m) = v else {
        errors.push(format!("{at}: 객체여야 해요"));
        return None;
    };
    let before = errors.len();
    unknown_keys(m, &["id", "t", "name", "alias", "kinds"], at, errors);
    let id = m
        .get("id")
        .and_then(Value::as_str)
        .filter(|s| is_id(s, 'c'));
    if id.is_none() {
        errors.push(format!("{at}: id 는 c_<id> 모양이어야 해요"));
    }
    let Some((t, base)) = m
        .get("t")
        .and_then(Value::as_str)
        .and_then(|t| TYPES.iter().find(|(k, _)| *k == t))
    else {
        let names: Vec<&str> = TYPES.iter().map(|(k, _)| *k).collect();
        errors.push(format!("{at}: t 는 {} 중 하나여야 해요", names.join(", ")));
        return None;
    };
    let name = line(m.get("name"), MAX_NAME)
        .filter(|n| is_auto_name(n, base) || (*t == "money" && is_auto_name(n, OLD_MONEY)));
    if name.is_none() {
        errors.push(format!(
            "{at}: name 은 {base}, {base}2, {base}3 모양이어야 해요. 다른 이름은 alias 에 적어 주세요"
        ));
    }
    let mut out = Object::new();
    out.insert("id".into(), json!(id));
    out.insert("t".into(), json!(t));
    out.insert("name".into(), json!(name));
    match m.get("alias").filter(|v| !v.is_null()) {
        None => {}
        v => match line(v, MAX_NAME) {
            Some(a) if a.is_empty() => {}
            Some(a) => {
                out.insert("alias".into(), json!(a));
            }
            None => errors.push(format!("{at}: alias 는 한 줄 글자여야 해요")),
        },
    }
    if *t == "kind" {
        let list = kinds(m.get("kinds"), at, errors);
        out.insert("kinds".into(), Value::Array(list));
    } else if m.contains_key("kinds") {
        errors.push(format!("{at}: kinds 는 kind 열에만 쓸 수 있어요"));
    }
    (errors.len() == before).then_some(out)
}

/// 칸 하나를 저장하는 모양으로. 빈 칸이면 None
fn cell(
    col: &Object,
    v: &Value,
    at: &str,
    refs: &mut Vec<Ref>,
    errors: &mut Vec<String>,
) -> Option<Value> {
    let (ok, why) = match type_of(col) {
        "content" => {
            let list = content::pieces(Some(v), true, at, refs, errors);
            return (!list.is_empty()).then_some(Value::Array(list));
        }
        "money" => (
            number(v),
            "따옴표 없는 수여야 해요(소수는 6자리까지)".to_string(),
        ),
        "check" => match v {
            Value::Bool(false) => return None,
            v => (v.is_boolean(), "true 또는 false 여야 해요".into()),
        },
        "datetime" => (v.as_str().is_some_and(is_date), DATE_HELP.into()),
        _ => {
            let list = content::list(col, "kinds");
            (
                list.iter().any(|k| k["id"] == *v),
                "이 열의 kinds 에 있는 id 여야 해요".into(),
            )
        }
    };
    if !ok {
        errors.push(format!("{at}: {why}. 받은 값 {}", show(v)));
        return None;
    }
    Some(v.clone())
}

/// 화면이 보낸 열
pub fn one(v: &Value) -> Result<Object, String> {
    let mut errors = vec![];
    column(v, "열", &mut errors).ok_or_else(|| errors.join(" / "))
}

/// 화면이 보낸 칸. 빈 칸이면 None
pub fn value(col: &Object, v: &Value) -> Result<Option<Value>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let mut errors = vec![];
    let out = cell(col, v, "칸", &mut vec![], &mut errors);
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(errors.join(" / "))
    }
}

pub fn parse(text: &str) -> Result<Parsed, Vec<String>> {
    let mut errors = vec![];
    let Some((first, lines)) = read_lines(text, &mut errors) else {
        return Err(errors);
    };
    version(&first, &mut errors);
    unknown_keys(&first, &["v", "cols"], "1번째 줄", &mut errors);
    let mut cols: Vec<Object> = vec![];
    match first.get("cols") {
        Some(Value::Array(a)) if !a.is_empty() => {
            let (mut ids, mut names) = (HashSet::new(), HashSet::new());
            for (i, c) in a.iter().enumerate() {
                let at = format!("{}번째 열", i + 1);
                let Some(c) = column(c, &at, &mut errors) else {
                    continue;
                };
                let get = |k: &str| c[k].as_str().unwrap_or("").to_string();
                if !ids.insert(get("id")) {
                    errors.push(format!("{at}: id {} 가 두 번 나와요", get("id")));
                }
                if !names.insert(get("name")) {
                    errors.push(format!("{at}: 이름 {} 이 두 번 나와요", get("name")));
                }
                cols.push(c);
            }
        }
        _ => errors.push("1번째 줄: cols 에 열이 하나 이상 있어야 해요".into()),
    }
    // 열이 틀렸으면 행의 오류는 모두 그 결과라 열부터 알린다
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut rows = vec![];
    let mut refs = vec![];
    let mut seen = HashSet::new();
    for (n, m) in lines {
        let at = format!("{n}번째 줄");
        let id = item_id(&m, 'r', &at, &mut seen, &mut errors);
        let at = match &id {
            Some(id) => format!("{at}({id})"),
            None => at,
        };
        let col = |k: &str| cols.iter().any(|c| c["id"] == k);
        for k in m.keys().filter(|k| *k != "id" && !col(k)) {
            errors.push(format!("{at}: 정의에 없는 키 {k}"));
        }
        let mut row = Object::new();
        if let Some(id) = id {
            row.insert("id".into(), json!(id));
        }
        for c in &cols {
            let key = c["id"].as_str().unwrap_or("");
            let Some(v) = m.get(key).filter(|v| !v.is_null()) else {
                continue;
            };
            let at = format!("{at} {key}");
            if let Some(v) = cell(c, v, &at, &mut refs, &mut errors) {
                row.insert(key.into(), v);
            }
        }
        rows.push(row);
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Parsed {
        body: Body::Table(Table { cols, rows }),
        refs,
    })
}
