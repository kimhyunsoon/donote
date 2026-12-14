use serde_json::json;

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::db;
use crate::core::multipart::{self, Limits};
use crate::core::static_files::{self, Served};
use crate::files::{self, Removed};

const LIMITS: Limits = Limits {
    file_size: files::MAX_SIZE,
    files: Some(1),
};

/// 파일 하나 (multipart, 필드명 file)
async fn upload(req: Req) -> HResult {
    let parts = multipart::parts(&req, &LIMITS, true).await?;
    let Some(part) = parts
        .into_iter()
        .find(|p| p.is_file() && p.fieldname == "file")
    else {
        return Ok(Reply::error(400, "file_required"));
    };
    if part.too_large {
        return Ok(Reply::error(413, "file_too_large"));
    }
    if part.data.is_empty() {
        return Ok(Reply::error(400, "file_empty"));
    }
    let name = part.filename.unwrap_or_default();
    let data = part.data;
    let saved = blocking(move || files::save(&name, &data)).await?;
    Ok(Reply::json(201, saved))
}

async fn file(req: Req) -> HResult {
    let id = req.param("id").to_string();
    send(&req, &id).await
}

/// 파일 하나를 내준다. 이미지와 PDF 만 브라우저에서 열린다
pub async fn send(req: &Req, id: &str) -> HResult {
    let Some(f) = files::find(id)? else {
        return Ok(Reply::error(404, "not_found"));
    };
    let get = |k: &str| db::text(&f, k).unwrap_or("").to_string();
    let (id, name, mime) = (get("id"), get("name"), get("mime"));
    let save = req.query("save").is_some();
    let disposition = files::disposition(&name, &mime, save);
    let Served::File(mut reply) =
        static_files::serve(req, &files::dir(), &id, "private, no-cache").await
    else {
        return Ok(Reply::error(404, "not_found"));
    };
    if reply.content_type.is_some() {
        let shown = if files::opens_inline(&mime) {
            mime.as_str()
        } else {
            files::UNKNOWN
        };
        reply.content_type = Some(shown.into());
    }
    Ok(reply
        .header("x-content-type-options", "nosniff")
        .header("content-security-policy", "sandbox")
        .header("content-disposition", &disposition))
}

/// 올린 파일 모두
async fn list(_req: Req) -> HResult {
    let list = blocking(files::all).await?;
    Ok(Reply::ok(json!({ "files": list })))
}

async fn unused(_req: Req) -> HResult {
    let list = blocking(files::unused).await?;
    Ok(Reply::ok(json!({ "files": list })))
}

async fn remove(req: Req) -> HResult {
    let id = req.param("id").to_string();
    Ok(match blocking(move || files::remove(&id)).await? {
        Removed::Done => Reply::ok(json!({ "ok": true })),
        Removed::Missing => Reply::error(404, "not_found"),
        Removed::InUse => Reply::error(409, "in_use"),
    })
}

async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> db::Result<T> + Send + 'static,
) -> Result<T, AppError> {
    Ok(tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| AppError::internal(e.to_string()))??)
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("GET", "", "/api/files", auth, list);
    r.add("POST", "", "/api/files", auth, upload);
    r.add("GET", "", "/api/files/unused", auth, unused);
    r.add("GET", "", "/api/files/:id", auth, file);
    r.add("DELETE", "", "/api/files/:id", auth, remove);
}
