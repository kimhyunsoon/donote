//! 외부 AI 의 Pensieve 도구. 키 주인의 기억만 읽고 쓴다
use chrono::NaiveDate;
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::core::db;
use crate::mcp::keys::Key;
use crate::mcp::pages::{Fail, Out};
use crate::pensieve::store::{self, Error, Who};
use crate::pensieve::{AREAS, KINDS, today};

const GUIDE: &str = include_str!("pensieve_guide.md");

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

/// 안내 글과 Pensieve 안의 규칙
pub fn guide(key: &Key, _args: &Value) -> Out {
    with(key, |c, who, today| {
        let rules = store::house_rules(c, who, today)?;
        let mut v = json!({
            "guide": GUIDE,
            "today": today.format("%Y-%m-%d").to_string(),
            "kinds": KINDS,
            "areas": AREAS,
            "rules": rules,
        });
        if v["rules"].as_array().is_some_and(Vec::is_empty) {
            v["rules_note"] = json!(
                "아직 Pensieve 안의 규칙이 없어요. 무엇을 남길지 사용자와 정하면 kind rule, areas [tools], tags [pensieve] 로 남겨 주세요"
            );
        }
        Ok(v)
    })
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

pub fn write(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::write(c, who, args, today))
}

pub fn link(key: &Key, args: &Value) -> Out {
    with(key, |c, who, today| store::link(c, who, args, today))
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
