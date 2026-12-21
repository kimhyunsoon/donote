//! 화면에서 Pensieve 를 열람한다. 세션 오너의 기억, 전체 기억, 팀 기억(속하지 않은 팀은 읽기만)이 보인다. 기억의 글은 고치지 않고,
//! 자기 기억의 보관, 전체 기억 제안의 승인과 반려(오너), 철회(제안한 계정)만 한다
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

/// `?q=낱말&kind=종류&layer=계층`. 계층이 없으면 내 기억, every 면 속하지 않은 팀까지, 그 밖은 all, personal, 팀 id. `due=1` 이면 기한 지난 것만, `retired=1` 이면 내린 것과 대체된 것만
async fn list(req: Req) -> HResult {
    let user = user(&req);
    let query = req.query_str("q").unwrap_or("").to_string();
    let kind = match req.query_str("kind").filter(|k| !k.is_empty()) {
        None => None,
        Some(k) if KINDS.contains(&k) => Some(k.to_string()),
        Some(_) => return Ok(Reply::error(400, "invalid_kind")),
    };
    let layer = req
        .query_str("layer")
        .filter(|l| !l.is_empty())
        .map(String::from);
    let which = if req.query_str("due") == Some("1") {
        "overdue"
    } else if req.query_str("retired") == Some("1") {
        "retired"
    } else {
        "current"
    };
    run(move |c| {
        store::screen_list(
            c,
            user,
            &query,
            kind.as_deref(),
            layer.as_deref(),
            which,
            today(),
        )
        .map(Some)
    })
    .await
}

async fn graph(req: Req) -> HResult {
    let user = user(&req);
    run(move |c| store::screen_graph(c, user, today()).map(Some)).await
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

/// 이 페이지를 가리키는 기억. 없으면 빈 목록
async fn on_page(req: Req) -> HResult {
    let user = user(&req);
    let page = req.param("pid").to_string();
    run(move |c| {
        store::pointing_to(c, user, &page, today()).map(|list| Some(json!({ "memories": list })))
    })
    .await
}

async fn proposals(req: Req) -> HResult {
    let user = user(&req);
    run(move |c| store::screen_proposals(c, user).map(Some)).await
}

async fn proposal(req: Req) -> HResult {
    let user = user(&req);
    let pid = req.param("pid").to_string();
    run(move |c| store::screen_proposal(c, user, &pid, today())).await
}

/// 제안을 정한다. 끝난 제안이나 권한 밖은 `conflict`, 제안 뒤 기억이 바뀌었으면 `changed`
async fn decide(
    f: impl FnOnce(&rusqlite::Connection) -> store::Result<Value> + Send + 'static,
) -> Result<Result<Value, &'static str>, AppError> {
    blocking(move || {
        Ok(match f(&db::conn()) {
            Ok(v) => Ok(Ok(v)),
            Err(Error::Db(e)) => Err(e.to_string()),
            Err(Error::Changed(..)) => Ok(Err("changed")),
            Err(Error::Bad(_)) => Ok(Err("conflict")),
        })
    })
    .await
    .map_err(internal)?
    .map_err(internal)
}

fn decided(got: Result<Value, &'static str>) -> Reply {
    match got {
        Ok(v) => Reply::ok(v),
        Err(code) => Reply::error(409, code),
    }
}

async fn approve(req: Req) -> HResult {
    let user = user(&req);
    let pid = req.param("pid").to_string();
    let rev = req.field_opt("rev").and_then(|v| v.as_i64());
    let got = decide(move |c| store::approve(c, user, &pid, rev, today())).await?;
    // 오너의 다른 화면이 바뀐 전체 기억을 다시 읽는다
    if let Ok(v) = &got
        && let Some(id) = v["id"].as_str()
    {
        crate::socket::pensieve(user, &[id.to_string()]);
    }
    Ok(decided(got))
}

async fn reject(req: Req) -> HResult {
    let user = user(&req);
    let pid = req.param("pid").to_string();
    // 사유는 적지 않아도 된다
    let note = match req.field_opt("note") {
        Some(Value::String(n)) => Some(n),
        None | Some(Value::Null) => None,
        Some(_) => return Ok(Reply::error(400, "invalid_note")),
    };
    Ok(decided(
        decide(move |c| store::reject(c, user, &pid, note.as_deref())).await?,
    ))
}

async fn withdraw(req: Req) -> HResult {
    let user = user(&req);
    let pid = req.param("pid").to_string();
    Ok(decided(
        decide(move |c| store::withdraw(c, user, &pid)).await?,
    ))
}

/// 이 계정이 오너인 기억을 보관한다. 없으면 `not_found`, 이미 내렸거나 오너가 아니면 `conflict`
async fn retire(req: Req) -> HResult {
    let user = user(&req);
    let id = req.param("id").to_string();
    let got = blocking(move || {
        Ok(
            match store::screen_retire(&db::conn(), user, &id, today()) {
                Ok(v) => Ok(v),
                Err(Error::Db(e)) => Err(e.to_string()),
                Err(Error::Bad(_) | Error::Changed(..)) => Ok(Some(Value::Null)),
            },
        )
    })
    .await
    .map_err(internal)?
    .map_err(internal)?;
    Ok(match got {
        None => Reply::error(404, "not_found"),
        Some(Value::Null) => Reply::error(409, "conflict"),
        Some(v) => {
            if let Some(id) = v["id"].as_str() {
                crate::socket::pensieve(user, &[id.to_string()]);
            }
            Reply::ok(v)
        }
    })
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as _);
    r.add("GET", "", "/api/pensieve", auth, list);
    r.add("GET", "/api/pensieve", "/graph", auth, graph);
    r.add("GET", "/api/pensieve", "/:id", auth, one);
    r.add("GET", "/api/pensieve", "/:id/history", auth, history);
    r.add("GET", "/api/pensieve", "/:id/history/:rev", auth, at);
    r.add("POST", "/api/pensieve", "/:id/retire", auth, retire);
    r.add("GET", "/api/pensieve", "/pages/:pid", auth, on_page);
    r.add("GET", "/api/pensieve", "/proposals", auth, proposals);
    r.add("GET", "/api/pensieve", "/proposals/:pid", auth, proposal);
    r.add(
        "POST",
        "/api/pensieve",
        "/proposals/:pid/approve",
        auth,
        approve,
    );
    r.add(
        "POST",
        "/api/pensieve",
        "/proposals/:pid/reject",
        auth,
        reject,
    );
    r.add(
        "POST",
        "/api/pensieve",
        "/proposals/:pid/withdraw",
        auth,
        withdraw,
    );
}
