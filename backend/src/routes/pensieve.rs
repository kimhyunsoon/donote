//! 화면에서 Pensieve 를 열람한다. 세션 주인의 기억만 보이고 쓰기는 없다
use serde_json::{Value, json};

use crate::blocking::blocking;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::db;
use crate::pensieve::store::{self, Error};
use crate::pensieve::{KINDS, today};

fn user(req: &Req) -> i64 {
    req.user_id().unwrap_or(0)
}

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

/// 연결 하나로 부른다. 화면의 인자는 미리 걸러 보내므로 `Bad` 는 없는 것으로 본다
async fn run(
    f: impl FnOnce(&rusqlite::Connection) -> store::Result<Option<Value>> + Send + 'static,
) -> HResult {
    let got = blocking(move || {
        Ok(match f(&db::conn()) {
            Ok(v) => Ok(v),
            Err(Error::Db(e)) => Err(e.to_string()),
            Err(Error::Bad(_) | Error::Changed(..)) => Ok(None),
        })
    })
    .await
    .map_err(internal)?
    .map_err(internal)?;
    Ok(match got {
        Some(v) => Reply::ok(v),
        None => Reply::error(404, "not_found"),
    })
}

/// `?q=낱말&kind=종류`. `due=1` 이면 기한 지난 것만, `retired=1` 이면 내린 것과 대체된 것만
async fn list(req: Req) -> HResult {
    let user = user(&req);
    let query = req.query_str("q").unwrap_or("").to_string();
    let kind = match req.query_str("kind").filter(|k| !k.is_empty()) {
        None => None,
        Some(k) if KINDS.contains(&k) => Some(k.to_string()),
        Some(_) => return Ok(Reply::error(400, "invalid_kind")),
    };
    let which = if req.query_str("due") == Some("1") {
        "overdue"
    } else if req.query_str("retired") == Some("1") {
        "retired"
    } else {
        "current"
    };
    run(move |c| store::screen_list(c, user, &query, kind.as_deref(), which, today()).map(Some))
        .await
}

async fn one(req: Req) -> HResult {
    let user = user(&req);
    let id = req.param("id").to_string();
    run(move |c| store::screen_entry(c, user, &id, today())).await
}

async fn history(req: Req) -> HResult {
    let user = user(&req);
    let id = req.param("id").to_string();
    run(move |c| Ok(store::screen_history(c, user, &id)?.map(|list| json!({ "history": list }))))
        .await
}

async fn at(req: Req) -> HResult {
    let user = user(&req);
    let id = req.param("id").to_string();
    let Ok(rev) = req.param("rev").parse::<i64>() else {
        return Ok(Reply::error(404, "not_found"));
    };
    run(move |c| store::screen_at(c, user, &id, rev, today())).await
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as _);
    r.add("GET", "", "/api/pensieve", auth, list);
    r.add("GET", "/api/pensieve", "/:id", auth, one);
    r.add("GET", "/api/pensieve", "/:id/history", auth, history);
    r.add("GET", "/api/pensieve", "/:id/history/:rev", auth, at);
}
