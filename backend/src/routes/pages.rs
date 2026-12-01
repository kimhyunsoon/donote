use serde_json::{Map, Value, json};

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::{dates, db};
use crate::docs::check::random_id;
use crate::docs::edit::{self, Draft, Refused};
use crate::docs::library::View;
use crate::docs::paths::Kind;
use crate::edits::{self, Outcome};
use crate::jobs::run::blocking;
use crate::{files, params, pending, socket, store};

/// 한 번에 보낼 수 있는 연산
const MAX_OPS: usize = 200;

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

async fn tree(_req: Req) -> HResult {
    let now = blocking(pending::current).await.map_err(internal)?;
    Ok(Reply::ok(now.tree()))
}

type Error = Box<dyn std::error::Error + Send + Sync>;

/// 한국 시각
fn moment(at: Option<i64>) -> Value {
    at.and_then(|t| chrono::DateTime::from_timestamp(t, 0))
        .map(|t| t.with_timezone(&dates::TZ))
        .map_or(Value::Null, |t| {
            json!(t.format("%Y-%m-%dT%H:%M").to_string())
        })
}

/// 가리키는 파일과 사용자의 이름을 넣는다
fn with_names(mut v: View) -> Result<Value, Error> {
    let mut list = Map::new();
    for id in &v.files {
        if let Some(mut f) = files::find(id)? {
            f.shift_remove("id");
            list.insert(id.clone(), Value::Object(f));
        }
    }
    v.page["files"] = Value::Object(list);
    let mut names = Map::new();
    for id in &v.users {
        let sql = "SELECT username FROM users WHERE id = ?";
        if let Some(u) = db::get(&db::conn(), sql, params![*id])? {
            names.insert(id.to_string(), u["username"].clone());
        }
    }
    v.page["users"] = Value::Object(names);
    Ok(v.page)
}

fn view(id: &str) -> Result<Option<Value>, Error> {
    let now = pending::current()?;
    let Some(mut v) = now.view(id) else {
        return Ok(None);
    };
    v.page["at"] = moment(now.touched(id, &pending::times()?));
    with_names(v).map(Some)
}

/// 홈에서 보는 모든 페이지의 앞부분
async fn home(_req: Req) -> HResult {
    let body = blocking(|| {
        let now = pending::current()?;
        let times = pending::times()?;
        let mut v = now.previews();
        if let Some(pages) = v.page["pages"].as_object_mut() {
            for (id, p) in pages {
                p["at"] = moment(now.touched(id, &times));
            }
        }
        with_names(v)
    })
    .await
    .map_err(internal)?;
    Ok(Reply::ok(body))
}

async fn page(req: Req) -> HResult {
    let id = req.param("id").to_string();
    match blocking(move || view(&id)).await.map_err(internal)? {
        Some(v) => Ok(Reply::ok(v)),
        None => Ok(Reply::error(404, "not_found")),
    }
}

async fn search(req: Req) -> HResult {
    let q = req.query_str("q").unwrap_or("").to_string();
    let now = blocking(pending::current).await.map_err(internal)?;
    Ok(Reply::ok(json!({ "results": now.search(&q) })))
}

/// 저장한 뒤의 페이지로 응답한다
async fn save(
    req: &Req,
    id: String,
    commit: bool,
    change: impl Fn(&mut Draft) -> Result<(), Refused> + Send + 'static,
) -> HResult {
    let tab = req.header("x-tab").and_then(socket::tab_id);
    let user = req.user_id();
    let (out, body) = blocking(move || {
        let out = edits::apply(commit, tab.as_deref(), user, change)?;
        let mut body = out.body();
        if let Outcome::Saved(s) = &out
            && let Some(p) = s.after.page(&id)
        {
            body["rev"] = json!(s.after.page_rev(&id));
            body["head"] = json!(crate::docs::library::head_rev(p));
            body["revs"] = edit::revs(p);
            body["tables"] = edit::table_revs(p, &s.before, &s.after);
        }
        Ok((out, body))
    })
    .await
    .map_err(internal)?;
    match &out {
        Outcome::Invalid(list) => tracing::warn!("rejected edit: {}", list.join(" / ")),
        Outcome::Refused(Refused::Bad(why)) => tracing::warn!("rejected edit: {why}"),
        Outcome::Locked => tracing::warn!("rejected edit: not documents in the repository"),
        _ => {}
    }
    Ok(Reply::json(out.status(), body))
}

/// 맨 위의 새 페이지 `{id?, title, icon}`
async fn create(req: Req) -> HResult {
    let Some(Value::Object(m)) = req.body() else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let id = match m.get("id") {
        None | Some(Value::Null) => random_id('p'),
        Some(v) => match v.as_str().filter(|s| Kind::Page.is_id(s)) {
            Some(s) => s.to_string(),
            None => return Ok(Reply::error(400, "invalid_request")),
        },
    };
    let new = id.clone();
    let mut res = save(&req, id.clone(), false, move |d| d.create(&new, &m)).await?;
    if res.status == 200 {
        res = Reply::json(201, json!({ "id": id }));
    }
    Ok(res)
}

async fn remove(req: Req) -> HResult {
    let id = req.param("id").to_string();
    save(&req, id.clone(), false, move |d| d.delete(&id)).await
}

/// 블럭과 표의 연산 `{ops: [...]}`
async fn ops(req: Req) -> HResult {
    let list = match req.field_opt("ops") {
        Some(Value::Array(a)) if !a.is_empty() && a.len() <= MAX_OPS => a,
        _ => return Ok(Reply::error(400, "invalid_request")),
    };
    let id = req.param("id").to_string();
    let commit = edit::crosses(&list);
    save(&req, id.clone(), commit, move |d| {
        list.iter().try_for_each(|op| d.apply(&id, op))
    })
    .await
}

/// 페이지를 떠났다. 쌓인 편집을 커밋한다
async fn leave(_req: Req) -> HResult {
    blocking(|| pending::flush(&store::write_lock()))
        .await
        .map_err(internal)?;
    Ok(Reply::ok(json!({ "ok": true })))
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("GET", "", "/api/pages", auth, tree);
    r.add("POST", "", "/api/pages", auth, create);
    r.add("GET", "", "/api/pages/:id", auth, page);
    r.add("DELETE", "", "/api/pages/:id", auth, remove);
    r.add("POST", "", "/api/pages/:id/ops", auth, ops);
    r.add("POST", "", "/api/pages/:id/leave", auth, leave);
    r.add("GET", "", "/api/home", auth, home);
    r.add("GET", "", "/api/search", auth, search);
}
