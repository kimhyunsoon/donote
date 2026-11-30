//! 한 커밋의 문서를 화면에 줄 모양으로 바꾼다
use std::collections::BTreeMap;

use serde_json::{Map, Value, json};

use super::check::Docs;
use super::markdown;
use super::paths::{Kind, normalize, stem};
use super::target::Target;
use super::{Body, items_key, parse};

const SEARCH_LIMIT: usize = 50;
const NO_NAME: &str = "이름 없음";

pub struct Doc {
    pub kind: Kind,
    pub title: String,
    /// 내용 해시
    pub rev: String,
    pub text: String,
    /// 표와 일정의 내용. 형식이 어긋난 문서는 None 이고 화면은 열 수 없다고 알린다
    pub data: Option<Value>,
    pub files: Vec<String>,
}

pub struct Snapshot {
    pub commit: Option<String>,
    pub docs: BTreeMap<String, Doc>,
}

impl Doc {
    fn new(path: &str, kind: Kind, rev: String, text: String) -> Doc {
        let parsed = parse(kind, &text).ok();
        let title = parsed
            .as_ref()
            .map_or_else(|| stem(path).to_string(), |p| p.title.clone());
        let files = parsed
            .as_ref()
            .map(|p| {
                p.links
                    .iter()
                    .filter_map(|l| match &l.target {
                        Target::File(id) => Some(id.clone()),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        let data = parsed.and_then(|p| match p.body {
            Body::Data(v) if has_ids(kind, &v) => Some(v),
            _ => None,
        });
        Doc {
            kind,
            title,
            rev,
            text,
            data,
            files,
        }
    }

    /// 검색에 쓰는 글자만. 항목 하나가 한 줄이다
    fn plain(&self) -> String {
        let Some(data) = &self.data else {
            return markdown::plain(&self.text);
        };
        let Some((key, _)) = items_key(self.kind) else {
            return String::new();
        };
        // 날짜, 파일, 문서 칸의 값은 화면에 다른 글자로 보인다
        let mut skip = vec!["id", "start", "end"];
        for c in data["columns"].as_array().into_iter().flatten() {
            if let (Some("date" | "file" | "doc"), Some(k)) =
                (c["type"].as_str(), c["key"].as_str())
            {
                skip.push(k);
            }
        }
        let mut lines = vec![];
        for item in data[key].as_array().into_iter().flatten() {
            let mut words: Vec<String> = vec![];
            for (k, v) in item.as_object().into_iter().flatten() {
                match v {
                    _ if skip.contains(&k.as_str()) => {}
                    Value::String(s) => words.push(s.replace('\n', " ")),
                    Value::Number(n) => words.push(n.to_string()),
                    Value::Array(a) => {
                        words.extend(a.iter().filter_map(Value::as_str).map(String::from))
                    }
                    _ => {}
                }
            }
            lines.push(words.join(", "));
        }
        lines.join("\n")
    }
}

/// 화면은 id 로 행을 가린다. 손으로 넣은 문서에는 없을 수 있다
fn has_ids(kind: Kind, v: &Value) -> bool {
    items_key(kind).is_some_and(|(key, _)| {
        v[key]
            .as_array()
            .is_some_and(|a| a.iter().all(|i| i.get("id").is_some()))
    })
}

impl Snapshot {
    pub fn new(commit: Option<String>, files: BTreeMap<String, (String, Vec<u8>)>) -> Snapshot {
        let mut docs = BTreeMap::new();
        for (path, (rev, bytes)) in files {
            let (Ok(path), Ok(text)) = (normalize(&path), String::from_utf8(bytes)) else {
                tracing::warn!("skip {path}");
                continue;
            };
            let Some(kind) = Kind::of(&path) else {
                continue;
            };
            let doc = Doc::new(&path, kind, rev, text);
            docs.insert(path, doc);
        }
        Snapshot { commit, docs }
    }

    /// 검사기의 base 로 쓰는 모양
    pub fn to_docs(&self) -> Docs {
        self.docs
            .iter()
            .map(|(p, d)| (p.clone(), d.text.clone()))
            .collect()
    }

    pub fn same_as(&self, docs: &Docs) -> bool {
        self.docs.len() == docs.len() && self.docs.iter().all(|(p, d)| docs.get(p) == Some(&d.text))
    }

    pub fn tree(&self) -> Value {
        let mut root = Folder::default();
        for (path, doc) in &self.docs {
            let mut names: Vec<&str> = path[1..].split('/').collect();
            names.pop();
            let mut at = &mut root;
            for n in names {
                at = at.folders.entry(n.to_string()).or_default();
            }
            at.docs.push((path, doc));
        }
        json!({ "commit": self.commit, "nodes": root.nodes("") })
    }

    pub fn doc(&self, path: &str, file: &dyn Fn(&str) -> Option<Value>) -> Option<Value> {
        let d = self.docs.get(path)?;
        let mut files = Map::new();
        for id in &d.files {
            if let Some(f) = file(id) {
                files.insert(id.clone(), f);
            }
        }
        let mut out = json!({
            "path": path,
            "kind": d.kind.as_str(),
            "title": d.title,
            "rev": d.rev,
            "files": files,
        });
        if d.kind == Kind::Markdown {
            out["text"] = json!(d.text);
        } else {
            out["data"] = json!(d.data);
        }
        Some(out)
    }

    /// 띄어 쓴 낱말이 모두 들어 있는 문서. 제목에서 찾은 것이 먼저다
    pub fn search(&self, query: &str) -> Vec<Value> {
        let words: Vec<Vec<char>> = super::paths::nfc(query)
            .split_whitespace()
            .map(fold)
            .collect();
        if words.is_empty() {
            return vec![];
        }
        let mut hits: Vec<(bool, &String, Value)> = vec![];
        for (path, d) in &self.docs {
            let title = fold(&d.title);
            let in_title = words.iter().all(|w| find(&title, w).is_some());
            let plain: Vec<char> = d.plain().chars().collect();
            let body = fold(&plain.iter().collect::<String>());
            let found = words
                .iter()
                .all(|w| find(&title, w).is_some() || find(&body, w).is_some());
            if !found {
                continue;
            }
            let at = words.iter().find_map(|w| find(&body, w));
            hits.push((
                in_title,
                path,
                json!({
                    "path": path,
                    "kind": d.kind.as_str(),
                    "title": d.title,
                    "snippet": at.map(|i| snippet(&plain, i)),
                }),
            ));
        }
        hits.sort_by_key(|(in_title, path, _)| (!*in_title, path.to_string()));
        hits.into_iter().take(SEARCH_LIMIT).map(|h| h.2).collect()
    }

    /// 기간에 걸친 일정과, 날짜 열에 값이 있는 표의 행. 두 날짜는 `YYYY-MM-DD` 이고 양 끝을 포함한다
    pub fn events(&self, from: &str, to: &str) -> Vec<Value> {
        let mut out = vec![];
        for (path, d) in &self.docs {
            let Some(data) = &d.data else { continue };
            match d.kind {
                Kind::Cal => {
                    for e in data["events"].as_array().into_iter().flatten() {
                        let Some(m) = e.as_object() else { continue };
                        let mut m = m.clone();
                        m.insert("path".into(), json!(path));
                        m.insert("doc".into(), json!(d.title));
                        m.insert("rev".into(), json!(d.rev));
                        out.push(m);
                    }
                }
                Kind::Table => table_events(path, d, data, &mut out),
                Kind::Markdown => {}
            }
        }
        let day = |m: &Map<String, Value>, k: &str| {
            m.get(k)
                .and_then(Value::as_str)
                .and_then(|s| s.get(..10))
                .map(String::from)
        };
        out.retain(|m| {
            let Some(start) = day(m, "start") else {
                return false;
            };
            let end = day(m, "end").unwrap_or_else(|| start.clone());
            start.as_str() <= to && end.as_str() >= from
        });
        out.sort_by_key(|m| {
            (
                m["start"].as_str().unwrap_or("").to_string(),
                m["title"].as_str().unwrap_or("").to_string(),
            )
        });
        out.into_iter().map(Value::Object).collect()
    }
}

fn table_events(path: &str, d: &Doc, data: &Value, out: &mut Vec<Map<String, Value>>) {
    let columns: Vec<&Value> = data["columns"].as_array().into_iter().flatten().collect();
    let Some(first) = columns.first().and_then(|c| c["key"].as_str()) else {
        return;
    };
    for row in data["rows"].as_array().into_iter().flatten() {
        for c in columns.iter().filter(|c| c["type"] == "date") {
            let key = c["key"].as_str().unwrap_or("");
            let Some(start) = row.get(key) else { continue };
            let title = match row.get(first) {
                Some(Value::String(s)) => s.clone(),
                Some(Value::Number(n)) => n.to_string(),
                _ => NO_NAME.to_string(),
            };
            let mut m = Map::new();
            m.insert("id".into(), row["id"].clone());
            m.insert("title".into(), json!(title));
            m.insert("start".into(), start.clone());
            m.insert("column".into(), c["label"].clone());
            m.insert("path".into(), json!(path));
            m.insert("doc".into(), json!(d.title));
            m.insert("rev".into(), json!(d.rev));
            out.push(m);
        }
    }
}

/// 글자 수가 바뀌지 않게 한 글자씩 소문자로
fn fold(s: &str) -> Vec<char> {
    s.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

fn find(hay: &[char], needle: &[char]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// 찾은 자리가 든 줄에서 앞뒤를 자른 것
fn snippet(text: &[char], at: usize) -> String {
    let line = text[..at]
        .iter()
        .rposition(|c| *c == '\n')
        .map_or(0, |i| i + 1);
    let start = line.max(at.saturating_sub(20));
    let end = (at + 60).min(text.len());
    let body: String = text[start..end].iter().collect();
    let body = body.split_whitespace().collect::<Vec<_>>().join(" ");
    let head = if start > line { "..." } else { "" };
    let tail = if end < text.len() { "..." } else { "" };
    format!("{head}{body}{tail}")
}

#[derive(Default)]
struct Folder<'a> {
    folders: BTreeMap<String, Folder<'a>>,
    docs: Vec<(&'a String, &'a Doc)>,
}

impl Folder<'_> {
    /// 폴더 먼저, 화면에 보이는 이름순
    fn nodes(&self, prefix: &str) -> Vec<Value> {
        let mut out = vec![];
        for (name, f) in &self.folders {
            let path = format!("{prefix}/{name}");
            let children = f.nodes(&path);
            out.push(json!({ "type": "folder", "name": name, "path": path, "children": children }));
        }
        let mut docs = self.docs.clone();
        docs.sort_by_key(|(path, d)| (d.title.to_lowercase(), path.to_string()));
        for (path, d) in docs {
            out.push(
                json!({ "type": "doc", "kind": d.kind.as_str(), "title": d.title, "path": path }),
            );
        }
        out
    }
}
