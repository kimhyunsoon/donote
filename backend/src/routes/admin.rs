//! Pensieve 화면의 관리. 관리자인지는 요청마다 `admin::act` 가 확인한다
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::admin::{self, Error};
use crate::blocking::blocking;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::{db, password};
use crate::{socket, users};

async fn run(
    req: &Req,
    f: impl FnOnce(&Connection, i64) -> admin::Result<Value> + Send + 'static,
) -> HResult {
    let by = req.user_id().unwrap_or(0);
    let got = blocking(move || {
        Ok(match admin::act(&db::conn(), by, |c| f(c, by)) {
            Ok(v) => Reply::ok(v),
            Err(Error::Db(e)) => return Err(e.to_string().into()),
            Err(Error::No(status, code, more)) => {
                let mut body = json!({ "error": code });
                if let (Some(b), Value::Object(more)) = (body.as_object_mut(), more) {
                    b.extend(more);
                }
                Reply::json(status, body)
            }
        })
    })
    .await;
    got.map_err(|e| AppError::internal(e.to_string()))
}

/// 바꾸고, 바뀌었으면 열린 화면이 이름과 권한을 다시 읽게 한다
async fn change(
    req: &Req,
    f: impl FnOnce(&Connection, i64) -> admin::Result<Value> + Send + 'static,
) -> HResult {
    let reply = run(req, f).await?;
    if reply.status == 200 {
        socket::users();
    }
    Ok(reply)
}

fn done(_: ()) -> Value {
    json!({ "ok": true })
}

fn invalid() -> HResult {
    Ok(Reply::error(400, "invalid_request"))
}

fn flag(req: &Req, k: &str) -> Option<bool> {
    req.field_opt(k).and_then(|v| v.as_bool())
}

fn sure(req: &Req) -> bool {
    flag(req, "sure").unwrap_or(false)
}

fn text(req: &Req, k: &str) -> String {
    match req.field_opt(k) {
        Some(Value::String(s)) => s,
        _ => String::new(),
    }
}

fn account(req: &Req) -> i64 {
    req.param("id").parse().unwrap_or(0)
}

/// 새 비밀번호의 해시. 관리자가 아니거나 쓸 수 없는 비밀번호면 거절을 준다
async fn new_hash(req: &Req) -> Result<Result<String, Reply>, AppError> {
    let allowed = run(req, |_, _| Ok(Value::Null)).await?;
    if allowed.status != 200 {
        return Ok(Err(allowed));
    }
    let plain = text(req, "password");
    if !users::password_fits(&plain) {
        return Ok(Err(Reply::error(400, "invalid_password")));
    }
    Ok(Ok(password::hash(plain).await))
}

async fn accounts(req: Req) -> HResult {
    run(&req, |c, _| admin::accounts(c)).await
}

async fn create_account(req: Req) -> HResult {
    let hash = match new_hash(&req).await? {
        Ok(h) => h,
        Err(no) => return Ok(no),
    };
    let (username, name) = (text(&req, "username"), text(&req, "name"));
    change(&req, move |c, by| {
        admin::create_account(c, by, &username, &name, &hash)
    })
    .await
}

async fn reset_password(req: Req) -> HResult {
    let hash = match new_hash(&req).await? {
        Ok(h) => h,
        Err(no) => return Ok(no),
    };
    let user = account(&req);
    let reply = run(&req, move |c, by| {
        admin::reset_password(c, by, user, &hash).map(done)
    })
    .await?;
    if reply.status == 200 {
        socket::sessions_changed();
    }
    Ok(reply)
}

async fn remove_account(req: Req) -> HResult {
    let (user, sure) = (account(&req), sure(&req));
    change(&req, move |c, by| {
        admin::remove_account(c, by, user, sure).map(done)
    })
    .await
}

async fn restore_account(req: Req) -> HResult {
    let user = account(&req);
    change(&req, move |c, by| {
        admin::restore_account(c, by, user).map(done)
    })
    .await
}

async fn set_team(req: Req) -> HResult {
    let team = match req.field_opt("team") {
        Some(Value::String(t)) => Some(t),
        Some(Value::Null) => None,
        _ => return invalid(),
    };
    let (user, sure) = (account(&req), sure(&req));
    change(&req, move |c, by| {
        admin::set_team(c, by, user, team.as_deref(), sure).map(done)
    })
    .await
}

async fn set_owner(req: Req) -> HResult {
    let Some(on) = flag(&req, "owner") else {
        return invalid();
    };
    let (user, sure) = (account(&req), sure(&req));
    change(&req, move |c, by| {
        admin::set_owner(c, by, user, on, sure).map(done)
    })
    .await
}

async fn set_admin(req: Req) -> HResult {
    let Some(on) = flag(&req, "admin") else {
        return invalid();
    };
    let user = account(&req);
    change(&req, move |c, by| {
        admin::set_admin(c, by, user, on).map(done)
    })
    .await
}

async fn teams(req: Req) -> HResult {
    run(&req, |c, _| admin::teams(c)).await
}

async fn create_team(req: Req) -> HResult {
    let name = text(&req, "name");
    change(&req, move |c, by| admin::create_team(c, by, &name)).await
}

async fn rename_team(req: Req) -> HResult {
    let (id, name) = (req.param("id").to_string(), text(&req, "name"));
    change(&req, move |c, by| admin::rename_team(c, by, &id, &name)).await
}

async fn rename_company(req: Req) -> HResult {
    let name = text(&req, "name");
    change(&req, move |c, by| admin::rename_company(c, by, &name)).await
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as _);
    let at = "/api/admin";
    r.add("GET", at, "/accounts", auth, accounts);
    r.add("POST", at, "/accounts", auth, create_account);
    r.add("POST", at, "/accounts/:id/password", auth, reset_password);
    r.add("POST", at, "/accounts/:id/remove", auth, remove_account);
    r.add("POST", at, "/accounts/:id/restore", auth, restore_account);
    r.add("POST", at, "/accounts/:id/team", auth, set_team);
    r.add("POST", at, "/accounts/:id/owner", auth, set_owner);
    r.add("POST", at, "/accounts/:id/admin", auth, set_admin);
    r.add("GET", at, "/teams", auth, teams);
    r.add("POST", at, "/teams", auth, create_team);
    r.add("POST", at, "/teams/:id", auth, rename_team);
    r.add("POST", at, "/company", auth, rename_company);
}
