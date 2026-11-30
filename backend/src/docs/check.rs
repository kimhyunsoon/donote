//! 저장소 전체 검사. 수동 수정과 작업 결과가 모두 여기를 지나야 저장된다.
//! 오류는 고칠 수 있게 항목별 문장으로 모은다
use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{Value, json};

use super::paths::{self, Kind, MAX_BYTES};
use super::target::{Target, Use};
use super::{Body, Parsed, items_key, parse};

/// `/` 로 시작하는 경로 → 내용
pub type Files = BTreeMap<String, Vec<u8>>;
/// 검사를 통과해 저장할 모양으로 다시 쓴 문서
pub type Docs = BTreeMap<String, String>;

const MAX_ERRORS: usize = 100;
/// 작업 한 번에 지울 수 있는 문서 수
pub const MAX_DELETIONS: usize = 10;

pub fn check(
    files: &Files,
    base: Option<&Docs>,
    has_file: &dyn Fn(&str) -> bool,
) -> Result<Docs, Vec<String>> {
    let mut errors = vec![];
    let texts = accept(files, &mut errors);
    let mut parsed: BTreeMap<String, Parsed> = BTreeMap::new();
    for (path, text) in &texts {
        // 확장자는 경로 검사에서 확인했다
        let Some(kind) = Kind::of(path) else { continue };
        match parse(kind, text) {
            Ok(p) => {
                parsed.insert(path.clone(), p);
            }
            Err(list) => errors.extend(list.into_iter().map(|e| format!("{path}: {e}"))),
        }
    }
    check_links(&texts, &parsed, has_file, &mut errors);
    if let Some(base) = base {
        check_ids(base, &parsed, &mut errors);
    }
    if !errors.is_empty() {
        return Err(cap(errors));
    }

    fill_ids(base, &mut parsed);
    let mut out = Docs::new();
    for (path, p) in parsed {
        let Some(kind) = Kind::of(&path) else {
            continue;
        };
        let text = p.to_text(kind);
        if text.len() > MAX_BYTES {
            errors.push(format!("{path}: 파일이 1MB 를 넘어요"));
        }
        out.insert(path, text);
    }
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(cap(errors))
    }
}

fn cap(mut errors: Vec<String>) -> Vec<String> {
    if errors.len() > MAX_ERRORS {
        let rest = errors.len() - MAX_ERRORS;
        errors.truncate(MAX_ERRORS);
        errors.push(format!("그 밖에 {rest}개가 더 있어요"));
    }
    errors
}

/// 경로와 크기, 글자 인코딩
fn accept(files: &Files, errors: &mut Vec<String>) -> BTreeMap<String, String> {
    let mut out: BTreeMap<String, String> = BTreeMap::new();
    for (raw, bytes) in files {
        let path = match paths::normalize(raw) {
            Ok(p) => p,
            Err(e) => {
                errors.push(format!("{raw}: {e}"));
                continue;
            }
        };
        if bytes.len() > MAX_BYTES {
            errors.push(format!("{path}: 파일이 1MB 를 넘어요"));
            continue;
        }
        let Ok(text) = std::str::from_utf8(bytes) else {
            errors.push(format!("{path}: UTF-8 글자가 아니에요"));
            continue;
        };
        if out.insert(path.clone(), text.to_string()).is_some() {
            errors.push(format!("{path}: NFC 로 맞추면 이름이 같은 파일이 있어요"));
        }
    }
    let folders: HashSet<&str> = out
        .keys()
        .flat_map(|p| p.match_indices('/').skip(1).map(|(i, _)| &p[..i]))
        .collect();
    for p in out.keys().filter(|p| folders.contains(p.as_str())) {
        errors.push(format!("{p}: 같은 이름의 폴더가 있어요"));
    }
    out
}

fn check_links(
    texts: &BTreeMap<String, String>,
    parsed: &BTreeMap<String, Parsed>,
    has_file: &dyn Fn(&str) -> bool,
    errors: &mut Vec<String>,
) {
    for (path, p) in parsed {
        for l in &p.links {
            let problem = match (&l.target, l.used) {
                (Target::Bad, _) => Some(
                    "쓸 수 없는 링크예요 (문서는 / 로 시작하는 저장소 기준 경로, 파일은 file:<id>, 바깥 주소는 http 나 https)",
                ),
                (Target::Doc(_), Use::Image) => Some("이미지 자리에 문서를 넣을 수 없어요"),
                (Target::Doc(to), _) if !texts.contains_key(to) => Some("없는 문서를 가리켜요"),
                (Target::Doc(to), Use::DocCell) if Kind::of(to) != Some(Kind::Markdown) => {
                    Some("doc 열은 마크다운 문서만 가리킬 수 있어요")
                }
                (Target::File(id), _) if !has_file(id) => Some("없는 파일을 가리켜요"),
                _ => None,
            };
            if let Some(why) = problem {
                errors.push(format!("{path}: {} {why}: {}", l.at, l.raw));
            }
        }
    }
}

fn items(body: &Value, key: &str) -> Vec<Value> {
    body.get(key)
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn id_of(v: &Value) -> Option<&str> {
    v.get("id").and_then(Value::as_str)
}

fn base_items(base: &Docs) -> HashMap<&str, Vec<Value>> {
    base.iter()
        .filter_map(|(path, text)| {
            let (key, _) = items_key(Kind::of(path)?)?;
            let body: Value = serde_json::from_str(text).ok()?;
            Some((path.as_str(), items(&body, key)))
        })
        .collect()
}

/// 사람이 같은 항목으로 알아보는 값: 표는 첫 열, 일정은 제목과 시작
fn name_of(body: &Value, item: &Value) -> Option<String> {
    let show = |k: &str| item.get(k).map(|v| v.to_string());
    match body
        .get("columns")
        .and_then(|c| c.get(0)?.get("key")?.as_str())
    {
        Some(first) => show(first),
        None => Some(format!("{} {}", show("title")?, show("start")?)),
    }
}

/// 저장소에 없던 id 를 적거나(바꾼 id, 지어낸 id), 있던 항목의 id 를 지우면 거부한다
fn check_ids(base: &Docs, parsed: &BTreeMap<String, Parsed>, errors: &mut Vec<String>) {
    let before = base_items(base);
    let known: HashSet<&str> = before.values().flatten().filter_map(id_of).collect();
    for (path, p) in parsed {
        let Some((key, _)) = Kind::of(path).and_then(items_key) else {
            continue;
        };
        let Body::Data(body) = &p.body else { continue };
        let now = items(body, key);
        for (i, item) in now.iter().enumerate() {
            if let Some(id) = id_of(item).filter(|id| !known.contains(id)) {
                errors.push(format!(
                    "{path}: {}번째 항목의 id {id} 는 원래 없던 id 예요. 기존 항목의 id 는 바꾸지 말고, 새 항목은 id 를 적지 마세요",
                    i + 1
                ));
            }
        }
        let Some(old) = before.get(path.as_str()) else {
            continue;
        };
        let kept: HashSet<&str> = now.iter().filter_map(id_of).collect();
        let only = |list: &[Value], name: &str| {
            list.iter()
                .filter(|i| name_of(body, i).as_deref() == Some(name))
                .count()
                == 1
        };
        for (i, item) in now.iter().enumerate().filter(|(_, v)| id_of(v).is_none()) {
            let Some(name) = name_of(body, item) else {
                continue;
            };
            let lost = old.iter().find(|o| {
                name_of(body, o).as_ref() == Some(&name)
                    && id_of(o).is_some_and(|id| !kept.contains(id))
            });
            if let Some(id) = lost.and_then(id_of)
                && only(old, &name)
                && only(&now, &name)
            {
                errors.push(format!(
                    "{path}: {}번째 항목에서 id {id} 가 빠졌어요. 기존 항목의 id 를 그대로 적어 주세요",
                    i + 1
                ));
            }
        }
    }
}

fn fill_ids(base: Option<&Docs>, parsed: &mut BTreeMap<String, Parsed>) {
    let mut taken: HashSet<String> = base
        .map(base_items)
        .unwrap_or_default()
        .values()
        .flatten()
        .filter_map(id_of)
        .map(String::from)
        .collect();
    let lists = |p: &Parsed, key: &str| match &p.body {
        Body::Data(v) => items(v, key),
        Body::Markdown(_) => vec![],
    };
    for (path, p) in parsed.iter() {
        if let Some((key, _)) = Kind::of(path).and_then(items_key) {
            taken.extend(lists(p, key).iter().filter_map(id_of).map(String::from));
        }
    }
    for (path, p) in parsed.iter_mut() {
        let Some((key, prefix)) = Kind::of(path).and_then(items_key) else {
            continue;
        };
        let Body::Data(body) = &mut p.body else {
            continue;
        };
        let Some(list) = body.get_mut(key).and_then(Value::as_array_mut) else {
            continue;
        };
        for item in list.iter_mut().filter(|i| id_of(i).is_none()) {
            if let Value::Object(m) = item {
                let id = new_id(prefix, &mut taken);
                m.shift_insert(0, "id".into(), json!(id));
            }
        }
    }
}

fn new_id(prefix: char, taken: &mut HashSet<String>) -> String {
    const CHARS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    loop {
        let mut b = [0u8; 5];
        rand::fill(&mut b[..]);
        let tail: String = b
            .iter()
            .map(|b| CHARS[(*b % 36) as usize] as char)
            .collect();
        let id = format!("{prefix}_{tail}");
        if taken.insert(id.clone()) {
            return id;
        }
    }
}

/// 작업 결과에서만 본다. 내용이 그대로 다른 경로로 옮겨진 문서는 지운 것으로 세지 않는다
pub fn too_many_deletions(base: &Docs, now: &Docs) -> Option<String> {
    let kept: HashSet<&String> = now
        .iter()
        .filter(|(p, _)| !base.contains_key(*p))
        .map(|(_, t)| t)
        .collect();
    let gone = base
        .iter()
        .filter(|(p, t)| !now.contains_key(*p) && !kept.contains(t))
        .count();
    (gone > MAX_DELETIONS)
        .then(|| format!("한 번에 문서 {gone}개를 지우려고 했어요. 나눠서 요청해 주세요"))
}
