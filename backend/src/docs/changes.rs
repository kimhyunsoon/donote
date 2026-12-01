//! 두 커밋 사이에 바뀐 것을 화면에 줄 모양으로 바꾼다
use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use serde_json::{Value, json};

use super::library::{Doc, Snapshot};
use super::{Body, Object, Parsed, id_of};

/// 문서 하나에서 보여 줄 항목 수
const MAX_SHOWN: usize = 300;

pub struct Changes {
    pub docs: Vec<Value>,
    /// 화면에 이름을 보여 줄 파일
    pub files: BTreeSet<String>,
}

pub fn between(before: &Snapshot, after: &Snapshot) -> Changes {
    let mut out = Changes {
        docs: vec![],
        files: BTreeSet::new(),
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
            "title": title(after).or_else(|| title(before)),
            "change": change,
        });
        for d in [old, new].into_iter().flatten() {
            out.files.extend(d.files());
        }
        // 형식이 깨진 문서는 항목을 견줄 수 없다
        if [old, new].into_iter().flatten().all(|d| d.parsed.is_ok()) {
            items(&mut v, old.and_then(parsed), new.and_then(parsed));
        }
        out.docs.push(v);
    }
    out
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
