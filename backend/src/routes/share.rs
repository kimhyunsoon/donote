//! 로그인 없이 주소로 읽는 페이지
use serde_json::{Map, Value, json};

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::jobs::run::blocking;
use crate::{pending, shares};

use super::files::send;
use super::pages::with_names;

type Error = Box<dyn std::error::Error + Send + Sync>;

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

fn missing() -> Reply {
    Reply::error(404, "not_found").header("cache-control", "no-store")
}

/// 이 페이지의 공유 주소. 꺼져 있으면 null
async fn state(req: Req) -> HResult {
    let id = req.param("id").to_string();
    let token = blocking(move || Ok(shares::token(&id)?))
        .await
        .map_err(internal)?;
    Ok(Reply::ok(json!({ "token": token })))
}

/// `{on}`. 켤 때마다 새 주소다
async fn set(req: Req) -> HResult {
    let Some(on) = req.field_opt("on").and_then(|v| v.as_bool()) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let id = req.param("id").to_string();
    let found = blocking(move || -> Result<Option<Option<String>>, Error> {
        if pending::current()?.page(&id).is_none() {
            return Ok(None);
        }
        if on {
            Ok(Some(Some(shares::start(&id)?)))
        } else {
            shares::stop(&id)?;
            Ok(Some(None))
        }
    })
    .await
    .map_err(internal)?;
    Ok(match found {
        Some(token) => Reply::ok(json!({ "token": token })),
        None => Reply::error(404, "not_found"),
    })
}

/// 공유한 페이지와 그 페이지가 가리키는 파일. 없어진 페이지의 주소는 지운다
fn shared(token: &str) -> Result<Option<(Value, Vec<String>)>, Error> {
    let Some(id) = shares::page(token)? else {
        return Ok(None);
    };
    let Some(v) = pending::current()?.view(&id) else {
        shares::stop(&id)?;
        return Ok(None);
    };
    let files: Vec<String> = v.files.iter().cloned().collect();
    let full = with_names(v)?;
    Ok(Some((public(&full), files)))
}

/// 읽는 데 필요한 것만 옮긴다
fn public(full: &Value) -> Value {
    let pick = |v: &Value, keys: &[&str]| -> Value {
        let mut out = Map::new();
        for k in keys {
            if let Some(x) = v.get(*k) {
                out.insert((*k).into(), x.clone());
            }
        }
        Value::Object(out)
    };
    let blocks: Value = match full.get("blocks") {
        Some(Value::Array(list)) => list
            .iter()
            .map(|b| {
                let mut b = b.clone();
                if let Some(o) = b.as_object_mut() {
                    o.remove("rev");
                }
                b
            })
            .collect(),
        _ => Value::Null,
    };
    let mut tables = Map::new();
    for (id, t) in full["tables"].as_object().into_iter().flatten() {
        tables.insert(
            id.clone(),
            if t.is_null() {
                Value::Null
            } else {
                pick(t, &["cols", "rows"])
            },
        );
    }
    let mut pages = Map::new();
    for (id, p) in full["pages"].as_object().into_iter().flatten() {
        pages.insert(id.clone(), pick(p, &["id", "title", "icon"]));
    }
    json!({
        "title": full["title"],
        "icon": full["icon"],
        "blocks": blocks,
        "tables": tables,
        "pages": pages,
        "files": full["files"],
        "users": full["users"],
    })
}

async fn read(req: Req) -> HResult {
    let token = req.param("token").to_string();
    let found = blocking(move || shared(&token)).await.map_err(internal)?;
    Ok(match found {
        Some((page, _)) => Reply::ok(page)
            .header("cache-control", "no-store")
            .header("x-robots-tag", "noindex"),
        None => missing(),
    })
}

/// 공유한 페이지가 지금 가리키는 파일만
async fn file(req: Req) -> HResult {
    let token = req.param("token").to_string();
    let id = req.param("id").to_string();
    let found = blocking(move || shared(&token)).await.map_err(internal)?;
    match found {
        Some((_, files)) if files.contains(&id) => {
            Ok(send(&req, &id).await?.header("x-robots-tag", "noindex"))
        }
        _ => Ok(missing()),
    }
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("GET", "", "/api/pages/:id/share", auth, state);
    r.add("POST", "", "/api/pages/:id/share", auth, set);
    r.add("GET", "", "/api/share/:token", None, read);
    r.add("GET", "", "/api/share/:token/files/:id", None, file);
}
