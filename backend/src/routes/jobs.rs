use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::config::CONFIG;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::dates;
use crate::core::db::{self, Row};
use crate::docs::library::{Snapshot, rev_of};
use crate::docs::page::kind_of;
use crate::docs::paths::Kind;
use crate::docs::{changes, content, id_of};
use crate::jobs::apply::{self, Reverted};
use crate::jobs::run::{self, blocking};
use crate::jobs::table::{Created, New, Removed};
use crate::jobs::worker::{self, Cancelled};
use crate::jobs::{agent, prompt, table};
use crate::{files, pending, store};

/// 한 번에 주는 지난 요청
const SHOWN: i64 = 30;

type Error = Box<dyn std::error::Error + Send + Sync>;

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

/// 화면이 이름을 보여 줄 것
#[derive(Default)]
struct Used {
    files: BTreeSet<String>,
    users: BTreeSet<i64>,
    pages: BTreeSet<String>,
}

impl Used {
    fn of(c: &[Value]) -> Used {
        let mut out = Used::default();
        for p in c {
            let text = |k: &str| p.get(k).and_then(Value::as_str).map(String::from);
            out.files.extend(text("file"));
            out.pages.extend(text("page"));
            out.users.extend(p.get("user").and_then(Value::as_i64));
        }
        out
    }

    fn names(&self, now: &Snapshot) -> db::Result<Value> {
        let (mut list, mut users, mut pages) = (Map::new(), Map::new(), Map::new());
        for id in &self.files {
            if let Some(mut f) = files::find(id)? {
                f.shift_remove("id");
                list.insert(id.clone(), Value::Object(f));
            }
        }
        for id in &self.users {
            if let Some(u) = crate::users::name(&db::conn(), *id)? {
                users.insert(id.to_string(), u.into());
            }
        }
        for id in self.pages.iter().filter(|id| now.page(id).is_some()) {
            pages.insert(id.clone(), now.named(id));
        }
        Ok(json!({ "files": list, "users": users, "pages": pages }))
    }
}

/// DB 의 시각을 한국 시각으로
fn moment(v: Option<&Value>) -> Value {
    let text = v.and_then(Value::as_str).unwrap_or("");
    match chrono::NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M:%S") {
        Ok(t) => {
            let t = t.and_utc().with_timezone(&dates::TZ);
            json!(t.format("%Y-%m-%dT%H:%M").to_string())
        }
        Err(_) => Value::Null,
    }
}

fn view(r: &Row, now: &Snapshot) -> db::Result<Value> {
    let c = table::pieces(r);
    let refs = db::text(r, "refs").and_then(|s| serde_json::from_str::<Vec<Value>>(s).ok());
    // 끝나기 전의 답변은 아직 하지 않은 일을 말한다
    let active = matches!(db::text(r, "status"), Some("queued" | "running"));
    let note = match db::text(r, "status") {
        Some("running") => table::note(db::int(r, "id").unwrap_or(0))?,
        _ => None,
    };
    let page = db::text(r, "page").filter(|p| now.page(p).is_some());
    let shown: Vec<Value> = refs
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .filter(|id| !active && now.page(id).is_some())
        .map(|id| now.named(id))
        .collect();
    let mut v = json!({
        "id": r["id"],
        "threadId": r["thread_id"],
        "prompt": r["prompt"],
        "c": c,
        "names": Used::of(&c).names(now)?,
        "page": page.map(|p| now.named(p)),
        "block": r["block"],
        "status": r["status"],
        "note": note,
        "reply": if active { Value::Null } else { r["reply"].clone() },
        "refs": shown,
        "changed": !r["commit"].is_null(),
        "kept": r["kept"],
        "error": r["error"],
        "at": moment(r.get("created_at")),
    });
    // 모든 페이지의 요청과 페이지가 지워진 요청을 가린다
    v["everywhere"] = json!(r["page"].is_null());
    Ok(v)
}

fn id_of_job(req: &Req) -> i64 {
    req.param("id").parse().unwrap_or(0)
}

fn load(id: i64, spots: bool) -> Result<Option<Value>, Error> {
    let Some(r) = table::row(id)? else {
        return Ok(None);
    };
    let mut v = view(&r, &*pending::current()?)?;
    if let Some(commit) = db::text(&r, "commit").filter(|_| spots) {
        let (before, after) = around(commit)?;
        v["spots"] = json!(changes::spots(&before, &after));
    }
    Ok(Some(v))
}

/// 커밋하기 전과 뒤의 문서. 뒤가 지금 커밋이면 들고 있는 것을 쓰고,
/// 앞은 뒤에서 그 커밋이 바꾼 문서만 앞 커밋의 것으로 바꿔 만든다
fn around(commit: &str) -> Result<(Snapshot, Arc<Snapshot>), Error> {
    let repo = store::repo();
    let now = repo.snapshot().map_err(|e| e.to_string())?;
    let after = if now.commit.as_deref() == Some(commit) {
        now
    } else {
        Arc::new(repo.snapshot_at(commit).map_err(|e| e.to_string())?)
    };
    let Some(parent) = repo.parent(commit).map_err(|e| e.to_string())? else {
        return Ok((Snapshot::new(None, Default::default()), after));
    };
    let paths = repo
        .touched(Some(&parent), commit)
        .map_err(|e| e.to_string())?;
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut old = if paths.is_empty() {
        Default::default()
    } else {
        repo.read_some(&parent, &paths).map_err(|e| e.to_string())?
    };
    let before = after.with(paths.iter().map(|p| {
        let text = old
            .remove(*p)
            .flatten()
            .and_then(|b| String::from_utf8(b).ok());
        (p.to_string(), text)
    }));
    Ok((before, after))
}

async fn job_reply(status: u16, id: i64) -> HResult {
    let found = blocking(move || load(id, status == 200));
    match found.await.map_err(internal)? {
        Some(v) => Ok(Reply::json(status, json!({ "job": v }))),
        None => Ok(Reply::error(404, "not_found")),
    }
}

enum Asked {
    Job(i64, Vec<String>),
    No(u16, &'static str),
}

/// 요청 하나를 줄에 세운다. 내용을 볼 수 없는 첨부의 이름을 함께 준다
fn ask(
    user: Option<i64>,
    c: &[Value],
    page: Option<&str>,
    block: Option<&str>,
    thread: Option<i64>,
) -> Result<Asked, Error> {
    let now = pending::current()?;
    let name = |id: &str| {
        let row = files::find(id).ok().flatten();
        row.and_then(|f| db::text(&f, "name").map(String::from))
    };
    let names = crate::notices::spots::Names::load()?;
    let text = prompt::shown(
        c,
        &|id| now.page(id).map(|p| p.title.clone()),
        &name,
        &|id| names.user(id).to_string(),
    );
    let text = text.trim();
    if text.is_empty() {
        return Ok(Asked::No(400, "prompt_required"));
    }
    if text.chars().count() > table::MAX_PROMPT {
        return Ok(Asked::No(413, "prompt_too_long"));
    }
    let new = New {
        user,
        prompt: text,
        c,
        page,
        block,
        thread,
    };
    let id = match table::create(&new)? {
        Created::Job(id) => id,
        Created::NoThread => return Ok(Asked::No(404, "not_found")),
        Created::Busy => return Ok(Asked::No(409, "busy")),
    };
    worker::wake();
    let unread = run::attached(c)?
        .into_iter()
        .filter(|(_, a)| a.is_none())
        .filter_map(|(id, _)| name(&id))
        .collect();
    Ok(Asked::Job(id, unread))
}

/// `{page?, block?, rev?}` 는 그 블럭의 글, `{page?, c, thread?}` 는 AI 창의 글
fn create_from(user: Option<i64>, m: &Map<String, Value>) -> Result<Asked, Error> {
    let text = |k: &str| m.get(k).and_then(Value::as_str);
    let now = pending::current()?;
    let page = text("page");
    if let Some(p) = page
        && (!Kind::Page.is_id(p) || now.page(p).is_none())
    {
        return Ok(Asked::No(409, "no_page"));
    }
    if let Some(id) = text("block") {
        let found = page
            .and_then(|p| now.page(p))
            .and_then(|p| p.blocks.iter().find(|b| id_of(b) == Some(id)));
        // 화면이 보던 글이 아니면 보내지 않는다
        let Some(b) =
            found.filter(|b| kind_of(b) == "text" && Some(rev_of(b).as_str()) == text("rev"))
        else {
            return Ok(Asked::No(409, "changed"));
        };
        return ask(user, content::list(b, "c"), page, Some(id), None);
    }
    let thread = match m.get("thread") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_i64() {
            Some(id) => Some(id),
            None => return Ok(Asked::No(400, "invalid_request")),
        },
    };
    let (mut refs, mut errors) = (vec![], vec![]);
    let c = content::pieces(m.get("c"), true, "", &mut refs, &mut errors);
    if !errors.is_empty() {
        return Ok(Asked::No(400, "invalid_request"));
    }
    let known = store::known()?;
    let gone = refs.iter().any(|r| match &r.target {
        content::Target::File(id) => !known.files.contains(id),
        content::Target::User(id) => !known.users.contains(id),
        content::Target::Page(id) => now.page(id).is_none(),
        _ => false,
    });
    if gone {
        return Ok(Asked::No(409, "gone"));
    }
    ask(user, &c, page, None, thread)
}

async fn asked(out: Asked) -> HResult {
    match out {
        Asked::No(status, code) => Ok(Reply::error(status, code)),
        Asked::Job(id, unread) => {
            let found = blocking(move || load(id, false)).await.map_err(internal)?;
            Ok(Reply::json(201, json!({ "job": found, "unread": unread })))
        }
    }
}

async fn create(req: Req) -> HResult {
    let Some(Value::Object(m)) = req.body() else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let user = req.user_id();
    let out = blocking(move || create_from(user, &m)).await;
    asked(out.map_err(internal)?).await
}

/// `?active=1` 은 끝나지 않은 것, `?page=` 는 그 페이지의 지난 요청, `?before=` 는 그보다 앞의 것
async fn list(req: Req) -> HResult {
    let active = req.query_str("active").is_some();
    let page = req.query_str("page").map(String::from);
    let before = req.query_str("before").and_then(|n| n.parse().ok());
    let body = blocking(move || {
        let now = pending::current()?;
        let mut rows = if active {
            table::active()?
        } else {
            table::list(page.as_deref(), before, SHOWN + 1)?
        };
        let more = !active && rows.len() as i64 > SHOWN;
        if more {
            rows.pop();
        }
        let jobs = rows.iter().map(|r| view(r, &now));
        Ok(json!({ "jobs": jobs.collect::<db::Result<Vec<_>>>()?, "more": more }))
    });
    Ok(Reply::ok(body.await.map_err(internal)?))
}

async fn job(req: Req) -> HResult {
    job_reply(200, id_of_job(&req)).await
}

async fn cancel(req: Req) -> HResult {
    let id = id_of_job(&req);
    if table::get(id)?.is_none() {
        return Ok(Reply::error(404, "not_found"));
    }
    match worker::cancel(id)? {
        Cancelled::Done => job_reply(200, id).await,
        Cancelled::TooLate => Ok(Reply::error(409, "too_late")),
    }
}

/// 같은 요청을 같은 대화에 다시 세운다. 요청 글이 문서에 없으면 글만 다시 보낸다
async fn retry(req: Req) -> HResult {
    let Some(j) = table::get(id_of_job(&req))? else {
        return Ok(Reply::error(404, "not_found"));
    };
    if !matches!(j.status.as_str(), "conflict" | "failed" | "cancelled") {
        return Ok(Reply::error(409, "not_retryable"));
    }
    let user = req.user_id();
    let out = blocking(move || {
        let now = pending::current()?;
        let page = j.page.as_deref();
        if page.is_some_and(|p| now.page(p).is_none()) {
            return Ok(Asked::No(409, "no_page"));
        }
        let same = |id: &&str| {
            let page = page.and_then(|p| now.page(p));
            let found = page.and_then(|p| p.blocks.get(p.position(id)?));
            found.is_some_and(|b| content::list(b, "c") == j.c)
        };
        let block = j.block.as_deref().filter(same);
        ask(user, &j.c, page, block, Some(j.thread_id))
    });
    asked(out.await.map_err(internal)?).await
}

async fn revert(req: Req) -> HResult {
    let id = id_of_job(&req);
    let done = blocking(move || apply::revert(id))
        .await
        .map_err(internal)?;
    match done {
        Reverted::Done => job_reply(200, id).await,
        Reverted::Nothing => Ok(Reply::error(409, "nothing_to_revert")),
        Reverted::Later => Ok(Reply::error(409, "changed_later")),
        Reverted::FileGone => Ok(Reply::error(409, "file_gone")),
        Reverted::Mismatch => Ok(Reply::error(409, "mismatch")),
        Reverted::Busy => Ok(Reply::error(503, "busy")),
    }
}

/// 끝난 요청의 기록만 지운다. 문서에 넣은 결과는 남는다
async fn remove(req: Req) -> HResult {
    let id = id_of_job(&req);
    let done = blocking(move || Ok(table::remove(id)?));
    Ok(match done.await.map_err(internal)? {
        Removed::Done => Reply::ok(json!({ "ok": true })),
        Removed::Missing => Reply::error(404, "not_found"),
        Removed::Active => Reply::error(409, "active"),
    })
}

async fn diff(req: Req) -> HResult {
    let Some(commit) = table::get(id_of_job(&req))?.and_then(|j| j.commit) else {
        return Ok(Reply::error(404, "not_found"));
    };
    let body = blocking(move || {
        let (before, after) = around(&commit)?;
        let found = changes::between(&before, &after);
        let used = Used {
            files: found.files,
            users: found.users,
            pages: found.pages,
        };
        let names = used.names(&after)?;
        Ok(json!({ "docs": found.docs, "names": names }))
    });
    Ok(Reply::ok(body.await.map_err(internal)?))
}

async fn claude(_req: Req) -> HResult {
    if CONFIG.agent_token.is_none() {
        return Ok(Reply::ok(json!({ "state": "off" })));
    }
    let lost = agent::login_lost()?;
    let state = match agent::logged_in().await {
        Ok(true) if !lost => "ready",
        Ok(_) => "login",
        Err(e) => {
            tracing::warn!("agent: {e}");
            "unreachable"
        }
    };
    Ok(Reply::ok(json!({ "state": state })))
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("POST", "", "/api/jobs", auth, create);
    r.add("GET", "", "/api/jobs", auth, list);
    r.add("GET", "", "/api/jobs/:id", auth, job);
    r.add("POST", "", "/api/jobs/:id/cancel", auth, cancel);
    r.add("POST", "", "/api/jobs/:id/retry", auth, retry);
    r.add("POST", "", "/api/jobs/:id/revert", auth, revert);
    r.add("DELETE", "", "/api/jobs/:id", auth, remove);
    r.add("GET", "", "/api/jobs/:id/diff", auth, diff);
    r.add("GET", "", "/api/claude", auth, claude);
}
