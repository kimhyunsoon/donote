//! 외부 AI 의 페이지 도구. 쓰기는 화면과 같은 연산과 검사를 지나고, 호출 하나가 커밋 하나다
use serde_json::{Map, Value, json};

use crate::core::db::{self, DbError};
use crate::docs::check::{MAX_DELETIONS, random_id};
use crate::docs::edit::{self, Draft, Refused};
use crate::docs::id_of;
use crate::docs::library::head_rev;
use crate::docs::notice::Notice;
use crate::docs::page::owned;
use crate::docs::table::type_of;
use crate::edits::{self, Outcome, Save, Saved};
use crate::mcp::keys::{Key, Scope};
use crate::pensieve::store::{Error as PvError, pointing_to};
use crate::pensieve::today;
use crate::routes::pages::with_names;
use crate::{files, order, params, pending, socket};

type Error = Box<dyn std::error::Error + Send + Sync>;

/// 한 번에 보낼 수 있는 연산
pub const MAX_OPS: usize = 200;
const READ_LIMIT: u64 = 100;
const READ_MAX: u64 = 500;
/// 쓰기 기록을 두는 날수
const LOG_DAYS: i64 = 90;
/// 거절 사유로 남기는 글자 수
const WHY_MAX: usize = 200;

const GUIDE: &str = include_str!("pages_guide.md");

pub enum Fail {
    /// AI 가 고쳐서 다시 할 수 있는 것. 문장과 지금 내용
    Tool(String, Option<Value>),
    Internal(Error),
}

impl From<Error> for Fail {
    fn from(e: Error) -> Self {
        Fail::Internal(e)
    }
}

impl From<DbError> for Fail {
    fn from(e: DbError) -> Self {
        Fail::Internal(e.to_string().into())
    }
}

pub type Out = Result<Value, Fail>;

pub fn fail(why: impl Into<String>) -> Fail {
    Fail::Tool(why.into(), None)
}

fn missing(id: &str) -> Fail {
    fail(format!(
        "{id} 페이지가 없어요. pages_tree 나 pages_search 로 id 를 확인해 주세요"
    ))
}

fn text<'a>(args: &'a Value, key: &str) -> Result<&'a str, Fail> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| fail(format!("{key} 에 글자를 적어 주세요")))
}

/// 적지 않으면 None, null 이면 Some(None)
fn place_arg(args: &Value, key: &str) -> Result<Option<Option<String>>, Fail> {
    match args.get(key) {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::String(s)) => Ok(Some(Some(s.clone()))),
        Some(_) => Err(fail(format!("{key} 는 페이지 id 나 null 이어야 해요"))),
    }
}

fn object(v: Value) -> Map<String, Value> {
    match v {
        Value::Object(m) => m,
        _ => Map::new(),
    }
}

/// 안내 글과 멘션에 쓰는 사용자. `me` 는 키 주인이다
pub fn guide(key: &Key, _args: &Value) -> Out {
    let sql = "SELECT id, name FROM users WHERE left_at IS NULL ORDER BY id";
    let users = db::all(&db::conn(), sql, &[])?;
    Ok(json!({ "guide": GUIDE, "users": users, "me": key.user_id }))
}

pub fn tree(_key: &Key, _args: &Value) -> Out {
    let now = pending::current()?;
    Ok(now.tree(&order::sync(&now)?))
}

pub fn search(_key: &Key, args: &Value) -> Out {
    let q = text(args, "query")?;
    let now = pending::current()?;
    Ok(json!({ "results": now.search(q, &files::names()?) }))
}

/// 블럭은 `offset` 부터 `limit` 개. 그 범위에 놓인 표는 열과 행을 모두 싣는다
pub fn read(key: &Key, args: &Value) -> Out {
    let id = text(args, "page")?;
    let offset = args.get("offset").and_then(Value::as_u64).unwrap_or(0) as usize;
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .unwrap_or(READ_LIMIT)
        .clamp(1, READ_MAX) as usize;
    let now = pending::current()?;
    let Some(mut v) = now.view(id) else {
        return Err(missing(id));
    };
    if let Value::Array(all) = v.page["blocks"].take() {
        let total = all.len();
        let end = total.min(offset.saturating_add(limit));
        let shown: Vec<Value> = all.into_iter().skip(offset).take(limit).collect();
        let tables: Vec<&str> = shown
            .iter()
            .filter(|b| b["t"] == "table")
            .filter_map(|b| b["table"].as_str())
            .collect();
        if let Some(t) = v.page["tables"].as_object_mut() {
            t.retain(|k, _| tables.contains(&k.as_str()));
        }
        v.page["total"] = json!(total);
        v.page["next_offset"] = if end < total { json!(end) } else { Value::Null };
        v.page["blocks"] = Value::Array(shown);
    } else {
        v.page["error"] = json!("페이지 형식이 어긋나 블럭을 읽을 수 없어요");
    }
    // Pensieve 를 읽을 수 없는 키에는 기억을 싣지 않는다
    if key.allows(Scope::PensieveRead) {
        let memories = match pointing_to(&db::conn(), key.user_id, id, today()) {
            Ok(list) => list,
            Err(PvError::Db(e)) => return Err(e.into()),
            Err(_) => vec![],
        };
        v.page["memories"] = json!(memories);
    }
    Ok(with_names(v)?)
}

pub fn file(_key: &Key, args: &Value) -> Out {
    let id = text(args, "file")?;
    match files::find(id)? {
        Some(row) => Ok(Value::Object(row)),
        None => Err(fail(format!("{id} 파일이 없어요"))),
    }
}

/// 저장하지 못한 까닭을 AI 가 고칠 수 있는 문장으로
fn refused(out: Outcome) -> Fail {
    match out {
        Outcome::Saved(_) => fail(""),
        Outcome::Refused(Refused::Missing) => {
            fail("없는 페이지예요. pages_tree 나 pages_search 로 id 를 확인해 주세요")
        }
        Outcome::Refused(Refused::Changed(now)) => Fail::Tool(
            "그사이 바뀌었거나 없는 블럭, 행, 열, 페이지예요. 아무것도 저장하지 않았어요. \
             지금 내용(now)을 보고 블럭은 지금 rev, 표는 지금 값을 was 로 적어 다시 해 주세요"
                .into(),
            Some(json!({ "now": now })),
        ),
        Outcome::Refused(Refused::Referenced(pages)) => Fail::Tool(
            "다른 페이지가 지우려는 페이지를 가리키고 있어요. 그 페이지들의 pageref 블럭과 \
             페이지 조각을 먼저 지워 주세요"
                .into(),
            Some(json!({ "pages": pages })),
        ),
        Outcome::Refused(Refused::NoFile(files)) => Fail::Tool(
            "없는 파일을 가리켜요. 파일 id 는 문서에 이미 있는 것이나 pages_import, pages_upload 로 올린 것만 써요".into(),
            Some(json!({ "files": files })),
        ),
        Outcome::Refused(Refused::Bad(why)) => {
            let word =
                !why.is_empty() && why.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            if word {
                fail(format!(
                    "연산의 {why} 가 없거나 맞지 않아요. pages_guide 의 연산 모양을 보세요"
                ))
            } else {
                fail(why)
            }
        }
        Outcome::Invalid(list) => fail(format!(
            "검사를 통과하지 못해 저장하지 않았어요. {}",
            list.join(" / ")
        )),
        Outcome::Locked => fail("지금은 문서를 고칠 수 없어요. 사용자에게 알려 주세요"),
        Outcome::Busy => fail("다른 편집과 겹쳐 저장하지 못했어요. 다시 해 주세요"),
    }
}

/// 바로 커밋한다. 열린 화면에는 모두 알린다
fn write(
    key: &Key,
    tool: &str,
    change: impl Fn(&mut Draft) -> Result<(), Refused>,
) -> Result<Box<Saved>, Fail> {
    let how = Save::Mcp(format!("{}: {tool}", key.name));
    match edits::apply(&how, None, Some(key.user_id), change)? {
        Outcome::Saved(s) => Ok(s),
        other => Err(refused(other)),
    }
}

/// 바뀐 문서의 id
fn changed(s: &Saved) -> Vec<String> {
    s.after
        .differ_from(&s.before)
        .iter()
        .filter_map(|p| {
            let doc = s.after.docs.get(p).or_else(|| s.before.docs.get(p))?;
            Some(doc.id.clone())
        })
        .collect()
}

/// 저장한 뒤의 페이지 rev 와 블럭별 rev. 이어서 고칠 때 다시 읽지 않아도 된다
fn result(page: &str, s: &Saved, added: Vec<String>) -> Value {
    let mut v = json!({
        "page": page,
        "changed": changed(s),
        "commit": s.commit,
        "added": added,
    });
    if let Some(p) = s.after.page(page) {
        v["rev"] = json!(s.after.page_rev(page));
        v["head"] = json!(head_rev(p));
        v["revs"] = edit::revs(p);
        let tables: Map<String, Value> = p
            .blocks
            .iter()
            .filter_map(owned)
            .filter(|(t, _)| *t == "table")
            .map(|(_, t)| (t.to_string(), json!(s.after.table_rev(t))))
            .collect();
        v["tables"] = Value::Object(tables);
    }
    v
}

/// 블럭의 `rev` 는 읽을 때 붙은 것이라 뺀다. id 가 없으면 채운다
fn new_block(b: &mut Map<String, Value>, prefix: char, added: &mut Vec<String>) -> String {
    b.remove("rev");
    match id_of(b) {
        Some(id) => id.to_string(),
        None => {
            let id = random_id(prefix);
            b.insert("id".into(), json!(id));
            added.push(id.clone());
            id
        }
    }
}

/// 블럭을 맨 앞에 둔다. id 가 있으면 그대로다
fn front(b: Map<String, Value>) -> Map<String, Value> {
    let mut out = Map::new();
    if let Some(id) = b.get("id") {
        out.insert("id".into(), id.clone());
    }
    out.extend(b.into_iter().filter(|(k, _)| k != "id"));
    out
}

/// AI 가 적지 않아도 되는 id 를 채운다. 다시 시도해도 같은 id 를 쓰도록 연산 밖에서 한 번만 한다
fn prepare(ops: Vec<Value>, added: &mut Vec<String>) -> Result<Vec<Value>, Fail> {
    let mut out = vec![];
    for (i, op) in ops.into_iter().enumerate() {
        let Value::Object(mut m) = op else {
            return Err(fail(format!("{}번째 연산이 객체가 아니에요", i + 1)));
        };
        let kind = m
            .get("op")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        match kind.as_str() {
            "insert" | "set" => {
                if let Some(Value::Object(mut b)) = m.remove("block") {
                    let rev = b.remove("rev");
                    if kind == "set" {
                        if let Some(r) = rev {
                            m.entry("rev").or_insert(r);
                        }
                    } else {
                        new_block(&mut b, 'b', added);
                        let page = b.get("t").and_then(Value::as_str) == Some("page");
                        if page && !b.contains_key("page") {
                            let child = random_id('p');
                            b.insert("page".into(), json!(child));
                            added.push(child);
                        }
                    }
                    m.insert("block".into(), Value::Object(front(b)));
                }
            }
            "table_create" => {
                let mut b = object(m.remove("block").unwrap_or(json!({})));
                new_block(&mut b, 'b', added);
                b.entry("t").or_insert(json!("table"));
                b.entry("view").or_insert(json!("table"));
                if !b.contains_key("table") {
                    let t = random_id('t');
                    b.insert("table".into(), json!(t));
                    added.push(t);
                }
                m.insert("block".into(), Value::Object(front(b)));
                if let Some(Value::Array(rows)) = m.get_mut("rows") {
                    for r in rows.iter_mut().filter_map(Value::as_object_mut) {
                        new_block(r, 'r', added);
                        *r = front(std::mem::take(r));
                    }
                }
            }
            "row_insert" => {
                if let Some(Value::Object(r)) = m.get_mut("row") {
                    new_block(r, 'r', added);
                }
            }
            "col_insert" => {
                m.entry("cells").or_insert(json!({}));
            }
            _ => {}
        }
        out.push(Value::Object(m));
    }
    Ok(out)
}

/// 지금 문서에서 정해지는 값을 채운다. 앞 연산이 만든 열과 행도 보도록 적용하기 바로 전에 한다.
/// 자리를 적지 않은 블럭과 행은 끝에 놓는다
fn complete(d: &Draft, page: &str, op: &Value) -> Value {
    let mut op = op.clone();
    let Some(m) = op.as_object_mut() else {
        return op;
    };
    let kind = m
        .get("op")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let table = m
        .get("table")
        .and_then(Value::as_str)
        .and_then(|t| d.table(t));
    let col_type = |c: &str| table?.col(c).map(|x| json!(type_of(x)));
    match kind.as_str() {
        "insert" if !m.contains_key("after") => {
            let last = d.page(page).and_then(|p| p.blocks.last()).and_then(id_of);
            m.insert("after".into(), json!(last));
        }
        "row_insert" => {
            if !m.contains_key("after") {
                let last = table.and_then(|t| t.rows.last()).and_then(id_of);
                m.insert("after".into(), json!(last));
            }
            if !m.contains_key("types") {
                let types: Map<String, Value> = m
                    .get("row")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flat_map(|r| r.keys())
                    .filter(|k| *k != "id")
                    .filter_map(|k| Some((k.clone(), col_type(k)?)))
                    .collect();
                m.insert("types".into(), Value::Object(types));
            }
        }
        "cell" if !m.contains_key("t") => {
            if let Some(t) = m.get("col").and_then(Value::as_str).and_then(col_type) {
                m.insert("t".into(), t);
            }
        }
        _ => {}
    }
    op
}

/// 묶음의 연산을 차례로 적용한다
fn apply_all(d: &mut Draft, page: &str, ops: &[Value]) -> Result<(), Refused> {
    for op in ops {
        let op = complete(d, page, op);
        d.apply(page, &op)?;
    }
    Ok(())
}

/// 블럭과 표의 연산 묶음. 모두 되거나 모두 안 된다
pub fn edit(key: &Key, args: &Value) -> Out {
    let page = text(args, "page")?.to_string();
    let ops = match args.get("ops") {
        Some(Value::Array(a)) if !a.is_empty() && a.len() <= MAX_OPS => a.clone(),
        _ => return Err(fail(format!("ops 에 연산을 1~{MAX_OPS}개 적어 주세요"))),
    };
    let now = pending::current()?;
    if now.page(&page).is_none() {
        return Err(missing(&page));
    }
    let mut added = vec![];
    let ops = prepare(ops, &mut added)?;
    let s = write(key, "pages_edit", |d| apply_all(d, &page, &ops))?;
    Ok(result(&page, &s, added))
}

/// 새 페이지와 처음 블럭들. 부모를 적으면 그 아래, 아니면 맨 위에 둔다
pub fn create(key: &Key, args: &Value) -> Out {
    let title = text(args, "title")?;
    let parent = match args.get("parent") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.clone()),
        Some(_) => return Err(fail("parent 는 페이지 id 나 null 이어야 해요")),
    };
    let after = place_arg(args, "after")?;
    let blocks = match args.get("blocks") {
        None | Some(Value::Null) => vec![],
        Some(Value::Array(a)) if a.len() <= MAX_OPS => a.clone(),
        Some(_) => {
            return Err(fail(format!(
                "blocks 는 블럭 {MAX_OPS}개까지의 목록이어야 해요"
            )));
        }
    };
    let now = pending::current()?;
    if let Some(up) = &parent
        && now.page(up).is_none()
    {
        return Err(missing(up));
    }
    let id = random_id('p');
    let mut head = Map::new();
    head.insert("title".into(), json!(title));
    head.insert(
        "icon".into(),
        args.get("icon").cloned().unwrap_or(Value::Null),
    );
    let ops: Vec<Value> = blocks
        .into_iter()
        .map(|b| json!({ "op": "insert", "block": b }))
        .collect();
    let mut added = vec![];
    let ops = prepare(ops, &mut added)?;
    let s = write(key, "pages_create", |d| {
        match &parent {
            Some(up) => {
                d.create_in(&id, up, &head)?;
                if let Some(after) = &after {
                    d.move_page(&id, Some(up), Some(after.as_deref()))?;
                }
            }
            None => d.create(&id, &head)?,
        }
        apply_all(d, &id, &ops)
    })?;
    match (&parent, &after) {
        (None, Some(after)) => order::put(&s.after, &id, Some(after.as_deref()))?,
        _ => {
            order::sync(&s.after)?;
        }
    }
    Ok(result(&id, &s, added))
}

/// 페이지의 자리. 맨 위끼리 옮기는 것은 문서가 바뀌지 않는다
pub fn place(key: &Key, args: &Value) -> Out {
    let id = text(args, "page")?.to_string();
    let parent = match args.get("parent") {
        Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.clone()),
        _ => {
            return Err(fail(
                "parent 에 부모 페이지 id 나 맨 위면 null 을 적어 주세요",
            ));
        }
    };
    let after = place_arg(args, "after")?;
    let now = pending::current()?;
    if now.page(&id).is_none() {
        return Err(missing(&id));
    }
    if parent.is_none() {
        order::put(&now, &id, after.as_ref().map(|a| a.as_deref()))?;
        if now.roots().contains(&id.as_str()) {
            let told = Notice {
                page: id.clone(),
                blocks: vec![],
                rev: now.page_rev(&id),
                tree: true,
            };
            socket::notify(None, &[told]);
            return Ok(json!({ "page": id, "changed": [], "commit": null }));
        }
    }
    let s = write(key, "pages_move", |d| {
        d.move_page(&id, parent.as_deref(), after.as_ref().map(|a| a.as_deref()))
    })?;
    Ok(result(&id, &s, vec![]))
}

/// 페이지 하나와 그 아래 페이지와 표. 합쳐 열 개까지만 지운다
pub fn delete(key: &Key, args: &Value) -> Out {
    let id = text(args, "page")?.to_string();
    if pending::current()?.page(&id).is_none() {
        return Err(missing(&id));
    }
    let s = write(key, "pages_delete", |d| {
        let n = d.deleting(&id);
        if n > MAX_DELETIONS {
            return Err(Refused::Bad(format!(
                "이 페이지를 지우면 아래 페이지와 표를 합쳐 {n}개가 지워져요. \
                 한 번에 {MAX_DELETIONS}개까지 지울 수 있어서, 아래 페이지를 먼저 나눠 지워 주세요"
            )));
        }
        d.delete(&id)
    })?;
    order::sync(&s.after)?;
    Ok(result(&id, &s, vec![]))
}

/// 쓰기 호출을 남긴다. 화면에는 보이지 않는다. Pensieve 쓰기는 `pages` 에 기억 id 가 들어간다
pub fn log(key: &Key, tool: &str, args: &Value, out: &Out) {
    let (pages, commit, ok, why) = match out {
        Ok(v) => (
            v["changed"].clone(),
            v["commit"].as_str().map(String::from),
            true,
            None,
        ),
        Err(e) => {
            let page = args
                .get("page")
                .or_else(|| args.get("parent"))
                .or_else(|| args.get("id"))
                .and_then(Value::as_str);
            let why = match e {
                Fail::Tool(why, _) => why.chars().take(WHY_MAX).collect(),
                Fail::Internal(_) => "내부 오류".to_string(),
            };
            (
                json!(page.into_iter().collect::<Vec<_>>()),
                None,
                false,
                Some(why),
            )
        }
    };
    let c = db::conn();
    let saved = db::run(
        &c,
        "INSERT INTO mcp_log (key_id, user_id, tool, pages, commit_id, ok, why) VALUES (?, ?, ?, ?, ?, ?, ?)",
        params![key.id, key.user_id, tool, pages.to_string(), commit, i64::from(ok), why],
    )
    .and_then(|_| {
        db::run(
            &c,
            "DELETE FROM mcp_log WHERE at < datetime('now', ?)",
            params![format!("-{LOG_DAYS} days")],
        )
    });
    if let Err(e) = saved {
        tracing::error!("mcp log: {e}");
    }
}
