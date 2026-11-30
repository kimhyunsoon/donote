use std::collections::BTreeSet;

use serde_json::{Map, Value, json};

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::db::{self, Row};
use crate::docs::paths::nfc;
use crate::docs::target::Target;
use crate::docs::{changes, markdown};
use crate::jobs::apply::{self, Reverted};
use crate::jobs::run::blocking;
use crate::jobs::worker::{self, Cancelled};
use crate::jobs::{agent, table};
use crate::{files, store};

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

/// 화면이 이름을 보여 줄 파일
fn names(ids: &BTreeSet<String>) -> db::Result<Map<String, Value>> {
    let mut out = Map::new();
    for id in ids {
        if let Some(mut f) = files::find(id)? {
            f.shift_remove("id");
            out.insert(id.clone(), Value::Object(f));
        }
    }
    Ok(out)
}

fn view(r: &Row) -> db::Result<Value> {
    let reply = db::text(r, "reply").unwrap_or("");
    let used = markdown::links(reply)
        .into_iter()
        .filter_map(|l| match l.target {
            Target::File(id) => Some(id),
            _ => None,
        })
        .collect();
    let refs = db::text(r, "refs").and_then(|s| serde_json::from_str::<Value>(s).ok());
    // 끝나기 전의 답변은 아직 하지 않은 일을 말한다
    let ended = !matches!(db::text(r, "status"), Some("queued" | "running"));
    Ok(json!({
        "id": r["id"],
        "threadId": r["thread_id"],
        "prompt": r["prompt"],
        "scopePath": r["scope_path"],
        "status": r["status"],
        "reply": if ended { r["reply"].clone() } else { Value::Null },
        "refs": refs.filter(|v| ended && v.is_array()).unwrap_or(json!([])),
        "files": names(&used)?,
        "changed": !r["commit"].is_null(),
        "error": r["error"],
    }))
}

fn id_of(req: &Req) -> i64 {
    req.param("id").parse().unwrap_or(0)
}

fn job_reply(status: u16, id: i64) -> HResult {
    match table::row(id)? {
        Some(r) => Ok(Reply::json(status, json!({ "job": view(&r)? }))),
        None => Ok(Reply::error(404, "not_found")),
    }
}

/// `{prompt, threadId?, scopePath?}`
async fn create(req: Req) -> HResult {
    let text = |k: &str| match req.field_opt(k) {
        Some(Value::String(s)) => Some(s),
        _ => None,
    };
    let prompt = text("prompt").unwrap_or_default();
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return Ok(Reply::error(400, "prompt_required"));
    }
    if prompt.chars().count() > table::MAX_PROMPT {
        return Ok(Reply::error(413, "prompt_too_long"));
    }
    let thread = match req.field_opt("threadId") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_i64() {
            Some(id) => Some(id),
            None => return Ok(Reply::error(400, "invalid_request")),
        },
    };
    let scope = text("scopePath").map(|p| nfc(&p));
    if let Some(p) = scope.clone() {
        let known = blocking(move || {
            let s = store::repo().snapshot().map_err(|e| e.to_string())?;
            Ok(s.docs.contains_key(&p))
        })
        .await
        .map_err(internal)?;
        if !known {
            return Ok(Reply::error(409, "no_document"));
        }
    }
    let Some(id) = table::create(prompt, thread, scope.as_deref())? else {
        return Ok(Reply::error(404, "not_found"));
    };
    worker::wake();
    job_reply(201, id)
}

async fn job(req: Req) -> HResult {
    let after = req.query_str("after").and_then(|n| n.parse().ok());
    // 끝난 것을 본 화면이 마지막 문구를 놓치지 않게 상태를 먼저 읽는다
    let Some(r) = table::row(id_of(&req))? else {
        return Ok(Reply::error(404, "not_found"));
    };
    let job = view(&r)?;
    let events = table::events(id_of(&req), after.unwrap_or(0))?;
    Ok(Reply::ok(json!({ "job": job, "events": events })))
}

async fn cancel(req: Req) -> HResult {
    let id = id_of(&req);
    if table::get(id)?.is_none() {
        return Ok(Reply::error(404, "not_found"));
    }
    match worker::cancel(id)? {
        Cancelled::Done => job_reply(200, id),
        Cancelled::TooLate => Ok(Reply::error(409, "too_late")),
    }
}

/// 같은 요청을 같은 대화에 다시 세운다
async fn retry(req: Req) -> HResult {
    let Some(j) = table::get(id_of(&req))? else {
        return Ok(Reply::error(404, "not_found"));
    };
    if !matches!(j.status.as_str(), "conflict" | "failed" | "cancelled") {
        return Ok(Reply::error(409, "not_retryable"));
    }
    let scope = j.scope_path.as_deref();
    let Some(id) = table::create(&j.prompt, Some(j.thread_id), scope)? else {
        return Ok(Reply::error(404, "not_found"));
    };
    worker::wake();
    job_reply(201, id)
}

async fn revert(req: Req) -> HResult {
    let id = id_of(&req);
    let done = blocking(move || apply::revert(id))
        .await
        .map_err(internal)?;
    match done {
        Reverted::Done => job_reply(200, id),
        Reverted::Nothing => Ok(Reply::error(409, "nothing_to_revert")),
        Reverted::Later => Ok(Reply::error(409, "changed_later")),
        Reverted::FileGone => Ok(Reply::error(409, "file_gone")),
        Reverted::Mismatch => Ok(Reply::error(409, "mismatch")),
        Reverted::Busy => Ok(Reply::error(503, "busy")),
    }
}

async fn diff(req: Req) -> HResult {
    let Some(commit) = table::get(id_of(&req))?.and_then(|j| j.commit) else {
        return Ok(Reply::error(404, "not_found"));
    };
    let found = blocking(move || {
        let repo = store::repo();
        let after = repo.snapshot_at(&commit).map_err(|e| e.to_string())?;
        let parent = repo.parent(&commit).map_err(|e| e.to_string())?;
        let before = match parent {
            Some(p) => repo.snapshot_at(&p).map_err(|e| e.to_string())?,
            None => crate::docs::library::Snapshot::new(None, Default::default()),
        };
        Ok(changes::between(&before, &after))
    })
    .await
    .map_err(internal)?;
    Ok(Reply::ok(
        json!({ "docs": found.docs, "files": names(&found.files)? }),
    ))
}

async fn threads(_req: Req) -> HResult {
    Ok(Reply::ok(json!({ "threads": table::threads()? })))
}

async fn thread(req: Req) -> HResult {
    let id = id_of(&req);
    let Some(t) = table::thread_row(id)? else {
        return Ok(Reply::error(404, "not_found"));
    };
    let mut jobs = vec![];
    for r in table::rows(id)? {
        let mut v = view(&r)?;
        // 도는 것은 지금까지의 문구도 함께 준다
        if matches!(db::text(&r, "status"), Some("queued" | "running")) {
            v["events"] = json!(table::events(db::int(&r, "id").unwrap_or(0), 0)?);
        }
        jobs.push(v);
    }
    Ok(Reply::ok(json!({ "thread": t, "jobs": jobs })))
}

async fn claude(_req: Req) -> HResult {
    let state = match agent::logged_in().await {
        Ok(true) => "ready",
        Ok(false) => "login",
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
    r.add("GET", "", "/api/jobs/:id", auth, job);
    r.add("POST", "", "/api/jobs/:id/cancel", auth, cancel);
    r.add("POST", "", "/api/jobs/:id/retry", auth, retry);
    r.add("POST", "", "/api/jobs/:id/revert", auth, revert);
    r.add("GET", "", "/api/jobs/:id/diff", auth, diff);
    r.add("GET", "", "/api/threads", auth, threads);
    r.add("GET", "", "/api/threads/:id", auth, thread);
    r.add("GET", "", "/api/claude", auth, claude);
}
