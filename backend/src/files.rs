//! 올린 파일. 내용은 데이터 폴더의 files/<id>, 이름과 종류는 DB 에 있다
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::PathBuf;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value};

use crate::config::CONFIG;
use crate::core::db::{self, DbError, Row};
use crate::docs::library::Snapshot;
use crate::docs::paths::nfc;
use crate::{image_size, params, pending, store};

pub const MAX_SIZE: usize = 20 * 1024 * 1024;
/// 어느 문서도 가리키지 않는 파일을 두는 날 수
pub const KEEP_DAYS: i64 = 7;
/// 안 쓰는 파일을 살피는 사이
const SWEEP: std::time::Duration = std::time::Duration::from_secs(3600);
const MAX_NAME: usize = 150;
/// AI 에게 보일 글 파일의 크기
const MAX_TEXT: i64 = 5 * 1024 * 1024;
pub const UNKNOWN: &str = "application/octet-stream";
/// 화면에 주는 것
const SHOWN: &str = "id, name, mime, size, width, height";

// RFC 5987 의 attr-char
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub fn dir() -> PathBuf {
    PathBuf::from(&CONFIG.data_dir).join("files")
}

/// 종류는 내용의 앞부분으로 정한다
pub fn sniff(b: &[u8]) -> &'static str {
    if b.starts_with(&[0xff, 0xd8, 0xff]) {
        "image/jpeg"
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        "image/png"
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        "image/gif"
    } else if b.len() >= 12 && b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        "image/webp"
    } else if b.starts_with(b"%PDF-") {
        "application/pdf"
    } else {
        UNKNOWN
    }
}

pub fn is_image(mime: &str) -> bool {
    matches!(
        mime,
        "image/jpeg" | "image/png" | "image/gif" | "image/webp"
    )
}

/// 화면에서 여는 종류. 나머지는 항상 내려받는다
pub fn opens_inline(mime: &str) -> bool {
    is_image(mime) || mime == "application/pdf"
}

/// AI 에게 내용을 보일 수 있는 파일이면 그 확장자. 이미지, PDF, 글 파일이다
pub fn readable(f: &Row) -> Option<String> {
    let text = |k: &str| db::text(f, k).unwrap_or("");
    match text("mime") {
        "image/jpeg" => return Some("jpg".into()),
        "image/png" => return Some("png".into()),
        "image/gif" => return Some("gif".into()),
        "image/webp" => return Some("webp".into()),
        "application/pdf" => return Some("pdf".into()),
        _ => {}
    }
    if db::int(f, "size").is_none_or(|n| n > MAX_TEXT) {
        return None;
    }
    let data = std::fs::read(dir().join(text("id"))).ok()?;
    let body = std::str::from_utf8(&data).ok()?;
    if body
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}'))
    {
        return None;
    }
    let ext = text("name")
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .filter(|e| (1..=8).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_alphanumeric()));
    Some(ext.unwrap_or_else(|| "txt".into()))
}

/// 올린 이름에서 폴더와 보이지 않는 글자를 뺀다
pub fn clean_name(raw: &str) -> String {
    // 브라우저는 이름의 큰따옴표를 %22 로 바꿔 보낸다
    let raw = nfc(raw).replace("%22", "\"");
    let base = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let invisible = |c: char| {
        c.is_control()
            || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' | '\u{feff}')
    };
    let name: String = base.chars().filter(|c| !invisible(*c)).collect();
    let name = name.trim();
    if name.is_empty() {
        return "파일".into();
    }
    let length = name.chars().count();
    if length <= MAX_NAME {
        return name.into();
    }
    // 길면 확장자를 남기고 자른다
    let ext = name
        .rfind('.')
        .map(|i| &name[i..])
        .filter(|e| e.chars().count() <= 16)
        .unwrap_or("");
    let keep = MAX_NAME - ext.chars().count();
    name.chars().take(keep).collect::<String>() + ext
}

/// `save` 는 여는 종류라도 내려받게 한다
pub fn disposition(name: &str, mime: &str, save: bool) -> String {
    let how = if opens_inline(mime) && !save {
        "inline"
    } else {
        "attachment"
    };
    format!(
        "{how}; filename*=UTF-8''{}",
        utf8_percent_encode(name, PLAIN)
    )
}

pub fn new_id() -> String {
    const CHARS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut b = [0u8; 12];
    rand::fill(&mut b[..]);
    b.iter()
        .map(|b| CHARS[(*b % 32) as usize] as char)
        .collect()
}

/// 가로와 세로를 모르는 이미지를 모두 잰다
pub fn measure_all() -> db::Result<()> {
    let sql = "SELECT id FROM files WHERE width IS NULL AND mime LIKE 'image/%'";
    let rows = db::all(&db::conn(), sql, &[])?;
    for id in rows.iter().filter_map(|r| db::text(r, "id")) {
        let Ok(data) = std::fs::read(dir().join(id)) else {
            continue;
        };
        if let Some((w, h)) = image_size::of(&data) {
            let sql = "UPDATE files SET width = ?, height = ? WHERE id = ?";
            db::run(
                &db::conn(),
                sql,
                params![i64::from(w), i64::from(h), id.to_string()],
            )?;
        }
    }
    Ok(())
}

pub fn ids() -> db::Result<HashSet<String>> {
    let rows = db::all(&db::conn(), "SELECT id FROM files", &[])?;
    Ok(rows
        .iter()
        .filter_map(|r| db::text(r, "id").map(String::from))
        .collect())
}

/// 파일 id 와 이름. 검색에 쓴다
pub fn names() -> db::Result<std::collections::HashMap<String, String>> {
    let rows = db::all(&db::conn(), "SELECT id, name FROM files", &[])?;
    Ok(rows
        .iter()
        .filter_map(|r| {
            Some((
                db::text(r, "id")?.to_string(),
                db::text(r, "name")?.to_string(),
            ))
        })
        .collect())
}

/// 나중에 올린 것부터
pub fn all() -> db::Result<Vec<Row>> {
    let sql = format!("SELECT {SHOWN} FROM files ORDER BY created_at DESC, rowid DESC");
    db::all(&db::conn(), &sql, &[])
}

pub fn find(id: &str) -> db::Result<Option<Row>> {
    db::get(
        &db::conn(),
        &format!("SELECT {SHOWN} FROM files WHERE id = ?"),
        params![id],
    )
}

/// 여러 파일을 한 번에. 없는 것은 빠진다
pub fn find_all(ids: &BTreeSet<String>) -> db::Result<HashMap<String, Row>> {
    let list = serde_json::to_string(ids).map_err(|e| DbError::msg(e.to_string()))?;
    let sql = format!("SELECT {SHOWN} FROM files WHERE id IN (SELECT value FROM json_each(?))");
    let rows = db::all(&db::conn(), &sql, params![list])?;
    Ok(rows
        .into_iter()
        .filter_map(|r| Some((db::text(&r, "id")?.to_string(), r)))
        .collect())
}

fn current() -> db::Result<std::sync::Arc<Snapshot>> {
    pending::current().map_err(|e| DbError::msg(e.to_string()))
}

/// 지금 문서가 가리키지 않는 파일. 나중에 올린 것이 먼저다
pub fn unused() -> db::Result<Vec<Map<String, Value>>> {
    let s = current()?;
    Ok(all()?
        .into_iter()
        .filter(|r| !s.uses_file(db::text(r, "id").unwrap_or("")))
        .collect())
}

pub enum Removed {
    Done,
    Missing,
    InUse,
}

/// 문서가 가리키는 파일을 지우면 그 뒤의 모든 저장이 검사에 걸리므로 거부한다
pub fn remove(id: &str) -> db::Result<Removed> {
    let _guard = store::write_lock();
    if find(id)?.is_none() {
        return Ok(Removed::Missing);
    }
    if current()?.uses_file(id) {
        return Ok(Removed::InUse);
    }
    drop_file(id)?;
    Ok(Removed::Done)
}

fn drop_file(id: &str) -> db::Result<()> {
    db::run(&db::conn(), "DELETE FROM files WHERE id = ?", params![id])?;
    if let Err(e) = std::fs::remove_file(dir().join(id)) {
        tracing::warn!("remove file {id}: {e}");
    }
    Ok(())
}

/// 안 쓰게 된 때를 적고, 그 뒤로 KEEP_DAYS 가 지나도록 다시 쓰이지 않은 파일을 지운다.
/// now 는 UTC 의 'YYYY-MM-DD HH:MM:SS'. 지운 수를 준다
pub fn sweep(now: &str) -> db::Result<usize> {
    let _guard = store::write_lock();
    let s = current()?;
    let rows = db::all(&db::conn(), "SELECT id, unused_at FROM files", &[])?;
    let mut gone = 0;
    for r in &rows {
        let Some(id) = db::text(r, "id") else {
            continue;
        };
        let since = db::text(r, "unused_at");
        if s.uses_file(id) {
            if since.is_some() {
                let sql = "UPDATE files SET unused_at = NULL WHERE id = ?";
                db::run(&db::conn(), sql, params![id])?;
            }
            continue;
        }
        let Some(since) = since else {
            let sql = "UPDATE files SET unused_at = ? WHERE id = ?";
            db::run(&db::conn(), sql, params![now, id])?;
            continue;
        };
        let sql = "SELECT 1 AS n WHERE ? <= datetime(?, ?)";
        let days = format!("-{KEEP_DAYS} days");
        if db::get(&db::conn(), sql, params![since, now, days])?.is_some() {
            drop_file(id)?;
            gone += 1;
        }
    }
    Ok(gone)
}

/// 저장한 문서가 다시 가리키는 파일은 안 쓰게 된 때를 지운다. 살피는 사이에 다시 썼다가 뺀 파일도 날을 새로 센다
pub fn reused(s: &Snapshot) -> db::Result<()> {
    let rows = db::all(
        &db::conn(),
        "SELECT id FROM files WHERE unused_at IS NOT NULL",
        &[],
    )?;
    for id in rows.iter().filter_map(|r| db::text(r, "id")) {
        if s.uses_file(id) {
            let sql = "UPDATE files SET unused_at = NULL WHERE id = ?";
            db::run(&db::conn(), sql, params![id])?;
        }
    }
    Ok(())
}

/// 켜 있는 동안 안 쓰는 파일을 살핀다
pub fn start() {
    tokio::spawn(async {
        loop {
            let now = chrono::Utc::now().format("%Y-%m-%d %H:%M:%S").to_string();
            match tokio::task::spawn_blocking(move || sweep(&now)).await {
                Ok(Ok(0)) => {}
                Ok(Ok(n)) => tracing::info!("removed {n} unused files"),
                Ok(Err(e)) => tracing::error!("files: {e}"),
                Err(e) => tracing::error!("files: {e}"),
            }
            tokio::time::sleep(SWEEP).await;
        }
    });
}
