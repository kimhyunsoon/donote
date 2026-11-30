use serde_json::Value;

use crate::core::app::{AppError, HResult, Reply, Req, Routes, require_auth};
use crate::core::db;
use crate::docs::edit;
use crate::docs::library::Doc;
use crate::docs::paths::{Kind, nfc};
use crate::files;
use crate::manual::{self, Change, Outcome};

fn text(req: &Req, key: &str) -> Option<String> {
    match req.field_opt(key) {
        Some(Value::String(s)) => Some(s),
        _ => None,
    }
}

fn line(v: &Value) -> Option<usize> {
    v.as_u64().and_then(|n| usize::try_from(n).ok())
}

async fn save(
    path: String,
    rev: String,
    change: impl Fn(&Doc) -> Result<Change, &'static str> + Send + 'static,
) -> HResult {
    let out = tokio::task::spawn_blocking(move || manual::apply(&nfc(&path), &rev, change))
        .await
        .map_err(|e| AppError::internal(e.to_string()))?
        .map_err(|e| AppError::internal(e.to_string()))?;
    if let Outcome::Invalid(errors) = &out {
        tracing::warn!("rejected edit: {}", errors.join(" / "));
    }
    Ok(Reply::json(out.status(), out.body()))
}

/// 마크다운 할 일 줄 `{path, rev, line, checked}`
async fn checkbox(req: Req) -> HResult {
    let (Some(path), Some(rev), Some(line), Some(Value::Bool(checked))) = (
        text(&req, "path"),
        text(&req, "rev"),
        req.field_opt("line").as_ref().and_then(line),
        req.field_opt("checked"),
    ) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    save(path, rev, move |d| {
        if d.kind != Kind::Markdown {
            return Err("not_editable");
        }
        let text = edit::checkbox(&d.text, line, checked).ok_or("not_editable")?;
        Ok(Change {
            text,
            message: format!("{}: 할 일 체크", d.title),
        })
    })
    .await
}

/// 표의 칸 `{path, rev, rowId, key, value}`, 일정 `{path, rev, eventId, key, value}`. value 가 null 이면 비운다
async fn cell(req: Req) -> HResult {
    let (row, event) = (text(&req, "rowId"), text(&req, "eventId"));
    let (kind, id) = match (row, event) {
        (Some(id), None) => (Kind::Table, id),
        (None, Some(id)) => (Kind::Cal, id),
        _ => return Ok(Reply::error(400, "invalid_request")),
    };
    let (Some(path), Some(rev), Some(key), Some(value)) = (
        text(&req, "path"),
        text(&req, "rev"),
        text(&req, "key"),
        req.field_opt("value"),
    ) else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    save(path, rev, move |d| {
        let data = d.data.as_ref().filter(|_| d.kind == kind);
        let data = data.ok_or("not_editable")?;
        let text = edit::cell(kind, data, &id, &key, &value)?;
        let label = data["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|c| c["key"] == key.as_str())
            .and_then(|c| c["label"].as_str())
            .unwrap_or(if key == "done" { "끝" } else { "상태" });
        Ok(Change {
            text,
            message: format!("{}: {label} 바꿈", d.title),
        })
    })
    .await
}

/// 마크다운에 파일 붙이기 `{path, rev, line, files}`. line 이 null 이면 문서 끝
async fn attach(req: Req) -> HResult {
    let ids: Option<Vec<String>> = req.field_opt("files").and_then(|v| {
        v.as_array()?
            .iter()
            .map(|i| i.as_str().map(String::from))
            .collect()
    });
    let at = match req.field_opt("line") {
        None | Some(Value::Null) => Some(None),
        Some(v) => line(&v).map(Some),
    };
    let (Some(path), Some(rev), Some(ids), Some(at)) =
        (text(&req, "path"), text(&req, "rev"), ids, at)
    else {
        return Ok(Reply::error(400, "invalid_request"));
    };
    let mut links = vec![];
    for id in &ids {
        let Some(f) = files::find(id)? else {
            return Ok(Reply::error(400, "no_file"));
        };
        let image = files::is_image(db::text(&f, "mime").unwrap_or(""));
        links.push(edit::file_link(
            id,
            db::text(&f, "name").unwrap_or(""),
            image,
        ));
    }
    save(path, rev, move |d| {
        if d.kind != Kind::Markdown {
            return Err("not_editable");
        }
        let text = edit::attach(&d.text, at, &links).ok_or("invalid_place")?;
        Ok(Change {
            text,
            message: format!("{}: 파일 붙임", d.title),
        })
    })
    .await
}

pub fn register(r: &mut Routes) {
    let auth = Some(require_auth as fn(&Req) -> Option<Reply>);
    r.add("POST", "/api/edit", "/checkbox", auth, checkbox);
    r.add("POST", "/api/edit", "/cell", auth, cell);
    r.add("POST", "/api/edit", "/attach", auth, attach);
}
