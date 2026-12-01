//! 바꾸기 전과 후를 따로 읽어 견준다. 바꿀 때 쓴 읽기 코드를 쓰지 않는다
use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use super::Converted;
use crate::docs::check::Docs;
use crate::docs::paths;
use crate::docs::repo::Tree;

static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"!?\[([^\]]*)\]\((?:<([^>]*)>|([^)]*))\)").unwrap());
static AUTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<(https?://[^>]+)>").unwrap());
static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\d+)[.)] ").unwrap());

/// 종류와 글자. 화면에 보이는 한 덩어리
pub type Part = (String, String);

#[derive(Default)]
pub struct Report {
    /// 문서마다 (옛 경로, 옛 쪽의 종류별 개수)
    pub counts: Vec<(String, BTreeMap<String, usize>)>,
    /// 다른 곳
    pub problems: Vec<String>,
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        match chars.peek() {
            Some(n) if c == '\\' && n.is_ascii_punctuation() => {}
            _ => out.push(c),
        }
    }
    out
}

/// 링크는 글자만 남기고, 파일 링크는 파일 id 로 적는다
fn inline(s: &str) -> String {
    let shown = LINK.replace_all(s, |c: &regex::Captures| {
        let dest = c.get(2).or(c.get(3)).map_or("", |m| m.as_str());
        match dest.strip_prefix("file:") {
            Some(id) => format!("[{id}]"),
            None => c[1].to_string(),
        }
    });
    unescape(&AUTO.replace_all(&shown, "$1"))
}

/// 옛 글을 줄 단위로 읽는다
pub fn old_text(text: &str) -> (String, Vec<Part>) {
    let mut lines = text.lines();
    let title = lines.next().unwrap_or("").trim_start_matches("# ").trim();
    let mut out: Vec<Part> = vec![];
    let mut joined = false;
    // 앞줄이 줄바꿈 표시로 끝났다
    let mut broken = false;
    for raw in lines {
        let hard = raw.ends_with("  ") || raw.ends_with('\\');
        let line = raw.trim().trim_end_matches('\\');
        if line.is_empty() || line == ">" {
            joined = false;
            continue;
        }
        let mut part = None;
        for (mark, kind) in [
            ("#### ", "heading3"),
            ("### ", "heading2"),
            ("## ", "heading1"),
            ("- [ ] ", "check"),
            ("- [x] ", "checked"),
            ("- ", "bullet"),
            ("* ", "bullet"),
        ] {
            if let Some(rest) = line.strip_prefix(mark) {
                part = Some((kind.to_string(), inline(rest.trim())));
                break;
            }
        }
        if let Some(c) = NUMBER.captures(line) {
            part = Some((
                format!("number{}", &c[1]),
                inline(line[c[0].len()..].trim()),
            ));
        }
        let quote = line.strip_prefix('>').map(str::trim);
        match part {
            Some(p) => {
                joined = !p.0.starts_with("heading");
                out.push(p);
            }
            None => {
                let s = inline(quote.unwrap_or(line));
                match out.last_mut() {
                    Some(last) if joined => {
                        last.1.push(if broken { '\n' } else { ' ' });
                        last.1.push_str(&s);
                    }
                    _ => out.push(("text".into(), s)),
                }
                joined = true;
            }
        }
        broken = hard;
    }
    (title.to_string(), out)
}

fn lines(text: &str) -> Vec<Value> {
    text.lines()
        .map(|l| serde_json::from_str(l).unwrap_or(Value::Null))
        .collect()
}

fn shown(c: &Value, title: &dyn Fn(&str) -> String) -> String {
    c.as_array()
        .into_iter()
        .flatten()
        .map(|p| match p {
            Value::String(s) => s.clone(),
            p => match (p["page"].as_str(), p["file"].as_str()) {
                (Some(id), _) => title(id),
                (_, Some(id)) => format!("[{id}]"),
                _ => String::new(),
            },
        })
        .collect()
}

/// 새 페이지의 블럭. 표와 하위 페이지는 뺀다
pub fn new_text(docs: &Docs, page: &str) -> (String, Vec<Part>) {
    let all = docs
        .get(&paths::page(page))
        .map(|t| lines(t))
        .unwrap_or_default();
    let title = |id: &str| {
        let head = docs.get(&paths::page(id)).map(|t| lines(t));
        head.and_then(|l| Some(l.first()?["title"].as_str()?.to_string()))
            .unwrap_or_default()
    };
    let mut out = vec![];
    let mut number = 0;
    for b in all.iter().skip(1) {
        let t = b["t"].as_str().unwrap_or("");
        number = if t == "number" { number + 1 } else { 0 };
        let kind = match t {
            "heading" => format!("heading{}", b["level"]),
            "check" if b["on"] == true => "checked".into(),
            "number" => format!("number{number}"),
            "table" | "page" => continue,
            "file" => {
                let id = b["file"].as_str().unwrap_or("");
                out.push(("text".into(), format!("[{id}]")));
                continue;
            }
            t => t.to_string(),
        };
        out.push((kind, shown(&b["c"], &title)));
    }
    let title = all.first().and_then(|h| h["title"].as_str()).unwrap_or("");
    (title.to_string(), out)
}

/// 일정 하나, 행 하나를 같은 모양의 글자 묶음으로
fn old_events(text: &str) -> Vec<BTreeMap<String, String>> {
    let v: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    v["events"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|e| {
            let mut m = BTreeMap::new();
            for (k, v) in e.as_object().into_iter().flatten() {
                let s = match v {
                    Value::String(s) if k == "id" => s.replacen("e_", "", 1),
                    Value::String(s) => s.clone(),
                    Value::Bool(true) => "true".into(),
                    _ => continue,
                };
                if !s.trim().is_empty() {
                    m.insert(k.clone(), s);
                }
            }
            m
        })
        .collect()
}

fn new_rows(text: &str) -> Vec<BTreeMap<String, String>> {
    let all = lines(text);
    let Some((head, rows)) = all.split_first() else {
        return vec![];
    };
    let cols = head["cols"].as_array().cloned().unwrap_or_default();
    rows.iter()
        .map(|r| {
            let mut m = BTreeMap::new();
            if let Some(id) = r["id"].as_str() {
                m.insert("id".into(), id.replacen("r_", "", 1));
            }
            for c in &cols {
                let label = c["alias"].as_str().or(c["name"].as_str()).unwrap_or("");
                let key = match label {
                    "상태" => "done",
                    "일시" => "start",
                    "끝" => "end",
                    "진행" => "status",
                    "내용" => "title",
                    "장소" => "place",
                    "메모" => "memo",
                    other => other,
                };
                let v = &r[c["id"].as_str().unwrap_or("")];
                let s = match c["t"].as_str() {
                    Some("content") => shown(v, &|_| String::new()),
                    Some("kind") => c["kinds"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .find(|k| k["id"] == *v)
                        .and_then(|k| k["name"].as_str())
                        .unwrap_or("")
                        .to_string(),
                    Some("check") if *v == true => "true".into(),
                    _ => v.as_str().unwrap_or("").to_string(),
                };
                if !s.is_empty() {
                    m.insert(key.to_string(), s);
                }
            }
            m
        })
        .collect()
}

/// 옛 문서와 바꾼 문서의 다른 곳. 없으면 모두 옮겨진 것이다
pub fn compare(old: &Tree, new: &Converted) -> Report {
    let mut out = Report::default();
    for (raw, bytes) in old {
        let path = paths::nfc(raw);
        let text = String::from_utf8_lossy(bytes.as_deref().unwrap_or_default());
        let mut counts = BTreeMap::new();
        let Some(page) = new.pages.get(&path) else {
            out.problems.push(format!("{path}: 옮겨지지 않았다"));
            continue;
        };
        if path.ends_with(".md") {
            let (title, parts) = old_text(&text);
            let (new_title, new_parts) = new_text(&new.docs, page);
            if title != new_title {
                out.problems
                    .push(format!("{path}: 제목 {title:?} → {new_title:?}"));
            }
            for (i, p) in parts.iter().enumerate() {
                let kind =
                    p.0.trim_end_matches(|c: char| c.is_ascii_digit() && p.0.starts_with("number"));
                *counts.entry(kind.to_string()).or_default() += 1;
                if new_parts.get(i) != Some(p) {
                    out.problems.push(format!(
                        "{path}: {}번째 {p:?} → {:?}",
                        i + 1,
                        new_parts.get(i)
                    ));
                }
            }
            if new_parts.len() != parts.len() {
                out.problems.push(format!(
                    "{path}: 덩어리 {}개 → {}개",
                    parts.len(),
                    new_parts.len()
                ));
            }
        } else {
            let before = old_events(&text);
            let after = new
                .tables
                .get(&path)
                .and_then(|t| new.docs.get(&paths::table(t)))
                .map(|t| new_rows(t))
                .unwrap_or_default();
            for e in &before {
                *counts.entry("일정".to_string()).or_default() += 1;
                for k in e.keys() {
                    *counts.entry(k.clone()).or_default() += 1;
                }
            }
            if before != after {
                for i in 0..before.len().max(after.len()) {
                    if before.get(i) != after.get(i) {
                        out.problems.push(format!(
                            "{path}: {}번째 일정 {:?} → {:?}",
                            i + 1,
                            before.get(i),
                            after.get(i)
                        ));
                    }
                }
            }
            let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
            let title = v["title"].as_str().unwrap_or("").trim();
            let (new_title, parts) = new_text(&new.docs, page);
            if new_title != title && !parts.iter().any(|(_, t)| t.contains(title)) {
                out.problems.push(format!("{path}: 제목 {title:?} 이 없다"));
            }
        }
        out.counts.push((path, counts));
    }
    out
}
