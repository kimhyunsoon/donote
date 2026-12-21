use serde_json::{Value, json};

use crate::config::CONFIG;
use crate::core::app::{HResult, Reply, Req, Routes, require_auth};
use crate::core::db;
use crate::notices::{self, push};

fn user(req: &Req) -> i64 {
    req.user_id().unwrap_or(0)
}

fn id_of(req: &Req) -> i64 {
    req.param("id").parse().unwrap_or(0)
}

async fn users(_req: Req) -> HResult {
    let sql = "SELECT id, name, emoji FROM users WHERE left_at IS NULL ORDER BY name";
    let list = db::all(&db::conn(), sql, &[])?;
    Ok(Reply::ok(json!({ "users": list })))
}

async fn list(req: Req) -> HResult {
    let unread = notices::unread(&db::conn(), user(&req))?;
    let list = notices::list(user(&req))?;
    Ok(Reply::ok(json!({ "notices": list, "unread": unread })))
}

async fn one(req: Req) -> HResult {
    match notices::one(user(&req), id_of(&req))? {
        Some(n) => Ok(Reply::ok(json!({ "notice": n }))),
        None => Ok(Reply::error(404, "not_found")),
    }
}

async fn read(req: Req) -> HResult {
    let unread = notices::read(user(&req), Some(id_of(&req)))?;
    Ok(Reply::ok(json!({ "unread": unread })))
}

async fn read_all(req: Req) -> HResult {
    let unread = notices::read(user(&req), None)?;
    Ok(Reply::ok(json!({ "unread": unread })))
}

fn endpoint(req: &Req) -> Option<String> {
    match req.field_opt("endpoint") {
        Some(Value::String(s)) => Some(s),
        _ => None,
    }
}

/// 열린 화면에서 봤다. 그 기기에는 푸시하지 않는다. all 이면 어느 기기에도 하지 않는다
async fn seen(req: Req) -> HResult {
    if req.field_opt("all") == Some(Value::Bool(true)) {
        push::seen_all(user(&req), id_of(&req))?;
        return Ok(Reply::ok(json!({ "ok": true })));
    }
    let Some(e) = endpoint(&req) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    push::seen(user(&req), id_of(&req), &e)?;
    Ok(Reply::ok(json!({ "ok": true })))
}

async fn key(_req: Req) -> HResult {
    let key = CONFIG.vapid.as_ref().map(|v| v.public_key.as_str());
    Ok(Reply::ok(json!({ "key": key })))
}

async fn subscribe(req: Req) -> HResult {
    let found = req.body().as_ref().and_then(push::parse);
    let Some(found) = found.filter(|_| CONFIG.vapid.is_some()) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    push::subscribe(user(&req), &found)?;
    Ok(Reply::json(201, json!({ "ok": true })))
}

async fn unsubscribe(req: Req) -> HResult {
    let Some(e) = endpoint(&req) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    push::unsubscribe(user(&req), &e)?;
    Ok(Reply::ok(json!({ "ok": true })))
}

/// 이 기기가 이 사용자의 것으로 적혀 있는지
async fn check(req: Req) -> HResult {
    let Some(e) = endpoint(&req) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    Ok(Reply::ok(
        json!({ "on": push::subscribed(user(&req), &e)? }),
    ))
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("GET", "", "/api/users", auth, users);
    r.add("GET", "", "/api/notices", auth, list);
    r.add("POST", "", "/api/notices/read", auth, read_all);
    r.add("GET", "", "/api/notices/:id", auth, one);
    r.add("POST", "", "/api/notices/:id/read", auth, read);
    r.add("POST", "", "/api/notices/:id/seen", auth, seen);
    r.add("GET", "", "/api/push", auth, key);
    r.add("POST", "", "/api/push", auth, subscribe);
    r.add("DELETE", "", "/api/push", auth, unsubscribe);
    r.add("POST", "", "/api/push/check", auth, check);
}
