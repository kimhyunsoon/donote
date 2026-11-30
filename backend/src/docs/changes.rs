//! 두 커밋 사이에 바뀐 것을 화면에 줄 모양으로 바꾼다
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::{Value, json};
use similar::{ChangeTag, TextDiff};

use super::items_key;
use super::library::{Doc, Snapshot};

/// 문서 하나에서 보여 줄 줄과 항목 수
const MAX_SHOWN: usize = 300;
const CONTEXT: usize = 2;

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

    // 내용이 그대로인 채 경로만 바뀐 문서
    let mut gone: BTreeMap<&String, Vec<&String>> = BTreeMap::new();
    for p in changed.iter().filter(|p| !after.docs.contains_key(**p)) {
        gone.entry(&before.docs[*p].text).or_default().push(p);
    }
    let mut moved: HashMap<&String, &String> = HashMap::new();
    for p in changed.iter().filter(|p| !before.docs.contains_key(**p)) {
        if let Some(from) = gone.get_mut(&after.docs[*p].text).and_then(Vec::pop) {
            moved.insert(p, from);
        }
    }
    let left: BTreeSet<&String> = moved.values().copied().collect();

    for path in changed {
        if left.contains(path) {
            continue;
        }
        if let (Some(from), Some(d)) = (moved.get(path), after.docs.get(path)) {
            out.docs.push(json!({
                "path": path, "from": from, "kind": d.kind.as_str(), "title": d.title, "change": "moved",
            }));
            continue;
        }
        let (old, new) = (before.docs.get(path), after.docs.get(path));
        let Some(shown) = new.or(old) else { continue };
        for d in [old, new].into_iter().flatten() {
            out.files.extend(d.files.iter().cloned());
        }
        let change = match (old, new) {
            (None, _) => "added",
            (_, None) => "removed",
            _ => "changed",
        };
        let mut v = json!({
            "path": path, "kind": shown.kind.as_str(), "title": shown.title, "change": change,
        });
        if let Some(o) = old.filter(|o| o.title != shown.title) {
            v["titleBefore"] = json!(o.title);
        }
        detail(&mut v, old, new);
        out.docs.push(v);
    }
    out
}

fn detail(v: &mut Value, old: Option<&Doc>, new: Option<&Doc>) {
    let key = old
        .or(new)
        .and_then(|d| items_key(d.kind))
        .map(|(key, _)| key);
    let Some(key) = key else {
        let text = |d: Option<&Doc>| d.map(|d| d.text.clone()).unwrap_or_default();
        lines(v, &text(old), &text(new));
        return;
    };
    let data = |d: Option<&Doc>| d.and_then(|d| d.data.clone());
    let (a, b) = (data(old), data(new));
    // 형식이 깨진 문서는 항목을 견줄 수 없다
    if (old.is_some() && a.is_none()) || (new.is_some() && b.is_none()) {
        return;
    }
    items(v, key, a.as_ref(), b.as_ref());
}

fn lines(v: &mut Value, old: &str, new: &str) {
    let diff = TextDiff::from_lines(old, new);
    let mut groups = vec![];
    let mut shown = 0;
    let mut more = 0;
    for group in diff.grouped_ops(CONTEXT) {
        let mut list = vec![];
        for c in group.iter().flat_map(|op| diff.iter_changes(op)) {
            if shown == MAX_SHOWN {
                more += usize::from(c.tag() != ChangeTag::Equal);
                continue;
            }
            shown += 1;
            let op = match c.tag() {
                ChangeTag::Equal => "same",
                ChangeTag::Insert => "add",
                ChangeTag::Delete => "remove",
            };
            list.push(json!({ "op": op, "text": c.value().trim_end_matches(['\r', '\n']) }));
        }
        if !list.is_empty() {
            groups.push(Value::Array(list));
        }
    }
    v["lines"] = Value::Array(groups);
    v["more"] = json!(more);
}

fn items(v: &mut Value, key: &str, old: Option<&Value>, new: Option<&Value>) {
    let list = |d: Option<&Value>, k: &str| -> Vec<Value> {
        d.and_then(|d| d[k].as_array()).cloned().unwrap_or_default()
    };
    let id = |i: &Value| i["id"].as_str().unwrap_or("").to_string();
    let (a, b) = (list(old, key), list(new, key));
    let before: HashMap<String, &Value> = a.iter().map(|i| (id(i), i)).collect();
    let after: HashMap<String, &Value> = b.iter().map(|i| (id(i), i)).collect();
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

    let mut columns = list(new, "columns");
    for c in list(old, "columns") {
        if !columns.iter().any(|n| n["key"] == c["key"]) {
            columns.push(c);
        }
    }
    let both = old.is_some() && new.is_some();
    let order = |x: &[Value], other: &HashMap<String, &Value>| -> Vec<String> {
        x.iter().map(id).filter(|i| other.contains_key(i)).collect()
    };
    v["reordered"] = json!(both && order(&a, &after) != order(&b, &before));
    v["columnsChanged"] = json!(both && list(old, "columns") != list(new, "columns"));
    v["viewsChanged"] = json!(both && list(old, "views") != list(new, "views"));
    v["columns"] = Value::Array(columns);
    v["items"] = Value::Array(rows);
    v["more"] = json!(more);
}
