//! 옛 형식(글 `.md`, 일정 `.cal.json`)의 문서를 페이지와 표로 바꾼다
pub mod cal;
pub mod compare;
pub mod markdown;

use std::collections::{BTreeMap, BTreeSet, HashSet};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::docs::check::{self, Docs, Known};
use crate::docs::content::of_text;
use crate::docs::page::Page;
use crate::docs::repo::Tree;
use crate::docs::table::Table;
use crate::docs::{Object, paths};
use cal::{Cal, STATUSES};
use markdown::{Kind, Piece};

const FOLDER_ICON: &str = "notebook";
const DOC_ICON: &str = "pencil-line";
const CAL_ICON: &str = "clock";

/// 옛 문서. 경로 → 내용
pub struct Old {
    pub docs: BTreeMap<String, markdown::Doc>,
    pub cals: BTreeMap<String, Cal>,
}

pub struct Converted {
    pub docs: Docs,
    /// 옛 경로 → 그 내용이 놓인 페이지 id. 글 안에 넣은 일정은 그 글의 페이지다
    pub pages: BTreeMap<String, String>,
    /// 옛 일정 경로 → 표 id
    pub tables: BTreeMap<String, String>,
}

pub fn read(tree: &Tree) -> Result<Old, Vec<String>> {
    let mut old = Old {
        docs: BTreeMap::new(),
        cals: BTreeMap::new(),
    };
    let mut errors = vec![];
    for (path, bytes) in tree {
        let text = bytes.as_deref().and_then(|b| std::str::from_utf8(b).ok());
        let Some(text) = text else {
            errors.push(format!("{path}: 글 파일이 아니에요"));
            continue;
        };
        let wrong = |list: Vec<String>| list.into_iter().map(|e| format!("{path}: {e}"));
        if path.ends_with(".md") {
            match markdown::parse(text) {
                Ok(d) => {
                    old.docs.insert(paths::nfc(path), d);
                }
                Err(list) => errors.extend(wrong(list)),
            }
        } else if path.ends_with(".cal.json") {
            match cal::parse(text) {
                Ok(c) => {
                    old.cals.insert(paths::nfc(path), c);
                }
                Err(list) => errors.extend(wrong(list)),
            }
        } else {
            errors.push(format!("{path}: 바꿀 수 있는 문서가 아니에요"));
        }
    }
    if errors.is_empty() {
        Ok(old)
    } else {
        Err(errors)
    }
}

/// 같은 문서는 언제 바꿔도 같은 id 가 된다
struct Ids(HashSet<String>);

impl Ids {
    fn make(&mut self, prefix: char, key: &str) -> String {
        for n in 0.. {
            let sum = Sha256::digest(format!("{key}\n{n}").as_bytes());
            let tail: String = sum[..8]
                .iter()
                .map(|b| char::from(b"0123456789abcdefghijklmnopqrstuvwxyz"[usize::from(b % 36)]))
                .collect();
            let id = format!("{prefix}_{tail}");
            if self.0.insert(id.clone()) {
                return id;
            }
        }
        unreachable!()
    }
}

fn object(v: Value) -> Object {
    match v {
        Value::Object(m) => m,
        _ => Object::new(),
    }
}

/// 이 일정을 링크하는 글이 하나뿐이고 링크 글자가 일정 제목이면 그 글 (경로, 블럭 순서)
fn host(old: &Old, path: &str, title: &str) -> Option<(String, usize)> {
    let mut found = vec![];
    for (at, d) in &old.docs {
        for (i, b) in d.blocks.iter().enumerate() {
            for p in &b.pieces {
                if let Piece::Doc { path: to, label } = p
                    && to == path
                {
                    found.push((at.clone(), i, b.kind, label == title));
                }
            }
        }
    }
    match found.as_slice() {
        [(at, i, Kind::Text, true)] => Some((at.clone(), *i)),
        _ => None,
    }
}

fn table(cal: &Cal) -> Table {
    let events = &cal.events;
    let some = |f: &dyn Fn(&cal::Event) -> bool| events.iter().any(f);
    let col = |id: &str, t: &str, name: String, alias: Option<&str>| {
        let mut m = object(json!({ "id": id, "t": t, "name": name }));
        if let Some(a) = alias {
            m.insert("alias".into(), json!(a));
        }
        m
    };
    let mut cols = vec![
        col("c_done", "check", "상태".into(), None),
        col("c_start", "datetime", "일시".into(), None),
    ];
    if some(&|e| e.end.is_some()) {
        cols.push(col("c_end", "datetime", "일시2".into(), Some("끝")));
    }
    if some(&|e| e.status.is_some()) {
        let mut m = col("c_status", "kind", "구분".into(), Some("진행"));
        let kinds: Vec<Value> = STATUSES
            .iter()
            .enumerate()
            .map(|(i, s)| json!({ "id": format!("k_{}", i + 1), "name": s, "color": i + 1 }))
            .collect();
        m.insert("kinds".into(), json!(kinds));
        cols.push(m);
    }
    cols.push(col("c_title", "content", "내용".into(), None));
    let mut n = 2;
    for (id, alias, used) in [
        ("c_place", "장소", some(&|e| e.place.is_some())),
        ("c_memo", "메모", some(&|e| e.memo.is_some())),
    ] {
        if used {
            cols.push(col(id, "content", format!("내용{n}"), Some(alias)));
            n += 1;
        }
    }
    let rows = events
        .iter()
        .map(|e| {
            let mut m = Object::new();
            m.insert("id".into(), json!(e.id.replacen("e_", "r_", 1)));
            if e.done {
                m.insert("c_done".into(), json!(true));
            }
            m.insert("c_start".into(), json!(e.start));
            if let Some(v) = &e.end {
                m.insert("c_end".into(), json!(v));
            }
            if let Some(i) = STATUSES
                .iter()
                .position(|s| Some(*s) == e.status.as_deref())
            {
                m.insert("c_status".into(), json!(format!("k_{}", i + 1)));
            }
            m.insert("c_title".into(), of_text(&e.title));
            for (k, v) in [("c_place", &e.place), ("c_memo", &e.memo)] {
                if let Some(v) = v {
                    m.insert(k.into(), of_text(v));
                }
            }
            m
        })
        .collect();
    Table { cols, rows }
}

fn blocks(
    doc: &markdown::Doc,
    path: &str,
    out: &Converted,
    inside: &BTreeMap<String, (String, usize)>,
    ids: &mut Ids,
) -> Result<Vec<Object>, Vec<String>> {
    let mut list = vec![];
    let mut errors = vec![];
    for (i, b) in doc.blocks.iter().enumerate() {
        let id = ids.make('b', &format!("{path}#{i}"));
        // 파일 하나뿐인 문단은 파일 블럭이 된다
        if let (Kind::Text, [Piece::File(f)]) = (b.kind, b.pieces.as_slice()) {
            list.push(object(
                json!({ "id": id, "t": "file", "file": f, "as": "file" }),
            ));
            continue;
        }
        let mut c: Vec<Value> = vec![];
        for p in &b.pieces {
            match p {
                Piece::Text(s) => c.push(json!(s)),
                Piece::File(f) => c.push(json!({ "file": f })),
                Piece::Doc { path: to, label } => match out.pages.get(to) {
                    Some(_) if inside.contains_key(to) => c.push(json!(label)),
                    Some(page) => c.push(json!({ "page": page })),
                    None => errors.push(format!("{path}: 없는 문서를 가리켜요: {to}")),
                },
            }
        }
        let mut m = object(json!({ "id": id }));
        match b.kind {
            Kind::Text => m.insert("t".into(), json!("text")),
            Kind::Heading(n) => {
                m.insert("t".into(), json!("heading"));
                m.insert("level".into(), json!(n))
            }
            Kind::Bullet => m.insert("t".into(), json!("bullet")),
            Kind::Number => m.insert("t".into(), json!("number")),
            Kind::Check(on) => {
                m.insert("t".into(), json!("check"));
                m.insert("on".into(), json!(on))
            }
        };
        m.insert("c".into(), Value::Array(c));
        list.push(m);
        for (cal, (at, n)) in inside {
            if at == path && *n == i {
                let id = ids.make('b', &format!("{cal}#table"));
                let table = &out.tables[cal];
                list.push(object(
                    json!({ "id": id, "t": "table", "view": "table", "table": table }),
                ));
            }
        }
    }
    if errors.is_empty() {
        Ok(list)
    } else {
        Err(errors)
    }
}

pub fn convert(old: &Old, known: &Known) -> Result<Converted, Vec<String>> {
    let mut ids = Ids(HashSet::new());
    let mut out = Converted {
        docs: Docs::new(),
        pages: BTreeMap::new(),
        tables: BTreeMap::new(),
    };
    // 글 안에 넣을 일정 → 그 글과 자리
    let mut inside = BTreeMap::new();
    for (path, c) in &old.cals {
        out.tables.insert(path.clone(), ids.make('t', path));
        if let Some(at) = host(old, path, &c.title) {
            inside.insert(path.clone(), at);
        }
    }
    for path in old.docs.keys().chain(old.cals.keys()) {
        if !inside.contains_key(path) {
            out.pages.insert(path.clone(), ids.make('p', path));
        }
    }
    for (path, (at, _)) in &inside {
        let page = out.pages[at].clone();
        out.pages.insert(path.clone(), page);
    }

    // 폴더마다 페이지 하나
    let mut folders: BTreeSet<String> = BTreeSet::new();
    for path in old.docs.keys().chain(old.cals.keys()) {
        folders.extend(
            path.match_indices('/')
                .skip(1)
                .map(|(i, _)| path[..i].to_string()),
        );
    }
    let folder_ids: BTreeMap<String, String> = folders
        .iter()
        .map(|f| (f.clone(), ids.make('p', &format!("{f}/"))))
        .collect();
    let parent = |path: &str| -> Option<String> {
        let (up, _) = path.rsplit_once('/')?;
        folder_ids.get(up).cloned()
    };

    // 부모 → (폴더가 먼저, 이름, 페이지)
    let mut children: BTreeMap<String, Vec<(bool, String, String)>> = BTreeMap::new();
    let mut pages: BTreeMap<String, Page> = BTreeMap::new();
    let mut errors = vec![];
    let mut add = |path: &str, id: &str, folder: bool, title: &str, icon: &str, blocks| {
        let up = parent(path);
        if let Some(up) = &up {
            let item = (!folder, title.to_lowercase(), id.to_string());
            children.entry(up.clone()).or_default().push(item);
        }
        let page = Page {
            title: title.to_string(),
            icon: Some(icon.to_string()),
            parent: up,
            blocks,
        };
        pages.insert(id.to_string(), page);
    };
    for f in &folders {
        let name = f.rsplit('/').next().unwrap_or(f);
        add(f, &folder_ids[f], true, name, FOLDER_ICON, vec![]);
    }
    for (path, d) in &old.docs {
        match blocks(d, path, &out, &inside, &mut ids) {
            Ok(list) => add(path, &out.pages[path], false, &d.title, DOC_ICON, list),
            Err(list) => errors.extend(list),
        }
    }
    for (path, c) in &old.cals {
        if inside.contains_key(path) {
            continue;
        }
        let id = ids.make('b', &format!("{path}#table"));
        let table = &out.tables[path];
        let block = object(json!({ "id": id, "t": "table", "view": "table", "table": table }));
        add(
            path,
            &out.pages[path],
            false,
            &c.title,
            CAL_ICON,
            vec![block],
        );
    }
    if !errors.is_empty() {
        return Err(errors);
    }
    for (up, mut list) in children {
        list.sort();
        for (_, _, id) in list {
            let block = ids.make('b', &format!("{id}#page"));
            let block = object(json!({ "id": block, "t": "page", "page": id }));
            if let Some(p) = pages.get_mut(&up) {
                p.blocks.push(block);
            }
        }
    }
    let mut files = check::Files::new();
    for (id, p) in &pages {
        files.insert(paths::page(id), p.to_text().into_bytes());
    }
    for (path, c) in &old.cals {
        let id = &out.tables[path];
        files.insert(paths::table(id), table(c).to_text().into_bytes());
    }
    out.docs = check::check(&files, None, known)?;
    Ok(out)
}
