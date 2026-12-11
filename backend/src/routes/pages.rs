use serde_json::{Map, Value, json};

use crate::blocking::blocking;
use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::{dates, db};
use crate::docs::check::random_id;
use crate::docs::edit::{self, Draft, Refused};
use crate::docs::library::View;
use crate::docs::notice::Notice;
use crate::docs::paths::Kind;
use crate::edits::{self, Outcome, Save};
use crate::users;
use crate::{files, order, pending, socket, store, visits};

/// 한 번에 보낼 수 있는 연산
const MAX_OPS: usize = 200;

fn internal(e: impl std::fmt::Display) -> AppError {
    AppError::internal(e.to_string())
}

async fn tree(_req: Req) -> HResult {
    let body = blocking(|| -> Result<Value, Error> {
        let now = pending::current()?;
        Ok(now.tree(&order::sync(&now)?))
    })
    .await
    .map_err(internal)?;
    Ok(Reply::ok(body))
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
pub(crate) fn with_names(mut v: View) -> Result<Value, Error> {
    let mut found = files::find_all(&v.files)?;
    let mut list = Map::new();
    for id in &v.files {
        if let Some(mut f) = found.remove(id) {
            f.shift_remove("id");
            list.insert(id.clone(), Value::Object(f));
        }
    }
    v.page["files"] = Value::Object(list);
    let mut found = users::names(&db::conn(), &v.users)?;
    let mut names = Map::new();
    for id in &v.users {
        if let Some(name) = found.remove(id) {
            names.insert(id.to_string(), name.into());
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

/// all=1 이면 개수를 자르지 않고 찾은 페이지의 id 만 준다
async fn search(req: Req) -> HResult {
    let q = req.query_str("q").unwrap_or("").to_string();
    let all = req.query_str("all") == Some("1");
    let body = blocking(move || {
        let now = pending::current()?;
        let names = crate::files::names()?;
        Ok(if all {
            json!({ "ids": now.matching(&q, &names) })
        } else {
            json!({ "results": now.search(&q, &names) })
        })
    })
    .await
    .map_err(internal)?;
    Ok(Reply::ok(body))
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
        let how = if commit { Save::Commit } else { Save::Pending };
        let out = edits::apply(&how, tab.as_deref(), user, change)?;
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

/// 새 페이지 `{id?, title, icon, parent?}`. 부모를 적으면 그 페이지의 맨 끝에, 아니면 맨 위의 맨 끝에 놓는다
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
    let parent = match m.get("parent") {
        None | Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.clone()),
        Some(_) => return Ok(Reply::error(400, "invalid_request")),
    };
    let new = id.clone();
    let mut res = save(&req, id.clone(), false, move |d| match &parent {
        Some(up) => d.create_in(&new, up, &m),
        None => d.create(&new, &m),
    })
    .await?;
    if res.status == 200 {
        blocking(|| order::sync(&*pending::current()?))
            .await
            .map_err(internal)?;
        res = Reply::json(201, json!({ "id": id }));
    }
    Ok(res)
}

/// 페이지의 자리 `{parent, after?}`. parent 가 null 이면 맨 위다.
/// after 는 같은 부모 아래의 페이지이고 null 이면 맨 앞, 적지 않으면 맨 끝이다
async fn place(req: Req) -> HResult {
    let id = req.param("id").to_string();
    let Some(Value::Object(m)) = req.body() else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let parent = match m.get("parent") {
        Some(Value::Null) => None,
        Some(Value::String(p)) => Some(p.clone()),
        _ => return Ok(Reply::error(400, "invalid_request")),
    };
    let after = match m.get("after") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(Value::String(a)) => Some(Some(a.clone())),
        Some(_) => return Ok(Reply::error(400, "invalid_request")),
    };
    let tab = req.header("x-tab").and_then(socket::tab_id);
    // 맨 위끼리 옮기는 것은 문서가 바뀌지 않는다
    let only_order = {
        let (id, parent, after) = (id.clone(), parent.clone(), after.clone());
        blocking(move || -> Result<Option<bool>, Error> {
            let now = pending::current()?;
            if now.page(&id).is_none() {
                return Ok(None);
            }
            let root = now.roots().contains(&id.as_str());
            if parent.is_none() {
                let after = after.as_ref().map(|a| a.as_deref());
                order::put(&now, &id, after)?;
            }
            Ok(Some(root && parent.is_none()))
        })
        .await
        .map_err(internal)?
    };
    match only_order {
        None => return Ok(Reply::error(404, "not_found")),
        Some(true) => {
            let rev = blocking({
                let id = id.clone();
                move || -> Result<Option<String>, Error> { Ok(pending::current()?.page_rev(&id)) }
            })
            .await
            .map_err(internal)?;
            let told = Notice {
                page: id,
                blocks: vec![],
                rev,
                tree: true,
            };
            socket::notify(tab.as_deref(), &[told]);
            return Ok(Reply::ok(json!({ "ok": true })));
        }
        Some(false) => {}
    }
    save(&req, id.clone(), true, move |d| {
        let after = after.as_ref().map(|a| a.as_deref());
        d.move_page(&id, parent.as_deref(), after)
    })
    .await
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

/// 최근에 연 페이지
async fn recent(req: Req) -> HResult {
    let Some(user) = req.user_id() else {
        return Ok(Reply::error(401, "unauthorized"));
    };
    let list = blocking(move || visits::recent(user, &*pending::current()?))
        .await
        .map_err(internal)?;
    Ok(Reply::ok(json!({ "pages": list })))
}

/// 페이지를 열었다 `{page}`
async fn visit(req: Req) -> HResult {
    let Some(user) = req.user_id() else {
        return Ok(Reply::error(401, "unauthorized"));
    };
    let Some(page) = req
        .field_opt("page")
        .and_then(|v| v.as_str().map(String::from))
    else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let found = blocking(move || -> Result<bool, Error> {
        if pending::current()?.page(&page).is_none() {
            return Ok(false);
        }
        visits::visit(user, &page)?;
        Ok(true)
    })
    .await
    .map_err(internal)?;
    if !found {
        return Ok(Reply::error(404, "not_found"));
    }
    Ok(Reply::ok(json!({ "ok": true })))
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
    r.add("POST", "", "/api/pages/:id/place", auth, place);
    r.add("GET", "", "/api/visits", auth, recent);
    r.add("POST", "", "/api/visits", auth, visit);
    r.add("GET", "", "/api/home", auth, home);
    r.add("GET", "", "/api/search", auth, search);
}
