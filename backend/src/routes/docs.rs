use std::collections::HashMap;
use std::sync::Arc;

use serde_json::{Value, json};

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::db;
use crate::docs::library::Snapshot;
use crate::docs::paths::nfc;
use crate::docs::values::{has_time, is_date};
use crate::{params, store};

async fn snapshot() -> Result<Arc<Snapshot>, AppError> {
    tokio::task::spawn_blocking(|| store::repo().snapshot())
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
        .map_err(|e| AppError::internal(e.to_string()))
}

/// 문서 트리와 현재 커밋. 아직 커밋이 없으면 커밋은 null 이고 트리는 비어 있다
async fn tree(_req: Req) -> HResult {
    Ok(Reply::ok(snapshot().await?.tree()))
}

async fn doc(req: Req) -> HResult {
    let Some(path) = req.query_str("path").map(nfc) else {
        return Ok(Reply::error(400, "path_required"));
    };
    let s = snapshot().await?;
    let Some(d) = s.docs.get(&path) else {
        return Ok(Reply::error(404, "not_found"));
    };
    let mut files: HashMap<&str, Value> = HashMap::new();
    {
        let c = db::conn();
        for id in &d.files {
            if let Some(f) = db::get(
                &c,
                "SELECT name, mime, size FROM files WHERE id = ?",
                params![id.clone()],
            )? {
                files.insert(id, Value::Object(f));
            }
        }
    }
    match s.doc(&path, &|id| files.get(id).cloned()) {
        Some(v) => Ok(Reply::ok(v)),
        None => Ok(Reply::error(404, "not_found")),
    }
}

async fn search(req: Req) -> HResult {
    let q = req.query_str("q").unwrap_or("").to_string();
    let s = snapshot().await?;
    Ok(Reply::ok(json!({ "results": s.search(&q) })))
}

async fn events(req: Req) -> HResult {
    let day = |k: &str| {
        req.query_str(k)
            .filter(|d| is_date(d) && !has_time(d))
            .map(String::from)
    };
    let (Some(from), Some(to)) = (day("from"), day("to")) else {
        return Ok(Reply::error(400, "invalid_range"));
    };
    let s = snapshot().await?;
    Ok(Reply::ok(json!({ "events": s.events(&from, &to) })))
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("GET", "", "/api/tree", auth, tree);
    r.add("GET", "", "/api/docs", auth, doc);
    r.add("GET", "", "/api/search", auth, search);
    r.add("GET", "", "/api/events", auth, events);
}
