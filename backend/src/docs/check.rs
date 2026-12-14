//! 저장소 전체 검사. 수동 수정과 작업 결과가 모두 여기를 지나야 저장된다.
//! 오류는 고칠 수 있게 항목별 문장으로 모은다
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde_json::json;

use super::content::{self, Target};
use super::library::Snapshot;
use super::paths::{self, Kind, MAX_BYTES};
use super::{Body, Object, Parsed, id_of, item_prefix, parse, table};

/// `/` 로 시작하는 경로 → 내용
pub type Files = BTreeMap<String, Vec<u8>>;
/// 검사를 통과해 저장할 모양으로 다시 쓴 문서
pub type Docs = BTreeMap<String, String>;
/// 바뀐 문서만. None 은 지운 것이다
pub type Changes = BTreeMap<String, Option<String>>;

const MAX_ERRORS: usize = 100;
/// 작업 한 번에 지울 수 있는 문서 수
pub const MAX_DELETIONS: usize = 10;
/// 저장소 하나의 파일과 폴더 수
pub const MAX_ENTRIES: usize = 5000;
/// 저장소 하나의 전체 크기
pub const MAX_TOTAL: usize = 50 * 1024 * 1024;

/// 문서가 가리킬 수 있는 저장소 밖의 것
#[derive(Default)]
pub struct Known {
    pub files: HashSet<String>,
    pub users: HashSet<i64>,
}

pub fn check(files: &Files, base: Option<&Docs>, known: &Known) -> Result<Docs, Vec<String>> {
    let mut errors = vec![];
    let texts = accept(files, &mut errors);
    let mut parsed: BTreeMap<String, Parsed> = BTreeMap::new();
    for (path, text) in &texts {
        // 모양은 경로 검사에서 확인했다
        let Some(kind) = Kind::of(path) else { continue };
        match parse(kind, text) {
            Ok(p) => {
                parsed.insert(path.clone(), p);
            }
            Err(list) => errors.extend(list.into_iter().map(|e| format!("{path}: {e}"))),
        }
    }
    let all: BTreeMap<&str, &Parsed> = parsed.iter().map(|(p, d)| (p.as_str(), d)).collect();
    let complete = all.len() == files.len();
    errors.extend(whole(&all, complete, &|p| texts.contains_key(p), known));
    let before = base.map(self::parsed).unwrap_or_default();
    let ids = ids_in(before.values());
    if base.is_some() {
        check_ids(&ids, &|p| before.get(p), &parsed, &mut errors);
    }
    if !errors.is_empty() {
        return Err(cap(errors));
    }

    let mut taken: HashSet<String> = ids.into_iter().map(String::from).collect();
    taken.extend(ids_in(parsed.values()).into_iter().map(String::from));
    fill_ids(&mut taken, &mut parsed);
    let out: Docs = parsed
        .into_iter()
        .map(|(path, p)| (path, p.to_text()))
        .collect();
    let errors = sizes(out.iter().map(|(p, t)| (p.as_str(), t.len())));
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(cap(errors))
    }
}

/// 작업 사본을 검사한다. 규칙은 `check(found, Some(base))` 와 같지만
/// `base` 와 글이 다른 문서만 읽고 다시 쓰며, 바뀐 것만 돌려준다
pub fn check_changed(found: Files, base: &Snapshot, known: &Known) -> Result<Changes, Vec<String>> {
    let mut errors = vec![];
    let count = found.len();
    let mut texts: BTreeMap<String, String> = BTreeMap::new();
    for (raw, bytes) in found {
        match accept_one(&raw, bytes) {
            Ok((path, text)) => {
                texts.insert(path, text);
            }
            Err(e) => errors.push(e),
        }
    }
    let gone: BTreeSet<&str> = base
        .docs
        .keys()
        .filter(|p| !texts.contains_key(*p))
        .map(String::as_str)
        .collect();
    let changed: Docs = texts
        .into_iter()
        .filter(|(p, t)| base.docs.get(p).is_none_or(|d| d.text != *t))
        .collect();
    let mut parsed: BTreeMap<String, Parsed> = BTreeMap::new();
    let mut broken: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (path, text) in &changed {
        let Some(kind) = Kind::of(path) else { continue };
        match parse(kind, text) {
            Ok(p) => {
                parsed.insert(path.clone(), p);
            }
            Err(list) => {
                broken.insert(path, list);
            }
        }
    }
    let exists =
        |p: &str| changed.contains_key(p) || (base.docs.contains_key(p) && !gone.contains(p));
    let paths: BTreeSet<&str> = base
        .docs
        .keys()
        .map(String::as_str)
        .filter(|p| !gone.contains(p))
        .chain(changed.keys().map(String::as_str))
        .collect();
    let mut all: BTreeMap<&str, &Parsed> = BTreeMap::new();
    for path in paths {
        if let Some(p) = parsed.get(path) {
            all.insert(path, p);
        } else if let Some(list) = broken.get(path) {
            errors.extend(list.iter().map(|e| format!("{path}: {e}")));
        } else if !changed.contains_key(path)
            && let Some(d) = base.docs.get(path)
        {
            match &d.parsed {
                Ok(p) => {
                    all.insert(path, p);
                }
                Err(list) => errors.extend(list.iter().map(|e| format!("{path}: {e}"))),
            }
        }
    }
    let complete = all.len() == count;
    errors.extend(whole(&all, complete, &exists, known));
    drop(all);
    let before = |p: &str| base.docs.get(p)?.parsed.as_ref().ok();
    let ids = ids_in(base.docs.values().filter_map(|d| d.parsed.as_ref().ok()));
    check_ids(&ids, &before, &parsed, &mut errors);
    if !errors.is_empty() {
        return Err(cap(errors));
    }

    if parsed
        .values()
        .any(|p| p.items().iter().any(|i| id_of(i).is_none()))
    {
        let mut taken: HashSet<String> = ids.into_iter().map(String::from).collect();
        taken.extend(ids_in(parsed.values()).into_iter().map(String::from));
        fill_ids(&mut taken, &mut parsed);
    }
    let mut out: Changes = parsed
        .into_iter()
        .map(|(path, p)| (path, p.to_text()))
        .filter(|(path, text)| base.docs.get(path).is_none_or(|d| d.text != *text))
        .map(|(path, text)| (path, Some(text)))
        .collect();
    out.extend(gone.into_iter().map(|p| (p.to_string(), None)));
    let lens = base
        .docs
        .iter()
        .filter(|(p, _)| !out.contains_key(*p))
        .map(|(p, d)| (p.as_str(), d.text.len()))
        .chain(
            out.iter()
                .filter_map(|(p, t)| Some((p.as_str(), t.as_ref()?.len()))),
        );
    let errors = sizes(lens);
    if errors.is_empty() {
        Ok(out)
    } else {
        Err(cap(errors))
    }
}

/// 저장할 모양의 크기
pub fn sizes<'a>(docs: impl Iterator<Item = (&'a str, usize)>) -> Vec<String> {
    let mut errors = vec![];
    let (mut count, mut total) = (0, 0);
    for (path, len) in docs {
        count += 1;
        total += len;
        if len > MAX_BYTES {
            errors.push(format!("{path}: 파일이 1MB 를 넘어요"));
        }
    }
    // 폴더 두 개를 더해도 다시 읽을 때의 한도를 넘지 않아야 한다
    if count + 2 > MAX_ENTRIES || total > MAX_TOTAL {
        errors.push(too_big());
    }
    errors
}

pub fn too_big() -> String {
    format!(
        "문서가 너무 많거나 커요 (파일과 폴더 {MAX_ENTRIES}개, 모두 {}MB 까지)",
        MAX_TOTAL / 1024 / 1024
    )
}

/// 파일 사이의 규칙: 겹친 블럭 id, 끊어진 참조, 하위 페이지와 표의 자리.
/// 읽지 못한 페이지가 있으면(`complete` 가 거짓) 그 페이지의 블럭이 없어서 나는 오류는 세지 않는다
pub fn whole(
    all: &BTreeMap<&str, &Parsed>,
    complete: bool,
    exists: &dyn Fn(&str) -> bool,
    known: &Known,
) -> Vec<String> {
    let mut errors = vec![];
    let mut blocks: HashMap<&str, &str> = HashMap::new();
    // 하위 페이지와 표가 놓인 페이지
    let mut places: HashMap<String, Vec<&str>> = HashMap::new();
    for (path, p) in all {
        if p.page().is_some() {
            for id in p.items().iter().filter_map(id_of) {
                match blocks.insert(id, path) {
                    Some(other) if other != *path => {
                        errors.push(format!("{path}: 블럭 id {id} 가 {other} 에도 있어요"))
                    }
                    _ => {}
                }
            }
        }
        for r in &p.refs {
            let why = match &r.target {
                Target::Page(id) if !exists(&paths::page(id)) => Some("없는 페이지를 가리켜요"),
                Target::Child(id) => {
                    let to = paths::page(id);
                    places.entry(to.clone()).or_default().push(path);
                    // 표 칸의 페이지는 표가 놓인 페이지를 parent 로 적는다. 아래에서 본다
                    let in_table = p.table().is_some();
                    match all.get(to.as_str()).and_then(|c| c.page()) {
                        Some(c)
                            if !in_table
                                && c.parent.as_deref() != paths::split(path).map(|s| s.1) =>
                        {
                            Some("하위 페이지의 parent 가 이 페이지가 아니에요")
                        }
                        None if !exists(&to) => Some("없는 페이지를 가리켜요"),
                        _ => None,
                    }
                }
                Target::Table { id, calendar } => {
                    let to = paths::table(id);
                    places.entry(to.clone()).or_default().push(path);
                    match all.get(to.as_str()).and_then(|t| t.table()) {
                        Some(t) if *calendar && !t.has_datetime() => {
                            Some("일시 열이 없는 표는 calendar 로 볼 수 없어요")
                        }
                        None if !exists(&to) => Some("없는 표를 가리켜요"),
                        _ => None,
                    }
                }
                Target::File(id) if !known.files.contains(id) => Some("없는 파일을 가리켜요"),
                Target::User(id) if !known.users.contains(id) => Some("없는 사용자를 가리켜요"),
                Target::Memory(_) => Some("memory 조각은 Pensieve 에만 쓸 수 있어요"),
                _ => None,
            };
            if let Some(why) = why {
                errors.push(format!("{path}: {} {why}", r.at));
            }
        }
    }
    for (path, p) in all {
        let here = places.get(*path).map_or(&[][..], |v| v);
        match &p.body {
            Body::Page(page) => {
                if here.len() > 1 {
                    errors.push(format!(
                        "{path}: page 블럭이나 표 칸의 child 가 둘 이상이에요 ({})",
                        here.join(", ")
                    ));
                }
                let Some(parent) = &page.parent else { continue };
                let up = paths::page(parent);
                // 표 칸이 가진 페이지는 그 표가 놓인 페이지가 parent 다
                let held = |at: &&str| {
                    Kind::of(at) == Some(Kind::Table)
                        && places.get(*at).is_some_and(|v| v.contains(&up.as_str()))
                };
                if !exists(&up) {
                    errors.push(format!("{path}: parent 가 없는 페이지예요"));
                } else if all.contains_key(up.as_str())
                    && !here.contains(&up.as_str())
                    && !here.iter().any(held)
                {
                    errors.push(format!(
                        "{path}: parent 페이지에 이 페이지의 page 블럭이나 이 페이지를 가진 표 칸이 없어요"
                    ));
                } else if loops(all, path) {
                    errors.push(format!("{path}: parent 를 따라가면 처음으로 돌아와요"));
                }
            }
            Body::Table(_) if here.is_empty() && !complete => {}
            Body::Table(_) if here.len() != 1 => errors.push(format!(
                "{path}: 이 표를 가리키는 table 블럭이 하나여야 해요 (지금 {}개)",
                here.len()
            )),
            Body::Table(_) => {}
        }
    }
    errors
}

fn loops(all: &BTreeMap<&str, &Parsed>, path: &str) -> bool {
    let mut seen = HashSet::new();
    let mut at = path.to_string();
    loop {
        if !seen.insert(at.clone()) {
            return true;
        }
        let up = all.get(at.as_str()).and_then(|p| p.page()?.parent.as_ref());
        match up {
            Some(up) => at = paths::page(up),
            None => return false,
        }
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
        match accept_one(raw, bytes.clone()) {
            Ok((path, text)) => {
                out.insert(path, text);
            }
            Err(e) => errors.push(e),
        }
    }
    out
}

fn accept_one(raw: &str, bytes: Vec<u8>) -> Result<(String, String), String> {
    let path = paths::normalize(raw).map_err(|e| format!("{raw}: {e}"))?;
    if bytes.len() > MAX_BYTES {
        return Err(format!("{path}: 파일이 1MB 를 넘어요"));
    }
    match String::from_utf8(bytes) {
        Ok(text) => Ok((path, text)),
        Err(_) => Err(format!("{path}: UTF-8 글자가 아니에요")),
    }
}

fn ids_in<'a>(docs: impl Iterator<Item = &'a Parsed>) -> HashSet<&'a str> {
    docs.flat_map(|p| p.items()).filter_map(id_of).collect()
}

fn parsed(docs: &Docs) -> BTreeMap<&str, Parsed> {
    docs.iter()
        .filter_map(|(path, text)| Some((path.as_str(), parse(Kind::of(path)?, text).ok()?)))
        .collect()
}

/// 사람이 같은 항목으로 알아보는 값: 블럭은 글, 행은 첫 내용 열(없으면 첫 열)
fn name_of(p: &Parsed, item: &Object) -> Option<String> {
    let key = match &p.body {
        Body::Page(_) => "c",
        Body::Table(t) => t
            .cols
            .iter()
            .find(|c| table::type_of(c) == "content")
            .or(t.cols.first())
            .and_then(id_of)?,
    };
    match &p.body {
        Body::Page(_) if content::list(item, key).is_empty() => None,
        _ => item.get(key).map(|v| v.to_string()),
    }
}

/// 저장소에 없던 id 를 적거나(바꾼 id, 지어낸 id), 있던 항목의 id 를 지우면 거부한다.
/// `known` 은 저장소의 모든 id, `before` 는 경로마다 저장소의 문서다
fn check_ids<'a>(
    known: &HashSet<&str>,
    before: &dyn Fn(&str) -> Option<&'a Parsed>,
    now: &BTreeMap<String, Parsed>,
    errors: &mut Vec<String>,
) {
    for (path, p) in now {
        let items = p.items();
        for (i, item) in items.iter().enumerate() {
            if let Some(id) = id_of(item).filter(|id| !known.contains(id)) {
                errors.push(format!(
                    "{path}: {}번째 줄의 id {id} 는 원래 없던 id 예요. 기존 항목의 id 는 바꾸지 말고, 새 항목은 id 를 적지 마세요",
                    i + 2
                ));
            }
        }
        let Some(old) = before(path) else {
            continue;
        };
        let kept: HashSet<&str> = items.iter().filter_map(id_of).collect();
        let only = |p: &Parsed, name: &str| {
            p.items()
                .iter()
                .filter(|i| name_of(p, i).as_deref() == Some(name))
                .count()
                == 1
        };
        for (i, item) in items.iter().enumerate().filter(|(_, v)| id_of(v).is_none()) {
            let Some(name) = name_of(p, item) else {
                continue;
            };
            let lost = old.items().iter().find(|o| {
                name_of(old, o).as_ref() == Some(&name)
                    && id_of(o).is_some_and(|id| !kept.contains(id))
            });
            if let Some(id) = lost.and_then(id_of)
                && only(old, &name)
                && only(p, &name)
            {
                errors.push(format!(
                    "{path}: {}번째 줄에서 id {id} 가 빠졌어요. 기존 항목의 id 를 그대로 적어 주세요",
                    i + 2
                ));
            }
        }
    }
}

/// id 가 없는 항목에 `taken` 에 없는 id 를 준다
fn fill_ids(taken: &mut HashSet<String>, now: &mut BTreeMap<String, Parsed>) {
    for (path, p) in now.iter_mut() {
        let Some(prefix) = Kind::of(path).map(item_prefix) else {
            continue;
        };
        for item in p.items_mut().iter_mut().filter(|i| id_of(i).is_none()) {
            let id = new_id(prefix, taken);
            item.shift_insert(0, "id".into(), json!(id));
        }
    }
}

pub fn new_id(prefix: char, taken: &mut HashSet<String>) -> String {
    loop {
        let id = random_id(prefix);
        if taken.insert(id.clone()) {
            return id;
        }
    }
}

pub fn random_id(prefix: char) -> String {
    const CHARS: &[u8; 36] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut b = [0u8; 8];
    rand::fill(&mut b[..]);
    let tail: String = b
        .iter()
        .map(|b| CHARS[(*b % 36) as usize] as char)
        .collect();
    format!("{prefix}_{tail}")
}

/// 작업 결과에서만 본다. 내용이 그대로 다른 경로로 옮겨진 문서는 지운 것으로 세지 않는다
pub fn too_many_deletions(base: &Snapshot, changes: &Changes) -> Option<String> {
    let kept: HashSet<&String> = changes
        .iter()
        .filter(|(p, _)| !base.docs.contains_key(*p))
        .filter_map(|(_, t)| t.as_ref())
        .collect();
    let gone = changes
        .iter()
        .filter(|(_, t)| t.is_none())
        .filter_map(|(p, _)| base.docs.get(p))
        .filter(|d| !kept.contains(&d.text))
        .count();
    (gone > MAX_DELETIONS)
        .then(|| format!("한 번에 문서 {gone}개를 지우려고 했어요. 나눠서 요청해 주세요"))
}
