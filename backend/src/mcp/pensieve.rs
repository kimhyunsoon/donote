//! 외부 AI 의 Pensieve 도구. 키 주인의 기억만 읽고 쓴다
use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::core::db;
use crate::mcp::keys::{Key, Scope};
use crate::mcp::pages::{Fail, Out};
use crate::pensieve::store::{self, Error, Who};
use crate::pensieve::{AREAS, KINDS, today};

const GUIDE: &str = include_str!("pensieve_guide.md");
const WRITE_GUIDE: &str = include_str!("pensieve_write.md");

fn fail(e: Error) -> Fail {
    match e {
        Error::Bad(why) => Fail::Tool(why, None),
        Error::Changed(why, now) => Fail::Tool(why, Some(json!({ "now": now }))),
        Error::Db(e) => Fail::Internal(e.to_string().into()),
    }
}

/// 연결 하나를 잡고 키 주인으로 부른다
fn with(key: &Key, f: impl FnOnce(&Connection, Who, NaiveDate) -> store::Result<Value>) -> Out {
    let who = Who {
        user: key.user_id,
        key: Some(key.id),
    };
    let c = db::conn();
    f(&c, who, today()).map_err(fail)
}

/// 안내 글, Pensieve 안의 규칙, 전역 규칙, 작업 폴더의 프로젝트. `brief` 면 시작 훅이 그대로 낼 글 하나,
/// `topic` 이 `write` 면 쓰기 안내와 쓰기 쪽 안의 규칙 전문. 쓰기 쪽 전문은 쓸 때만 읽게 해 시작을 줄인다
pub fn guide(key: &Key, args: &Value) -> Out {
    match args.get("topic") {
        None | Some(Value::Null) => {}
        Some(t) if t == store::PHASE_WRITE => return write_guide(key),
        Some(_) => {
            return Err(Fail::Tool(
                "topic 은 write 만 있어요. 전체 안내는 topic 없이 불러 주세요".into(),
                None,
            ));
        }
    }
    let cwd = args
        .get("cwd")
        .and_then(Value::as_str)
        .filter(|x| !x.is_empty());
    let brief = args.get("brief").and_then(Value::as_bool).unwrap_or(false);
    let writable = key.allows(Scope::PensieveWrite);
    with(key, |c, who, today| {
        let rules = store::house_rules(c, who, today)?;
        let mut start = store::start(c, who, cwd, today)?;
        if start["setup"] == "offer" && !writable {
            start["setup"] = json!("offer_read");
        }
        let day = today.format("%Y-%m-%d").to_string();
        if brief {
            return Ok(json!({
                "today": day,
                "text": store::start_text(&rules, &start, cwd, today),
            }));
        }
        let rules: Vec<Value> = rules
            .into_iter()
            .map(|mut r| {
                if r["phase"] == store::PHASE_WRITE
                    && let Some(m) = r.as_object_mut()
                {
                    m.remove("text");
                }
                r
            })
            .collect();
        let mut v = json!({
            "guide": GUIDE,
            "today": day,
            "kinds": KINDS,
            "areas": AREAS,
            "rules": rules,
            "global": start["global"],
            "overdue": start["overdue"],
            "improve": start["improve"],
            "improve_ripe": start["improve_ripe"],
            "rejected": start["rejected"],
        });
        if cwd.is_some() {
            v["projects"] = start["projects"].clone();
        }
        if let Some(text) = store::setup_text(start["setup"].as_str()) {
            v["setup"] = json!(text);
        }
        Ok(v)
    })
}

fn write_guide(key: &Key) -> Out {
    with(key, |c, who, today| {
        let rules: Vec<Value> = store::house_rules(c, who, today)?
            .into_iter()
            .filter(|r| r["phase"] == store::PHASE_WRITE)
            .collect();
        Ok(json!({
            "guide": WRITE_GUIDE,
            "today": today.format("%Y-%m-%d").to_string(),
            "kinds": KINDS,
            "areas": AREAS,
            "rules": rules,
        }))
    })
}

/// 처음 설정: 기본 안의 규칙 문구 보기, 고른 것 넣기, 하지 않기
pub fn setup(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::setup(c, who, args, today))
}

pub fn search(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::search(c, who, args, today))
}

pub fn get(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::get(c, who, args, today))
}

pub fn projects(key: &Key, _args: &Value) -> Out {
    with(key, store::projects)
}

pub fn impact(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::impact(c, who, args, today))
}

pub fn due(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::due(c, who, args, today))
}

/// 목록이나 객체 칸을 JSON 글로 감싸 보내는 클라이언트가 있어, 그 글이 같은 꼴의 JSON 이면 풀어서 받는다.
/// 푼 값은 다른 값과 같은 검사를 탄다
fn unquoted(args: &Value, fields: &[&str]) -> Value {
    let mut out = args.clone();
    for f in fields {
        let Some(Value::String(raw)) = args.get(*f) else {
            continue;
        };
        let t = raw.trim();
        if !(t.starts_with('[') || t.starts_with('{')) {
            continue;
        }
        if let Ok(v @ (Value::Array(_) | Value::Object(_))) = serde_json::from_str::<Value>(t) {
            out[*f] = v;
        }
    }
    out
}

const WRITE_LISTS: &[&str] = &[
    "keys",
    "areas",
    "sources",
    "body",
    "links",
    "props",
    "add_keys",
    "add_sources",
];

pub fn write(key: &Key, args: &Value) -> Out {
    let args = unquoted(args, WRITE_LISTS);
    with(key, |c, who, today| store::write(c, who, &args, today))
}

pub fn link(key: &Key, args: &Value) -> Out {
    let args = unquoted(args, &["add", "close"]);
    with(key, |c, who, today| store::link(c, who, &args, today))
}

pub fn retire(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::retire(c, who, args, today))
}

pub fn extend(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::extend(c, who, args, today))
}

pub fn forget(key: &Key, args: &Value) -> Out {
    with(key, |c, who, _| store::forget(c, who, args))
}

pub fn cursor(key: &Key, args: &Value) -> Out {
    with(key, |c, who, _| store::cursors(c, who, args))
}

pub fn cursor_set(key: &Key, args: &Value) -> Out {
    with(key, |c, who, _| store::set_cursor(c, who, args))
}
