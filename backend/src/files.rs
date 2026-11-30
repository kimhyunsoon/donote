//! 올린 파일. 내용은 데이터 폴더의 files/<id>, 이름과 종류는 DB 에 있다
use std::collections::HashSet;
use std::path::PathBuf;

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, utf8_percent_encode};
use serde_json::{Map, Value};

use crate::config::CONFIG;
use crate::core::db::{self, DbError, Row};
use crate::docs::edit::mentions;
use crate::docs::library::Snapshot;
use crate::docs::paths::nfc;
use crate::{params, store};

pub const MAX_SIZE: usize = 20 * 1024 * 1024;
const MAX_NAME: usize = 150;
pub const UNKNOWN: &str = "application/octet-stream";

// RFC 5987 의 attr-char
const PLAIN: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

pub fn dir() -> PathBuf {
    PathBuf::from(&CONFIG.data_dir).join("files")
}

/// 받은 확장자와 종류를 믿지 않고 내용의 앞부분으로 정한다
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

pub fn disposition(name: &str, mime: &str) -> String {
    let how = if opens_inline(mime) {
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

pub fn ids() -> db::Result<HashSet<String>> {
    let rows = db::all(&db::conn(), "SELECT id FROM files", &[])?;
    Ok(rows
        .iter()
        .filter_map(|r| db::text(r, "id").map(String::from))
        .collect())
}

/// 나중에 올린 것부터
pub fn all() -> db::Result<Vec<Row>> {
    let sql = "SELECT id, name, mime, size FROM files ORDER BY created_at DESC, rowid DESC";
    db::all(&db::conn(), sql, &[])
}

pub fn find(id: &str) -> db::Result<Option<Row>> {
    db::get(
        &db::conn(),
        "SELECT id, name, mime, size FROM files WHERE id = ?",
        params![id],
    )
}

fn used(s: &Snapshot, id: &str) -> bool {
    s.docs.values().any(|d| mentions(&d.text, &d.files, id))
}

fn snapshot() -> db::Result<std::sync::Arc<Snapshot>> {
    store::repo()
        .snapshot()
        .map_err(|e| DbError::msg(e.to_string()))
}

/// 지금 문서가 가리키지 않는 파일. 나중에 올린 것이 먼저다
pub fn unused() -> db::Result<Vec<Map<String, Value>>> {
    let s = snapshot()?;
    Ok(all()?
        .into_iter()
        .filter(|r| !used(&s, db::text(r, "id").unwrap_or("")))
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
    if used(&*snapshot()?, id) {
        return Ok(Removed::InUse);
    }
    db::run(&db::conn(), "DELETE FROM files WHERE id = ?", params![id])?;
    if let Err(e) = std::fs::remove_file(dir().join(id)) {
        tracing::warn!("remove file {id}: {e}");
    }
    Ok(Removed::Done)
}
