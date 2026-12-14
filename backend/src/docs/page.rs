//! 페이지 하나. 첫 줄은 머리, 다음부터 블럭 하나가 한 줄이고 줄 순서가 화면 순서다
use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Value, json};

use super::content::{self, REMIND_HELP, Ref, Target, is_file_id, is_moment};
use super::paths::Kind;
use super::values::{line, safe_integer, show};
use super::{Body, Object, Parsed, item_id, read_lines, to_lines, unknown_keys, version};

pub const MAX_TITLE: usize = 200;
/// 들여쓰기의 가장 깊은 단계. 0 은 적지 않는다
pub const MAX_INDENT: i64 = 6;
const WIDTHS: std::ops::RangeInclusive<i64> = 48..=4000;

const TYPES: [&str; 12] = [
    "text", "heading", "check", "bullet", "number", "toggle", "remind", "code", "page", "pageref",
    "file", "table",
];

static ICON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9-]{1,40}$").unwrap());
static LANG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[a-z0-9+#-]{1,20}$").unwrap());

pub fn is_icon(s: &str) -> bool {
    ICON.is_match(s)
}

#[derive(Clone)]
pub struct Page {
    pub title: String,
    pub icon: Option<String>,
    pub parent: Option<String>,
    pub blocks: Vec<Object>,
}

impl Page {
    pub fn head(&self) -> Object {
        let mut m = Object::new();
        m.insert("v".into(), json!(1));
        m.insert("title".into(), json!(self.title));
        m.insert("icon".into(), json!(self.icon));
        m.insert("parent".into(), json!(self.parent));
        m
    }

    pub fn to_text(&self) -> String {
        to_lines(&self.head(), self.blocks.iter())
    }

    pub fn position(&self, id: &str) -> Option<usize> {
        self.blocks.iter().position(|b| super::id_of(b) == Some(id))
    }
}

pub fn title(v: Option<&Value>) -> Option<String> {
    line(v, MAX_TITLE)
}

/// 빈 것은 None
pub fn icon(v: Option<&Value>) -> Result<Option<String>, &'static str> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if is_icon(s) => Ok(Some(s.clone())),
        Some(_) => Err("icon 은 아이콘 이름이거나 null 이어야 해요"),
    }
}

pub fn kind_of(block: &Object) -> &str {
    block.get("t").and_then(Value::as_str).unwrap_or("")
}

/// 하위 페이지나 표를 가진 블럭이 가리키는 것
pub fn owned(block: &Object) -> Option<(&str, &str)> {
    let t = kind_of(block);
    match t {
        "page" | "table" => Some((t, block.get(t)?.as_str()?)),
        _ => None,
    }
}

fn head(m: &Object, errors: &mut Vec<String>) -> Page {
    version(m, errors);
    unknown_keys(m, &["v", "title", "icon", "parent"], "1번째 줄", errors);
    let title = title(m.get("title"));
    if title.is_none() {
        errors.push(format!(
            "1번째 줄: title 은 {MAX_TITLE}자까지의 한 줄 글자여야 해요"
        ));
    }
    let icon = icon(m.get("icon")).unwrap_or_else(|why| {
        errors.push(format!("1번째 줄: {why}"));
        None
    });
    let parent = match m.get("parent") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if Kind::Page.is_id(s) => Some(s.clone()),
        Some(_) => {
            errors.push("1번째 줄: parent 는 페이지 id 이거나 null 이어야 해요".into());
            None
        }
    };
    Page {
        title: title.unwrap_or_default(),
        icon,
        parent,
        blocks: vec![],
    }
}

/// 블럭 하나를 저장하는 모양으로. 오류가 있으면 None
pub fn block(
    m: &Object,
    at: &str,
    id: Option<String>,
    refs: &mut Vec<Ref>,
    errors: &mut Vec<String>,
) -> Option<Object> {
    let before = errors.len();
    let Some(t) = m
        .get("t")
        .and_then(Value::as_str)
        .filter(|t| TYPES.contains(t))
    else {
        errors.push(format!("{at}: t 는 {} 중 하나여야 해요", TYPES.join(", ")));
        return None;
    };
    let mut out = Object::new();
    if let Some(id) = id {
        out.insert("id".into(), json!(id));
    }
    out.insert("t".into(), json!(t));
    let mut known = vec!["id", "t", "indent"];
    match m.get("indent").filter(|v| !v.is_null()).map(safe_integer) {
        None | Some(Some(0)) => {}
        Some(Some(n @ 1..=MAX_INDENT)) => {
            out.insert("indent".into(), json!(n));
        }
        Some(_) => errors.push(format!(
            "{at}: indent 는 0 부터 {MAX_INDENT} 까지의 정수여야 해요"
        )),
    }
    let mut push = |target| {
        refs.push(Ref {
            at: at.to_string(),
            target,
        })
    };
    match t {
        "heading" => {
            known.push("level");
            match m.get("level").and_then(safe_integer) {
                Some(n @ 1..=3) => {
                    out.insert("level".into(), json!(n));
                }
                _ => errors.push(format!("{at}: level 은 1, 2, 3 중 하나여야 해요")),
            }
        }
        "check" => {
            known.push("on");
            match m.get("on") {
                Some(Value::Bool(on)) => {
                    out.insert("on".into(), json!(on));
                }
                _ => errors.push(format!("{at}: on 은 true 또는 false 여야 해요")),
            }
        }
        "remind" => {
            known.extend(["at", "by"]);
            match m.get("at").and_then(Value::as_str).filter(|s| is_moment(s)) {
                Some(s) => {
                    out.insert("at".into(), json!(s));
                }
                None => errors.push(format!("{at}: at 은 {REMIND_HELP}")),
            }
            match m.get("by") {
                None => {}
                Some(by) if content::is_owner(by) => {
                    out.insert("by".into(), by.clone());
                }
                Some(_) => errors.push(format!("{at}: {}", content::BY_HELP)),
            }
        }
        "page" | "pageref" => {
            known.push("page");
            match m
                .get("page")
                .and_then(Value::as_str)
                .filter(|s| Kind::Page.is_id(s))
            {
                Some(p) => {
                    out.insert("page".into(), json!(p));
                    push(match t {
                        "page" => Target::Child(p.into()),
                        _ => Target::Page(p.into()),
                    });
                }
                None => errors.push(format!("{at}: page 는 페이지 id 여야 해요")),
            }
        }
        "file" => {
            known.extend(["file", "as", "w"]);
            match m
                .get("file")
                .and_then(Value::as_str)
                .filter(|s| is_file_id(s))
            {
                Some(f) => {
                    out.insert("file".into(), json!(f));
                    push(Target::File(f.into()));
                }
                None => errors.push(format!("{at}: file 은 파일 id 여야 해요")),
            }
            let shown = m.get("as").and_then(Value::as_str);
            match shown {
                Some(s @ ("thumb" | "file")) => {
                    out.insert("as".into(), json!(s));
                }
                _ => errors.push(format!("{at}: as 는 thumb, file 중 하나여야 해요")),
            }
            match m.get("w").filter(|v| !v.is_null()) {
                None => {}
                Some(_) if shown != Some("thumb") => {
                    errors.push(format!("{at}: w 는 thumb 일 때만 쓸 수 있어요"))
                }
                Some(v) => match safe_integer(v).filter(|n| WIDTHS.contains(n)) {
                    Some(n) => {
                        out.insert("w".into(), json!(n));
                    }
                    None => errors.push(format!(
                        "{at}: w 는 {} 부터 {} 까지의 정수여야 해요",
                        WIDTHS.start(),
                        WIDTHS.end()
                    )),
                },
            }
        }
        "table" => {
            known.extend(["view", "table"]);
            let view = m.get("view").and_then(Value::as_str);
            match view {
                Some(s @ ("table" | "calendar")) => {
                    out.insert("view".into(), json!(s));
                }
                _ => errors.push(format!("{at}: view 는 table, calendar 중 하나여야 해요")),
            }
            match m
                .get("table")
                .and_then(Value::as_str)
                .filter(|s| Kind::Table.is_id(s))
            {
                Some(id) => {
                    out.insert("table".into(), json!(id));
                    push(Target::Table {
                        id: id.into(),
                        calendar: view == Some("calendar"),
                    });
                }
                None => errors.push(format!("{at}: table 은 표 id 여야 해요")),
            }
        }
        "code" => {
            known.extend(["lang", "c"]);
            match m.get("lang").filter(|v| !v.is_null()) {
                None => {}
                Some(Value::String(s)) if LANG.is_match(s) => {
                    out.insert("lang".into(), json!(s));
                }
                Some(_) => errors.push(format!(
                    "{at}: lang 은 영문 소문자, 숫자, +, #, - 로 된 20자까지의 이름이거나 없어야 해요"
                )),
            }
            out.insert(
                "c".into(),
                Value::Array(content::code(m.get("c"), at, errors)),
            );
        }
        _ => {}
    }
    if matches!(
        t,
        "text" | "heading" | "check" | "bullet" | "number" | "toggle" | "remind"
    ) {
        known.push("c");
        let breaks = matches!(t, "text" | "bullet" | "number" | "toggle");
        let from = refs.len();
        let c = content::pieces(m.get("c"), breaks, at, refs, errors);
        if refs[from..]
            .iter()
            .any(|r| matches!(r.target, Target::Child(_)))
        {
            errors.push(format!(
                "{at}: child 조각은 표 칸에만 쓸 수 있어요. 페이지 참조는 page 로 적어 주세요"
            ));
        }
        out.insert("c".into(), Value::Array(c));
    }
    unknown_keys(m, &known, at, errors);
    (errors.len() == before).then_some(out)
}

pub fn parse(text: &str) -> Result<Parsed, Vec<String>> {
    let mut errors = vec![];
    let Some((first, lines)) = read_lines(text, &mut errors) else {
        return Err(errors);
    };
    let mut page = head(&first, &mut errors);
    let mut refs = vec![];
    let mut seen = HashSet::new();
    for (n, m) in lines {
        let at = format!("{n}번째 줄");
        let id = item_id(&m, 'b', &at, &mut seen, &mut errors);
        let at = match &id {
            Some(id) => format!("{at}({id})"),
            None => at,
        };
        if let Some(b) = block(&m, &at, id, &mut refs, &mut errors) {
            page.blocks.push(b);
        }
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    Ok(Parsed {
        body: Body::Page(page),
        refs,
    })
}

/// 화면이 보낸 블럭. id 가 꼭 있어야 한다
pub fn one(v: &Value) -> Result<Object, String> {
    let Value::Object(m) = v else {
        return Err(format!("블럭은 객체여야 해요. 받은 값 {}", show(v)));
    };
    let mut errors = vec![];
    let id = item_id(m, 'b', "블럭", &mut HashSet::new(), &mut errors);
    if id.is_none() {
        errors.push("블럭: id 가 필요해요".into());
    }
    match block(m, "블럭", id, &mut vec![], &mut errors) {
        Some(b) if errors.is_empty() => Ok(b),
        _ => Err(errors.join(" / ")),
    }
}
