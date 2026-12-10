//! 문서에서 멘션과 리마인더가 놓인 자리. 자리는 블럭 id 이거나 '표 행 열' 이라 페이지를 옮겨도 같다
use std::collections::HashMap;

use serde_json::{Value, json};

use crate::core::db::{self, Result};
use crate::docs::library::{Doc, Snapshot};
use crate::docs::page::{kind_of, owned};
use crate::docs::paths;
use crate::docs::table::type_of;
use crate::docs::{Body, Object, content, id_of};

/// 알림에 보이는 글의 길이
const MAX_TEXT: usize = 200;
/// 멘션의 앞뒤에서 견줄 글자
const NEAR: usize = 20;

/// 이름으로 보일 것
pub struct Names {
    users: HashMap<i64, String>,
    files: HashMap<String, String>,
}

impl Names {
    pub fn load() -> Result<Names> {
        let c = db::conn();
        let users = db::all(&c, "SELECT id, name FROM users", &[])?;
        let files = db::all(&c, "SELECT id, name FROM files", &[])?;
        let text = |r: &db::Row, k: &str| db::text(r, k).map(String::from);
        Ok(Names {
            users: users
                .iter()
                .filter_map(|r| Some((db::int(r, "id")?, text(r, "name")?)))
                .collect(),
            files: files
                .iter()
                .filter_map(|r| Some((text(r, "id")?, text(r, "name")?)))
                .collect(),
        })
    }

    pub fn user(&self, id: i64) -> &str {
        self.users.get(&id).map_or("없는 사용자", String::as_str)
    }

    /// 한 줄로. 리마인더는 빼고 나머지 조각은 이름으로 바꾼다
    pub fn line(&self, now: &Snapshot, list: &[Value]) -> String {
        let mut out = String::new();
        for p in list {
            if let Some(t) = crate::docs::content::text_of(p) {
                out.push_str(t);
                continue;
            }
            let Value::Object(m) = p else {
                continue;
            };
            if let Some(u) = m.get("user").and_then(Value::as_i64) {
                out.push('@');
                out.push_str(self.user(u));
            } else if let Some(p) = m.get("page").and_then(Value::as_str) {
                out.push_str(now.page(p).map_or("", |p| p.title.as_str()));
            } else if let Some(f) = m.get("file").and_then(Value::as_str) {
                out.push_str(self.files.get(f).map_or("", String::as_str));
            }
        }
        let line = out.split_whitespace().collect::<Vec<_>>().join(" ");
        match line.char_indices().nth(MAX_TEXT) {
            Some((i, _)) => format!("{}...", &line[..i]),
            None => line,
        }
    }
}

/// 자리 하나
pub struct Found {
    pub page: String,
    pub title: String,
    pub text: String,
    block: String,
    cell: Option<(String, String)>,
}

impl Found {
    /// 화면이 찾아갈 곳
    pub fn spot(&self) -> Value {
        match &self.cell {
            Some((row, col)) => json!({ "block": self.block, "row": row, "col": col }),
            None => json!({ "block": self.block }),
        }
    }
}

/// (자리, 글, 리마인더 블럭이면 그 블럭)
type Item<'a> = (String, &'a [Value], Option<&'a Object>);

fn items<'a>(doc: &'a Doc) -> impl Iterator<Item = Item<'a>> {
    let mut out: Vec<Item<'a>> = vec![];
    match doc.parsed.as_ref().map(|p| &p.body) {
        Ok(Body::Page(p)) => {
            for b in &p.blocks {
                let Some(id) = id_of(b) else { continue };
                let remind = (kind_of(b) == "remind").then_some(b);
                out.push((id.to_string(), content::list(b, "c"), remind));
            }
        }
        Ok(Body::Table(t)) => {
            let cols: Vec<&str> = t
                .cols
                .iter()
                .filter(|c| type_of(c) == "content")
                .filter_map(id_of)
                .collect();
            for r in &t.rows {
                let Some(row) = id_of(r) else { continue };
                for c in &cols {
                    let list = content::list(r, c);
                    if !list.is_empty() {
                        out.push((format!("{} {row} {c}", doc.id), list, None));
                    }
                }
            }
        }
        Err(_) => {}
    }
    out.into_iter()
}

/// 리마인더 하나. 건 사람을 모르는 예전 것은 `by` 가 없다
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Reminder {
    pub place: String,
    pub at: String,
    pub by: Option<i64>,
}

pub fn reminders(doc: &Doc) -> Vec<Reminder> {
    let mut out = vec![];
    for (place, list, block) in items(doc) {
        let found = |m: &Object, key: &str| {
            Some(Reminder {
                place: place.clone(),
                at: m.get(key)?.as_str()?.to_string(),
                by: m.get("by").and_then(Value::as_i64),
            })
        };
        out.extend(block.and_then(|b| found(b, "at")));
        let pieces = list.iter().filter_map(Value::as_object);
        out.extend(pieces.filter_map(|m| found(m, "remind")));
    }
    out
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Mention {
    pub place: String,
    pub user: i64,
    before: String,
    after: String,
}

impl Mention {
    /// 한쪽 글이 같으면 자리를 옮긴 것으로 본다
    pub fn moved_from(&self, old: &Mention) -> bool {
        self.user == old.user && (self.before == old.before || self.after == old.after)
    }
}

pub fn mentions(doc: &Doc) -> Vec<Mention> {
    let mut out: Vec<Mention> = vec![];
    for (place, list, _) in items(doc) {
        for (i, p) in list.iter().enumerate() {
            let Some(user) = p.get("user").and_then(Value::as_i64) else {
                continue;
            };
            if out.iter().any(|m| m.place == place && m.user == user) {
                continue;
            }
            let text = |v: Option<&Value>| v.map(near).unwrap_or_default();
            let before = text(i.checked_sub(1).and_then(|i| list.get(i)));
            let after = text(list.get(i + 1));
            out.push(Mention {
                place: place.clone(),
                user,
                before: before
                    .chars()
                    .skip(before.chars().count().saturating_sub(NEAR))
                    .collect(),
                after: after.chars().take(NEAR).collect(),
            });
        }
    }
    out
}

fn near(v: &Value) -> String {
    match crate::docs::content::text_of(v) {
        Some(s) => s.trim().to_string(),
        None => v.to_string(),
    }
}

/// 저장소에서 자리를 찾는다. 지워졌으면 None
pub fn find(now: &Snapshot, names: &Names, place: &str) -> Option<Found> {
    let mut parts = place.split(' ');
    let first = parts.next()?;
    let here = |page: &Doc, block: &str| Found {
        page: page.id.clone(),
        title: page.page().map_or(String::new(), |p| p.title.clone()),
        text: String::new(),
        block: block.to_string(),
        cell: None,
    };
    let Some((row, col)) = parts.next().zip(parts.next()) else {
        return now.docs.values().find_map(|d| {
            let b = d.page()?.blocks.iter().find(|b| id_of(b) == Some(first))?;
            let mut f = here(d, first);
            f.text = names.line(now, content::list(b, "c"));
            Some(f)
        });
    };
    let doc = now.docs.get(&paths::table(first))?;
    let cells: &Object = doc.table()?.rows.iter().find(|r| id_of(r) == Some(row))?;
    let home = now.home(doc)?;
    let block = home
        .page()?
        .blocks
        .iter()
        .find(|b| owned(b) == Some(("table", first)))?;
    let mut f = here(home, id_of(block)?);
    f.text = names.line(now, content::list(cells, col));
    f.cell = Some((row.to_string(), col.to_string()));
    Some(f)
}

/// 이 자리에 아직 이 사용자가 있는지
pub fn mentioned(now: &Snapshot, place: &str, user: i64) -> bool {
    let doc = match place.split_once(' ') {
        Some((table, _)) => now.docs.get(&paths::table(table)),
        None => now
            .docs
            .values()
            .find(|d| d.page().is_some_and(|p| p.position(place).is_some())),
    };
    doc.is_some_and(|d| {
        mentions(d)
            .iter()
            .any(|m| m.place == place && m.user == user)
    })
}
