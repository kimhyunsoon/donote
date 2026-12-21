use serde_json::{Value, json};

use crate::config::CONFIG;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::{db, password, session};
use crate::params;
use crate::pensieve::store;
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

/// 읽은 뒤로 비밀번호가 그대로이고 뺀 계정이 아닌지
fn unchanged(c: &rusqlite::Connection, user: &db::Row) -> db::Result<bool> {
    let sql = "SELECT 1 AS n FROM users WHERE id = ? AND password_hash = ? AND left_at IS NULL";
    let args = params![db::int(user, "id"), db::text(user, "password_hash")];
    Ok(db::get(c, sql, args)?.is_some())
}

/// 화면이 아는 나: 프로필과 관리자인지, 전체 계층의 이름(회사 이름)
fn profile(id: i64) -> db::Result<Option<Value>> {
    let c = db::conn();
    let sql = "SELECT id, username, name, emoji FROM users WHERE id = ?";
    let Some(mut row) = db::get(&c, sql, params![id])? else {
        return Ok(None);
    };
    row.insert("admin".into(), json!(store::owns_all(&c, id)?));
    row.insert("company".into(), json!(store::company(&c)?));
    Ok(Some(Value::Object(row)))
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
            "SELECT id, username, name, emoji, password_hash FROM users WHERE username = ? AND left_at IS NULL",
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
    // 확인하는 동안 비밀번호가 바뀌었거나 뺀 계정이면 받지 않는다
    let user = match user.filter(|_| ok) {
        Some(u) if unchanged(&db::conn(), &u)? => Some(u),
        _ => None,
    };
    let Some(user) = user else {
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
    shown(db::int(&user, "id").unwrap_or(0))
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
    shown(req.user_id().unwrap_or(0))
}

fn shown(id: i64) -> HResult {
    Ok(match profile(id)? {
        Some(u) => Reply::ok(u),
        None => Reply::error(401, "unauthorized"),
    })
}

/// `{"current": 지금 비밀번호, "next": 새 비밀번호}`. 이 기기를 뺀 세션은 끝난다
async fn set_password(req: Req) -> HResult {
    let (Some(Value::String(current)), Some(Value::String(next))) =
        (req.field_opt("current"), req.field_opt("next"))
    else {
        return Ok(Reply::error(400, "invalid_password"));
    };
    if !users::password_fits(&next) {
        return Ok(Reply::error(400, "invalid_password"));
    }
    let id = req.user_id().unwrap_or(0);
    let addr = req.client_ip().unwrap_or_default();
    let Some(_turn) = password::wait_turn(&addr).await else {
        return Ok(Reply::error(429, "too_many_attempts"));
    };
    let row = {
        let c = db::conn();
        db::get(
            &c,
            "SELECT id, password_hash FROM users WHERE id = ?",
            params![id],
        )?
    };
    let Some(row) = row else {
        return Ok(Reply::error(401, "unauthorized"));
    };
    let hash = db::text(&row, "password_hash").unwrap_or("").to_string();
    if !password::verify(hash, current).await {
        password::failed(&addr);
        return Ok(Reply::error(403, "wrong_password"));
    }
    password::succeeded(&addr);
    let hash = password::hash(next).await;
    // 이 요청의 세션은 남긴다
    let keep = session::cookie_value(req.header("cookie"))
        .and_then(|v| session::unsign(&v, &CONFIG.session_secret));
    let changed = {
        let c = db::conn();
        db::transaction::<_, db::DbError>(&c, |c| {
            // 확인하는 동안 관리자가 비밀번호를 다시 정했으면 그것을 따른다
            if !unchanged(c, &row)? {
                return Ok(false);
            }
            users::set_password(c, id, &hash, keep.as_deref())?;
            Ok(true)
        })?
    };
    if !changed {
        return Ok(Reply::error(403, "wrong_password"));
    }
    crate::socket::sessions_changed();
    Ok(Reply::ok(json!({ "ok": true })))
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
    r.add("POST", p, "/password", Some(require_auth), set_password);
    r.add("POST", p, "/emoji", Some(require_auth), set_emoji);
}
