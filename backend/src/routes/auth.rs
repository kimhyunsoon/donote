use serde_json::{Value, json};

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::{db, password, session};
use crate::params;
use crate::users::{self, Refused};

/// `const { username, password } = req.body` - body 가 undefined/null 이면 TypeError
pub fn destructure(req: &Req, first: &str) -> Result<(Option<Value>, Option<Value>), AppError> {
    match req.body() {
        None => Err(AppError::type_error(format!(
            "Cannot destructure property '{first}' of 'req.body' as it is undefined."
        ))),
        Some(Value::Null) => Err(AppError::type_error(format!(
            "Cannot destructure property '{first}' of 'req.body' as it is null."
        ))),
        Some(Value::Object(m)) => Ok((m.get("username").cloned(), m.get("password").cloned())),
        Some(_) => Ok((None, None)),
    }
}

async fn login(req: Req) -> HResult {
    let (username, password) = destructure(&req, "username")?;
    let addr = req.client_ip().unwrap_or_default();
    let Some(_turn) = password::wait_turn(&addr).await else {
        return Ok(Reply::error(429, "too_many_attempts"));
    };
    let user = {
        let c = db::conn();
        db::get(
            &c,
            "SELECT id, username, name, emoji, password_hash FROM users WHERE username = ?",
            &db::js_arg(username.as_ref()),
        )?
    };
    // 없는 아이디도 같은 검사를 거친다
    let ok = match (&user, password) {
        (_, Some(Value::String(pw))) if !pw.is_empty() => match &user {
            Some(u) => {
                let hash = db::text(u, "password_hash").unwrap_or("").to_string();
                password::verify(hash, pw).await
            }
            None => password::verify_absent(pw).await,
        },
        _ => false,
    };
    let Some(user) = user.filter(|_| ok) else {
        password::failed(&addr);
        return Ok(Reply::error(401, "invalid_credentials"));
    };
    password::succeeded(&addr);
    let renewed = req.with_session(|s| s.as_mut().map(|s| (s.user_id().is_some(), s.regenerate())));
    if let Some((signed_in, old)) = renewed {
        tokio::task::spawn_blocking(move || session::forget(&old))
            .await
            .map_err(|e| AppError::internal(e.to_string()))??;
        if signed_in {
            crate::socket::sessions_changed();
        }
    }
    req.with_session(|s| {
        if let Some(s) = s {
            s.set("userId", user["id"].clone());
        }
    });
    Ok(Reply::ok(
        json!({ "id": user["id"], "username": user["username"], "name": user["name"], "emoji": user["emoji"] }),
    ))
}

async fn logout(req: Req) -> HResult {
    let s = req.with_session(|s| s.take());
    if let Some(s) = s {
        session::destroy(&s)?;
        crate::socket::sessions_changed();
    }
    Ok(Reply::ok(json!({ "ok": true })))
}

async fn me(req: Req) -> HResult {
    let c = db::conn();
    match db::get(
        &c,
        "SELECT id, username, name, emoji FROM users WHERE id = ?",
        params![req.user_id()],
    )? {
        Some(u) => Ok(Reply::ok(Value::Object(u))),
        None => Ok(Reply::error(401, "unauthorized")),
    }
}

async fn rename(req: Req) -> HResult {
    let Some(Value::String(raw)) = req.field_opt("name") else {
        return Ok(Reply::error(400, "invalid_name"));
    };
    let id = req.user_id().unwrap_or(0);
    match users::rename(id, &raw)? {
        Ok(name) => {
            crate::socket::users();
            Ok(Reply::ok(json!({ "name": name })))
        }
        Err(Refused::Invalid) => Ok(Reply::error(400, "invalid_name")),
        Err(Refused::Taken) => Ok(Reply::error(409, "name_taken")),
    }
}

/// `{"emoji": 이름}` 으로 바꾸고 `{"emoji": null}` 로 없앤다
async fn set_emoji(req: Req) -> HResult {
    let emoji = match req.field_opt("emoji") {
        Some(Value::String(s)) => Some(s),
        Some(Value::Null) => None,
        _ => return Ok(Reply::error(400, "invalid_emoji")),
    };
    let id = req.user_id().unwrap_or(0);
    if !users::set_emoji(id, emoji.as_deref())? {
        return Ok(Reply::error(400, "invalid_emoji"));
    }
    crate::socket::users();
    Ok(Reply::ok(json!({ "emoji": emoji })))
}

pub fn register(r: &mut Routes) {
    let p = "/api/auth";
    r.add("POST", p, "/login", None, login);
    r.add("POST", p, "/logout", Some(require_auth), logout);
    r.add("GET", p, "/me", Some(require_auth), me);
    r.add("POST", p, "/name", Some(require_auth), rename);
    r.add("POST", p, "/emoji", Some(require_auth), set_emoji);
}
