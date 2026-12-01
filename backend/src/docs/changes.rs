//! 두 커밋 사이에 바뀐 것을 화면에 줄 모양으로 바꾼다
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use serde_json::{Value, json};

use super::content::Target;
use super::library::{Doc, Snapshot};
use super::page::owned;
use super::paths::Kind;
use super::{Body, Object, Parsed, id_of};

/// 문서 하나에서 보여 줄 항목 수
const MAX_SHOWN: usize = 300;

pub struct Changes {
    pub docs: Vec<Value>,
    /// 화면에 이름을 보여 줄 것
    pub files: BTreeSet<String>,
    pub users: BTreeSet<i64>,
    pub pages: BTreeSet<String>,
}

pub fn between(before: &Snapshot, after: &Snapshot) -> Changes {
    let mut out = Changes {
        docs: vec![],
        files: BTreeSet::new(),
        users: BTreeSet::new(),
        pages: BTreeSet::new(),
    };
    let paths: BTreeSet<&String> = before.docs.keys().chain(after.docs.keys()).collect();
    let differs = |p: &&&String| {
        before.docs.get(**p).map(|d| &d.text) != after.docs.get(**p).map(|d| &d.text)
    };
    let changed: Vec<&String> = paths.iter().filter(differs).copied().collect();

    for path in changed {
        let (old, new) = (before.docs.get(path), after.docs.get(path));
        let (old, new) = (old.map(Arc::as_ref), new.map(Arc::as_ref));
        let Some(shown) = new.or(old) else { continue };
        let title = |s: &Snapshot| s.title(path);
        let change = match (old, new) {
            (None, _) => "added",
            (_, None) => "removed",
            _ => "changed",
        };
        let mut v = json!({
            "path": path,
            "id": shown.id,
            "kind": shown.kind.as_str(),
            "page": after.home(shown).or_else(|| before.home(shown)).map(|d| d.id.clone()),
            "title": title(after).or_else(|| title(before)),
            "change": change,
        });
        for d in [old, new].into_iter().flatten() {
            for t in d.targets() {
                match t {
                    Target::File(id) => drop(out.files.insert(id.clone())),
                    Target::User(id) => drop(out.users.insert(*id)),
                    Target::Page(id) | Target::Child(id) => drop(out.pages.insert(id.clone())),
                    Target::Table { .. } => {}
                }
            }
        }
        // 형식이 깨진 문서는 항목을 견줄 수 없다
        if [old, new].into_iter().flatten().all(|d| d.parsed.is_ok()) {
            items(&mut v, old.and_then(parsed), new.and_then(parsed));
        }
        out.docs.push(v);
    }
    out
}

/// 넣거나 고친 블럭과 행. 표는 그 표가 놓인 블럭도 함께 준다
pub fn spots(before: &Snapshot, after: &Snapshot) -> Vec<Value> {
    let mut pages: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for (path, new) in &after.docs {
        let old = before.docs.get(path);
        if old.map(|d| &d.text) == Some(&new.text) {
            continue;
        }
        let Ok(now) = &new.parsed else { continue };
        let was: HashMap<&str, &Object> = old
            .and_then(|d| parsed(d))
            .map_or(&[][..], |p| p.items())
            .iter()
            .filter_map(|i| Some((id_of(i)?, i)))
            .collect();
        let changed: Vec<String> = now
            .items()
            .iter()
            .filter_map(|i| Some((id_of(i)?, i)))
            .filter(|(id, i)| was.get(id) != Some(i))
            .map(|(id, _)| id.to_string())
            .collect();
        match new.kind {
            Kind::Page => pages.entry(new.id.clone()).or_default().0.extend(changed),
            Kind::Table => {
                let Some(home) = after.home(new) else {
                    continue;
                };
                let at = pages.entry(home.id.clone()).or_default();
                // 열만 바뀌었으면 표 전체다
                if changed.is_empty() {
                    let blocks = home.page().map_or(&[][..], |p| &p.blocks);
                    let block = blocks.iter().find(|b| owned(b) == Some(("table", &new.id)));
                    at.0.extend(block.and_then(id_of).map(String::from));
                }
                at.1.extend(changed);
            }
        }
    }
    pages
        .into_iter()
        .filter(|(_, (blocks, rows))| !blocks.is_empty() || !rows.is_empty())
        .map(|(page, (blocks, rows))| json!({ "page": page, "blocks": blocks, "rows": rows }))
        .collect()
}

fn parsed(d: &Doc) -> Option<&Parsed> {
    d.parsed.as_ref().ok()
}

fn head(p: &Parsed) -> Object {
    match &p.body {
        Body::Page(p) => p.head(),
        Body::Table(t) => t.head(),
    }
}

/// 블럭이나 행 단위로 견준다
fn items(v: &mut Value, old: Option<&Parsed>, new: Option<&Parsed>) {
    let list = |p: Option<&Parsed>| p.map(|p| p.items().to_vec()).unwrap_or_default();
    let id = |i: &Object| id_of(i).unwrap_or("").to_string();
    let (a, b) = (list(old), list(new));
    let before: HashMap<String, &Object> = a.iter().map(|i| (id(i), i)).collect();
    let after: HashMap<String, &Object> = b.iter().map(|i| (id(i), i)).collect();
    let mut rows = vec![];
    for i in &b {
        match before.get(&id(i)) {
            None => rows.push(json!({ "op": "add", "after": i })),
            Some(o) if *o != i => rows.push(json!({ "op": "change", "before": o, "after": i })),
            _ => {}
        }
    }
    for i in a.iter().filter(|i| !after.contains_key(&id(i))) {
        rows.push(json!({ "op": "remove", "before": i }));
    }
    let more = rows.len().saturating_sub(MAX_SHOWN);
    rows.truncate(MAX_SHOWN);
    let order = |x: &[Object], other: &HashMap<String, &Object>| -> Vec<String> {
        x.iter().map(id).filter(|i| other.contains_key(i)).collect()
    };
    v["reordered"] =
        json!(old.is_some() && new.is_some() && order(&a, &after) != order(&b, &before));
    v["before"] = json!(old.map(head));
    v["after"] = json!(new.map(head));
    v["items"] = Value::Array(rows);
    v["more"] = json!(more);
}
