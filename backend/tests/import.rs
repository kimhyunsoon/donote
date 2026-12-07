use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::{Author, Repo};
use donote_backend::import;
use rusqlite::Connection;
use serde_json::json;

const SCHEMA: &str = include_str!("../src/schema.sql");
const PNG: &[u8] = &[
    0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n', 0, 0, 0, 13, b'I', b'H', b'D', b'R', 0, 0,
    0, 3, 0, 0, 0, 2, 8, 6, 0, 0, 0,
];

fn temp(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "donote-import-{}-{name}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn line(v: serde_json::Value) -> String {
    format!("{v}\n")
}

/// 페이지 하나와 사용자 1, 파일 f_old 가 있는 데이터 폴더
fn data_dir() -> PathBuf {
    let dir = temp("data");
    let db = Connection::open(dir.join("donote.db")).unwrap();
    db.execute_batch(SCHEMA).unwrap();
    db.execute(
        "INSERT INTO users (id, username, password_hash) VALUES (1, 'a', 'x')",
        [],
    )
    .unwrap();
    db.execute(
        "INSERT INTO files (id, name, mime, size) VALUES ('fold', 'a.pdf', 'application/pdf', 3)",
        [],
    )
    .unwrap();
    let repo = Repo::open(dir.join("docs")).unwrap();
    let mut docs = Docs::new();
    docs.insert(
        "/pages/p_keep.jsonl".into(),
        line(json!({"v": 1, "title": "남길 것", "icon": null, "parent": null}))
            + &line(json!({"id": "b_keep", "t": "file", "file": "fold", "as": "file"})),
    );
    repo.commit(None, &docs, Author::Manual, "처음").unwrap();
    dir
}

/// 맨 위 페이지, 하위 페이지, 표, 파일 하나를 넣는 준비 폴더
fn out_dir() -> PathBuf {
    let dir = temp("out");
    let pages = dir.join("docs/pages");
    let tables = dir.join("docs/tables");
    fs::create_dir_all(&pages).unwrap();
    fs::create_dir_all(&tables).unwrap();
    fs::write(
        pages.join("p_top.jsonl"),
        line(json!({"v": 1, "title": "위", "icon": null, "parent": null}))
            + &line(json!({"id": "b_1", "t": "text", "c": ["안녕 ", {"user": 1}]}))
            + &line(json!({"id": "b_2", "t": "page", "page": "p_sub"}))
            + &line(json!({"id": "b_3", "t": "table", "view": "table", "table": "t_one"})),
    )
    .unwrap();
    fs::write(
        pages.join("p_sub.jsonl"),
        line(json!({"v": 1, "title": "아래", "icon": null, "parent": "p_top"}))
            + &line(json!({"id": "b_4", "t": "file", "file": "fnew", "as": "thumb"})),
    )
    .unwrap();
    fs::write(
        tables.join("t_one.jsonl"),
        line(json!({"v": 1, "cols": [{"id": "c_a", "t": "money", "name": "금액", "alias": "값"}]}))
            + &line(json!({"id": "r_1", "c_a": 1200})),
    )
    .unwrap();
    fs::create_dir_all(dir.join("files")).unwrap();
    fs::write(dir.join("files/fnew"), PNG).unwrap();
    fs::write(
        dir.join("files.json"),
        json!([{"id": "fnew", "name": "그림.png"}]).to_string(),
    )
    .unwrap();
    fs::write(dir.join("order.json"), json!(["p_top"]).to_string()).unwrap();
    dir
}

fn prepare(data: &Path, out: &Path) -> Result<import::Plan, Vec<String>> {
    let db = import::open_db(data)?;
    import::prepare(data, out, &db)
}

fn head(data: &Path) -> Option<String> {
    Repo::open(data.join("docs")).unwrap().head().unwrap()
}

#[test]
fn compares_without_changing() {
    let (data, out) = (data_dir(), out_dir());
    let before = head(&data);
    let plan = prepare(&data, &out).unwrap();
    assert_eq!(
        plan.counts,
        import::Counts {
            pages: 2,
            tables: 1,
            blocks: 4,
            rows: 1,
            files: 1,
            file_bytes: PNG.len(),
            doc_bytes: plan.counts.doc_bytes,
            moves: 0,
        }
    );
    assert_eq!(plan.order, vec!["p_top".to_string(), "p_keep".to_string()]);
    assert_eq!(plan.files[0].mime, "image/png");
    assert_eq!(plan.files[0].size_wh, Some((3, 2)));
    assert_eq!(head(&data), before);
    assert!(!data.join("files/fnew").exists());
}

#[test]
fn applies_files_rows_commit_and_order() {
    let (data, out) = (data_dir(), out_dir());
    let db = import::open_db(&data).unwrap();
    db.execute(
        "INSERT INTO page_order (id, list) VALUES (1, '[\"p_keep\"]')",
        [],
    )
    .unwrap();
    let plan = import::prepare(&data, &out, &db).unwrap();
    let commit = import::apply(&data, &db, &plan).unwrap().unwrap();
    assert_eq!(head(&data).as_deref(), Some(commit.as_str()));
    assert_eq!(fs::read(data.join("files/fnew")).unwrap(), PNG);
    let (name, mime, w): (String, String, i64) = db
        .query_row(
            "SELECT name, mime, width FROM files WHERE id = 'fnew'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!(
        (name.as_str(), mime.as_str(), w),
        ("그림.png", "image/png", 3)
    );
    let list: String = db
        .query_row("SELECT list FROM page_order WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(list, r#"["p_top","p_keep"]"#);
    let tree = Repo::open(data.join("docs"))
        .unwrap()
        .read(&commit)
        .unwrap();
    assert!(tree.contains_key("/pages/p_keep.jsonl"));
    assert!(tree.contains_key("/pages/p_sub.jsonl"));
    assert!(tree.contains_key("/tables/t_one.jsonl"));
    let msg = Repo::open(data.join("docs"))
        .unwrap()
        .find(None, &commit, import::MESSAGE)
        .unwrap();
    assert_eq!(msg.as_deref(), Some(commit.as_str()));
}

#[test]
fn refuses_existing_path() {
    let (data, out) = (data_dir(), out_dir());
    fs::write(
        out.join("docs/pages/p_keep.jsonl"),
        line(json!({"v": 1, "title": "덮어쓰기", "icon": null, "parent": null})),
    )
    .unwrap();
    let errors = prepare(&data, &out).err().unwrap();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("p_keep") && e.contains("이미 있는 문서"))
    );
}

#[test]
fn refuses_missing_empty_and_known_files() {
    let (data, out) = (data_dir(), out_dir());
    fs::write(
        out.join("files.json"),
        json!([{"id": "fnew", "name": "a"}, {"id": "fgone", "name": "b"}, {"id": "fold", "name": "c"}, {"id": "fzero", "name": "d"}])
            .to_string(),
    )
    .unwrap();
    fs::write(out.join("files/fzero"), b"").unwrap();
    fs::write(out.join("files/fold"), b"x").unwrap();
    let errors = prepare(&data, &out).err().unwrap();
    assert!(errors.iter().any(|e| e.contains("fgone")));
    assert!(
        errors
            .iter()
            .any(|e| e.contains("fzero") && e.contains("비어"))
    );
    assert!(
        errors
            .iter()
            .any(|e| e.contains("fold") && e.contains("이미 있는 id"))
    );
}

#[test]
fn shows_check_errors() {
    let (data, out) = (data_dir(), out_dir());
    fs::write(
        out.join("docs/pages/p_sub.jsonl"),
        line(json!({"v": 1, "title": "아래", "icon": null, "parent": "p_top"}))
            + &line(json!({"id": "b_4", "t": "pageref", "page": "p_none"}))
            + &line(json!({"id": "b_5", "t": "text", "c": [{"user": 9}]})),
    )
    .unwrap();
    let errors = prepare(&data, &out).err().unwrap();
    assert!(errors.iter().any(|e| e.contains("없는 페이지")));
    assert!(errors.iter().any(|e| e.contains("없는 사용자")));
}

#[test]
fn refuses_pending_edits() {
    let (data, out) = (data_dir(), out_dir());
    let db = import::open_db(&data).unwrap();
    db.execute(
        "INSERT INTO pending (path, text, base, at) VALUES ('/pages/p_keep.jsonl', 'x', NULL, 0)",
        [],
    )
    .unwrap();
    let errors = import::prepare(&data, &out, &db).err().unwrap();
    assert!(errors[0].contains("커밋을 기다리는"));
}

#[test]
fn undoes_files_and_rows_when_commit_fails() {
    let (data, out) = (data_dir(), out_dir());
    let db = import::open_db(&data).unwrap();
    let plan = import::prepare(&data, &out, &db).unwrap();
    // 준비한 뒤에 다른 커밋이 들어오면 커밋은 거부된다
    let repo = Repo::open(data.join("docs")).unwrap();
    let mut docs = Docs::new();
    docs.insert(
        "/pages/p_keep.jsonl".into(),
        line(json!({"v": 1, "title": "바뀜", "icon": null, "parent": null}))
            + &line(json!({"id": "b_keep", "t": "file", "file": "fold", "as": "file"})),
    );
    repo.commit(plan.head.as_deref(), &docs, Author::Manual, "사이에")
        .unwrap();
    assert!(import::apply(&data, &db, &plan).is_err());
    assert!(!data.join("files/fnew").exists());
    let n: i64 = db
        .query_row("SELECT count(*) FROM files WHERE id = 'fnew'", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn writes_only_into_the_given_data_dir() {
    let (data, out) = (data_dir(), out_dir());
    let other = temp("env");
    // 설정의 데이터 폴더가 달라도 인자의 폴더에만 쓴다
    unsafe { std::env::set_var("DATA_DIR", &other) };
    let db = import::open_db(&data).unwrap();
    let plan = import::prepare(&data, &out, &db).unwrap();
    import::apply(&data, &db, &plan).unwrap();
    assert!(data.join("files/fnew").exists());
    assert_eq!(fs::read_dir(&other).unwrap().count(), 0);
}

/// p_top 의 끝에 지금 있는 p_keep 의 자리를 두고 moves.json 에 적는다
fn with_move(out: &Path) {
    let top = out.join("docs/pages/p_top.jsonl");
    let text = fs::read_to_string(&top).unwrap()
        + &line(json!({"id": "b_6", "t": "page", "page": "p_keep"}));
    fs::write(&top, text).unwrap();
    fs::write(
        out.join("moves.json"),
        json!({"p_keep": "p_top"}).to_string(),
    )
    .unwrap();
}

#[test]
fn moves_existing_page_under_new_parent() {
    let (data, out) = (data_dir(), out_dir());
    with_move(&out);
    let db = import::open_db(&data).unwrap();
    db.execute(
        "INSERT INTO page_order (id, list) VALUES (1, '[\"p_keep\"]')",
        [],
    )
    .unwrap();
    let plan = import::prepare(&data, &out, &db).unwrap();
    assert_eq!(plan.counts.moves, 1);
    assert_eq!(plan.counts.pages, 2);
    assert_eq!(plan.order, vec!["p_top".to_string()]);
    let commit = import::apply(&data, &db, &plan).unwrap().unwrap();
    let tree = Repo::open(data.join("docs"))
        .unwrap()
        .read(&commit)
        .unwrap();
    let keep = String::from_utf8(tree["/pages/p_keep.jsonl"].clone().unwrap()).unwrap();
    let mut lines = keep.lines();
    let head: serde_json::Value = serde_json::from_str(lines.next().unwrap()).unwrap();
    assert_eq!(head["parent"], "p_top");
    assert_eq!(head["title"], "남길 것");
    assert!(lines.next().unwrap().contains("b_keep"));
    let list: String = db
        .query_row("SELECT list FROM page_order WHERE id = 1", [], |r| r.get(0))
        .unwrap();
    assert_eq!(list, r#"["p_top"]"#);
}

#[test]
fn refuses_moves_of_unknown_pages_or_parents() {
    let (data, out) = (data_dir(), out_dir());
    fs::write(
        out.join("moves.json"),
        json!({"p_sub": "p_top", "p_keep": "p_none"}).to_string(),
    )
    .unwrap();
    let errors = prepare(&data, &out).err().unwrap();
    assert!(
        errors
            .iter()
            .any(|e| e.contains("p_sub") && e.contains("지금 있는 페이지가 아니에요"))
    );
    assert!(
        errors
            .iter()
            .any(|e| e.contains("p_none") && e.contains("없는 페이지"))
    );
}

#[test]
fn refuses_move_without_place_in_parent() {
    let (data, out) = (data_dir(), out_dir());
    fs::write(
        out.join("moves.json"),
        json!({"p_keep": "p_top"}).to_string(),
    )
    .unwrap();
    assert!(prepare(&data, &out).is_err());
}
