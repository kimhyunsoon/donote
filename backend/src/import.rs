//! 다른 곳에서 준비한 문서와 파일을 데이터 폴더에 넣는다.
//! 설정(CONFIG)과 전역 DB 연결을 쓰지 않고 인자로 받은 데이터 폴더만 다룬다.
//!
//! 준비한 폴더(out)
//!   docs/pages/p_<id>.jsonl, docs/tables/t_<id>.jsonl   넣을 문서
//!   files.json                                          [{"id", "name"}]
//!   files/<id>                                          파일 내용
//!   order.json                                          맨 위 페이지 순서 ["p_..."] (없어도 된다)
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::Value;

use crate::docs::check::{self, Docs, Files, Known};
use crate::docs::content::is_file_id;
use crate::docs::library::Snapshot;
use crate::docs::paths::{self, Kind};
use crate::docs::repo::{Author, Repo};
use crate::{files, image_size};

pub const MESSAGE: &str = "노션에서 옮김";

type Errors = Vec<String>;

/// 넣을 파일 하나
pub struct NewFile {
    pub id: String,
    pub name: String,
    pub mime: &'static str,
    pub size: usize,
    pub size_wh: Option<(u32, u32)>,
    pub data: Vec<u8>,
}

/// 견준 결과
#[derive(Default, Debug, PartialEq, Eq)]
pub struct Counts {
    pub pages: usize,
    pub tables: usize,
    pub blocks: usize,
    pub rows: usize,
    pub files: usize,
    pub file_bytes: usize,
    pub doc_bytes: usize,
}

pub struct Plan {
    pub head: Option<String>,
    /// 검사를 통과한 저장소 전체(지금 문서와 넣을 문서)
    pub docs: Docs,
    pub files: Vec<NewFile>,
    pub order: Vec<String>,
    pub counts: Counts,
}

fn one<E: std::fmt::Display>(what: &str) -> impl Fn(E) -> Errors + '_ {
    move |e| vec![format!("{what}: {e}")]
}

pub fn open_db(data: &Path) -> Result<Connection, Errors> {
    let path = data.join("donote.db");
    if !path.exists() {
        return Err(vec!["데이터베이스가 없어요".into()]);
    }
    let c = Connection::open(&path).map_err(one("데이터베이스"))?;
    c.pragma_update(None, "foreign_keys", "ON")
        .map_err(one("데이터베이스"))?;
    Ok(c)
}

/// 넣기 전에 모두 확인한다. 데이터 폴더는 바꾸지 않는다
pub fn prepare(data: &Path, out: &Path, db: &Connection) -> Result<Plan, Errors> {
    let waiting: i64 = db
        .query_row("SELECT count(*) FROM pending", [], |r| r.get(0))
        .map_err(one("pending"))?;
    if waiting > 0 {
        return Err(vec![format!(
            "커밋을 기다리는 편집이 {waiting}개 있어요. 백엔드를 켜서 커밋한 뒤 다시 하세요"
        )]);
    }
    let repo = Repo::open(data.join("docs")).map_err(one("문서 저장소"))?;
    let head = repo.head().map_err(one("문서 저장소"))?;
    let tree = match &head {
        Some(h) => repo.read(h).map_err(one("문서 저장소"))?,
        None => Default::default(),
    };
    let mut all = Files::new();
    let mut foreign = vec![];
    for (path, bytes) in &tree {
        match (paths::split(path), bytes) {
            (Some(_), Some(b)) => {
                all.insert(path.clone(), b.clone());
            }
            _ => foreign.push(path.clone()),
        }
    }
    if !foreign.is_empty() {
        return Err(vec![format!(
            "문서가 아닌 파일이 있어요: {}",
            foreign.join(", ")
        )]);
    }

    let mut errors = vec![];
    let new_docs = read_docs(&out.join("docs"), &mut errors);
    for path in new_docs.keys() {
        if all.contains_key(path) {
            errors.push(format!("{path}: 이미 있는 문서예요"));
        }
    }
    let new_files = read_files(out, db, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut users = HashSet::new();
    let mut known_files = HashSet::new();
    {
        let mut q = db.prepare("SELECT id FROM users").map_err(one("users"))?;
        let ids = q
            .query_map([], |r| r.get::<_, i64>(0))
            .map_err(one("users"))?;
        for id in ids {
            users.insert(id.map_err(one("users"))?);
        }
        let mut q = db.prepare("SELECT id FROM files").map_err(one("files"))?;
        let ids = q
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(one("files"))?;
        for id in ids {
            known_files.insert(id.map_err(one("files"))?);
        }
    }
    known_files.extend(new_files.iter().map(|f| f.id.clone()));
    all.extend(new_docs.iter().map(|(p, b)| (p.clone(), b.clone())));
    let docs = check::check(
        &all,
        None,
        &Known {
            files: known_files,
            users,
        },
    )?;

    let order = read_order(out, &docs, &mut errors);
    if !errors.is_empty() {
        return Err(errors);
    }
    let mut counts = Counts::default();
    for path in new_docs.keys() {
        let text = &docs[path];
        let items = text.lines().count().saturating_sub(1);
        counts.doc_bytes += text.len();
        match Kind::of(path) {
            Some(Kind::Page) => {
                counts.pages += 1;
                counts.blocks += items;
            }
            Some(Kind::Table) => {
                counts.tables += 1;
                counts.rows += items;
            }
            None => {}
        }
    }
    counts.files = new_files.len();
    counts.file_bytes = new_files.iter().map(|f| f.size).sum();
    Ok(Plan {
        head,
        docs,
        files: new_files,
        order,
        counts,
    })
}

fn read_docs(dir: &Path, errors: &mut Errors) -> Files {
    let mut out = Files::new();
    for kind in [Kind::Page, Kind::Table] {
        let folder = dir.join(kind.folder());
        let Ok(list) = fs::read_dir(&folder) else {
            continue;
        };
        let mut names: Vec<PathBuf> = list.filter_map(|e| e.ok().map(|e| e.path())).collect();
        names.sort();
        for p in names {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let path = format!("/{}/{name}", kind.folder());
            if paths::split(&path).is_none() {
                errors.push(format!("{path}: 문서 이름이 아니에요"));
                continue;
            }
            match fs::read(&p) {
                Ok(b) => {
                    out.insert(path, b);
                }
                Err(e) => errors.push(format!("{path}: {e}")),
            }
        }
    }
    if out.is_empty() {
        errors.push("넣을 문서가 없어요".into());
    }
    out
}

fn read_files(out: &Path, db: &Connection, errors: &mut Errors) -> Vec<NewFile> {
    let list = match fs::read(out.join("files.json")) {
        Ok(b) => b,
        Err(_) => return vec![],
    };
    let Ok(Value::Array(list)) = serde_json::from_slice::<Value>(&list) else {
        errors.push("files.json 은 [{id, name}] 목록이어야 해요".into());
        return vec![];
    };
    let mut seen = HashSet::new();
    let mut found = vec![];
    for item in list {
        let id = item.get("id").and_then(Value::as_str).unwrap_or("");
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        if !is_file_id(id) {
            errors.push(format!("files.json: 파일 id 모양이 아니에요 ({id})"));
            continue;
        }
        if !seen.insert(id.to_string()) {
            errors.push(format!("files.json: {id} 가 두 번 나와요"));
            continue;
        }
        let exists = db
            .query_row("SELECT 1 FROM files WHERE id = ?", params![id], |_| Ok(()))
            .optional();
        match exists {
            Ok(Some(())) => {
                errors.push(format!("파일 {id}: 이미 있는 id 예요"));
                continue;
            }
            Ok(None) => {}
            Err(e) => {
                errors.push(format!("파일 {id}: {e}"));
                continue;
            }
        }
        let data = match fs::read(out.join("files").join(id)) {
            Ok(d) => d,
            Err(e) => {
                errors.push(format!("파일 {id}: {e}"));
                continue;
            }
        };
        if data.is_empty() {
            errors.push(format!("파일 {id}: 비어 있어요"));
            continue;
        }
        if data.len() > files::MAX_SIZE {
            errors.push(format!("파일 {id}: 20MB 를 넘어요"));
            continue;
        }
        let mime = files::sniff(&data);
        let size_wh = if files::is_image(mime) {
            image_size::of(&data)
        } else {
            None
        };
        found.push(NewFile {
            id: id.to_string(),
            name: files::clean_name(name),
            mime,
            size: data.len(),
            size_wh,
            data,
        });
    }
    found
}

/// 맨 위 순서. 적은 것 가운데 맨 위가 아닌 페이지는 오류이고, 적지 않은 맨 위 페이지는 지금 순서를 지켜 끝에 붙인다
fn read_order(out: &Path, docs: &Docs, errors: &mut Errors) -> Vec<String> {
    let snap = Snapshot::new(
        None,
        docs.iter()
            .map(|(p, t)| (p.clone(), Some(t.as_bytes().to_vec())))
            .collect(),
    );
    let roots: Vec<String> = snap.roots().into_iter().map(String::from).collect();
    let Ok(b) = fs::read(out.join("order.json")) else {
        return roots;
    };
    let Ok(list) = serde_json::from_slice::<Vec<String>>(&b) else {
        errors.push("order.json 은 페이지 id 목록이어야 해요".into());
        return vec![];
    };
    let mut order = vec![];
    for id in list {
        if !roots.contains(&id) {
            errors.push(format!("order.json: {id} 는 맨 위 페이지가 아니에요"));
        } else if !order.contains(&id) {
            order.push(id);
        }
    }
    order
}

/// 맨 위 순서를 정한다. 지금 순서에 있는 다른 맨 위 페이지는 그 순서대로 뒤에 붙인다
fn merged_order(db: &Connection, plan: &Plan, roots: &[String]) -> Result<Vec<String>, Errors> {
    let was: Option<String> = db
        .query_row("SELECT list FROM page_order WHERE id = 1", [], |r| r.get(0))
        .optional()
        .map_err(one("page_order"))?;
    let was: Vec<String> = was
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    let mut list = plan.order.clone();
    for id in was.iter().chain(roots) {
        if roots.contains(id) && !list.contains(id) {
            list.push(id.clone());
        }
    }
    Ok(list)
}

/// 파일을 쓰고 줄을 넣은 뒤 커밋한다. 커밋하지 못하면 넣은 줄과 파일을 지운다
pub fn apply(data: &Path, db: &Connection, plan: &Plan) -> Result<Option<String>, Errors> {
    let dir = data.join("files");
    fs::create_dir_all(&dir).map_err(one("files"))?;
    let mut written = vec![];
    let undo = |written: &[PathBuf]| {
        for p in written {
            let _ = fs::remove_file(p);
        }
    };
    for f in &plan.files {
        let to = dir.join(&f.id);
        if to.exists() {
            undo(&written);
            return Err(vec![format!("파일 {}: 데이터 폴더에 이미 있어요", f.id)]);
        }
        let tmp = dir.join(format!(".{}.import", f.id));
        let done = fs::write(&tmp, &f.data).and_then(|()| fs::rename(&tmp, &to));
        if let Err(e) = done {
            let _ = fs::remove_file(&tmp);
            undo(&written);
            return Err(vec![format!("파일 {}: {e}", f.id)]);
        }
        written.push(to);
    }
    let inserted = insert_rows(db, plan);
    if let Err(e) = inserted {
        undo(&written);
        return Err(e);
    }
    let snap = Snapshot::new(
        None,
        plan.docs
            .iter()
            .map(|(p, t)| (p.clone(), Some(t.as_bytes().to_vec())))
            .collect(),
    );
    let roots: Vec<String> = snap.roots().into_iter().map(String::from).collect();
    let committed = Repo::open(data.join("docs"))
        .map_err(one("문서 저장소"))
        .and_then(|repo| {
            repo.commit(plan.head.as_deref(), &plan.docs, Author::Manual, MESSAGE)
                .map_err(one("커밋"))
        });
    let commit = match committed {
        Ok(c) => c,
        Err(e) => {
            remove_rows(db, plan);
            undo(&written);
            return Err(e);
        }
    };
    let order = merged_order(db, plan, &roots)?;
    db.execute(
        "INSERT INTO page_order (id, list) VALUES (1, ?) \
         ON CONFLICT (id) DO UPDATE SET list = excluded.list",
        params![serde_json::to_string(&order).unwrap_or_default()],
    )
    .map_err(one("page_order"))?;
    Ok(commit)
}

fn insert_rows(db: &Connection, plan: &Plan) -> Result<(), Errors> {
    let tx = db.unchecked_transaction().map_err(one("files"))?;
    for f in &plan.files {
        let (w, h) = f.size_wh.map_or((None, None), |(w, h)| (Some(w), Some(h)));
        tx.execute(
            "INSERT INTO files (id, name, mime, size, width, height) VALUES (?, ?, ?, ?, ?, ?)",
            params![f.id, f.name, f.mime, f.size as i64, w, h],
        )
        .map_err(one("files"))?;
    }
    tx.commit().map_err(one("files"))
}

fn remove_rows(db: &Connection, plan: &Plan) {
    for f in &plan.files {
        let _ = db.execute("DELETE FROM files WHERE id = ?", params![f.id]);
    }
}

/// 사람이 읽는 개수
pub fn describe(c: &Counts) -> BTreeMap<&'static str, usize> {
    BTreeMap::from([
        ("페이지", c.pages),
        ("표", c.tables),
        ("블럭", c.blocks),
        ("행", c.rows),
        ("파일", c.files),
        ("파일 바이트", c.file_bytes),
        ("문서 바이트", c.doc_bytes),
    ])
}
