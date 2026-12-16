//! 로그인 없이 주소로 읽는 페이지
use std::collections::HashSet;

use serde_json::{Map, Value, json};

use crate::blocking::blocking;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::docs::paths;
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

fn state_of(share: Option<shares::Share>) -> Value {
    match share {
        Some(s) => json!({ "token": s.token, "deep": s.deep }),
        None => json!({ "token": null, "deep": false }),
    }
}

/// 이 페이지의 공유 주소. 꺼져 있으면 token 이 null
async fn state(req: Req) -> HResult {
    let id = req.param("id").to_string();
    let share = blocking(move || Ok(shares::of(&id)?))
        .await
        .map_err(internal)?;
    Ok(Reply::ok(state_of(share)))
}

/// `{on?, deep?}`. 켤 때마다 새 주소다. deep 만 바꾸면 주소는 그대로다
async fn set(req: Req) -> HResult {
    let flag = |k: &str| match req.field_opt(k) {
        None => Ok(None),
        Some(v) => v.as_bool().map(Some).ok_or(()),
    };
    let (Ok(on), Ok(deep)) = (flag("on"), flag("deep")) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    if on.is_none() && deep.is_none() {
        return Ok(Reply::error(400, "invalid_request"));
    }
    let id = req.param("id").to_string();
    let found = blocking(move || -> Result<Option<Option<shares::Share>>, Error> {
        if pending::current()?.page(&id).is_none() {
            return Ok(None);
        }
        match on {
            Some(true) => {
                shares::start(&id)?;
            }
            Some(false) => shares::stop(&id)?,
            None => {}
        }
        if let (Some(deep), true) = (deep, on != Some(false)) {
            shares::set_deep(&id, deep)?;
        }
        Ok(Some(shares::of(&id)?))
    })
    .await
    .map_err(internal)?;
    Ok(match found {
        Some(share) => Reply::ok(state_of(share)),
        None => Reply::error(404, "not_found"),
    })
}

/// 공유한 페이지나, deep 일 때 그 하위 페이지와 그 페이지들이 참조하는 페이지. 그 페이지가 가리키는 파일도 준다.
/// 없어진 페이지의 주소는 지운다
fn shared(token: &str, id: Option<&str>) -> Result<Option<(Value, Vec<String>)>, Error> {
    let Some(share) = shares::find(token)? else {
        return Ok(None);
    };
    let now = pending::current()?;
    let root = share.page.as_str();
    if !now.docs.contains_key(&paths::page(root)) {
        shares::stop(root)?;
        return Ok(None);
    }
    let target = id.unwrap_or(root);
    let open = if share.deep {
        now.shared_from(root)
    } else {
        HashSet::new()
    };
    if target != root && !open.contains(target) {
        return Ok(None);
    }
    let Some(v) = now.view(target) else {
        return Ok(None);
    };
    let files: Vec<String> = v.files.iter().cloned().collect();
    let full = with_names(v)?;
    let mut out = public(&full);
    if share.deep {
        // 빵 부스러기는 공유한 페이지부터, 링크는 열 수 있는 페이지만. 트리 밖에서 참조한 페이지는 공유한 페이지 바로 아래로 보인다
        let path: Vec<Value> = match full["path"].as_array() {
            _ if target == root => vec![],
            Some(list) if now.within(root, target) => list
                .iter()
                .skip_while(|p| p["id"] != root)
                .cloned()
                .collect(),
            _ => vec![now.named(root)],
        };
        out["path"] = Value::Array(path);
        if let Some(pages) = out["pages"].as_object_mut() {
            pages.retain(|pid, _| open.contains(pid));
            for p in pages.values_mut() {
                p["open"] = json!(true);
            }
        }
    }
    Ok(Some((out, files)))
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

fn page_reply(found: Option<(Value, Vec<String>)>) -> Reply {
    match found {
        Some((page, _)) => Reply::ok(page)
            .header("cache-control", "no-store")
            .header("x-robots-tag", "noindex"),
        None => missing(),
    }
}

async fn read(req: Req) -> HResult {
    let token = req.param("token").to_string();
    let found = blocking(move || shared(&token, None))
        .await
        .map_err(internal)?;
    Ok(page_reply(found))
}

/// 공유한 페이지의 하위 페이지
async fn read_inner(req: Req) -> HResult {
    let token = req.param("token").to_string();
    let id = req.param("page").to_string();
    let found = blocking(move || shared(&token, Some(&id)))
        .await
        .map_err(internal)?;
    Ok(page_reply(found))
}

/// 그 페이지가 지금 가리키는 파일만
async fn file(req: Req) -> HResult {
    let token = req.param("token").to_string();
    let page = Some(req.param("page"))
        .filter(|p| !p.is_empty())
        .map(String::from);
    let id = req.param("id").to_string();
    let found = blocking(move || shared(&token, page.as_deref()))
        .await
        .map_err(internal)?;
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
    r.add("GET", "", "/api/share/:token/pages/:page", None, read_inner);
    r.add(
        "GET",
        "",
        "/api/share/:token/pages/:page/files/:id",
        None,
        file,
    );
}
