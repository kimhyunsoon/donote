//! 로그인 없이 읽는 페이지 주소
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

use crate::core::db;
use crate::core::session::now_ms;
use crate::params;

/// 주소에 들어가는 글자 수
const LEN: usize = 32;

fn new_token() -> String {
    let mut b = [0u8; 24];
    rand::fill(&mut b);
    URL_SAFE_NO_PAD.encode(b)
}

/// 만들 수 있는 모양인지
pub fn valid(token: &str) -> bool {
    token.len() == LEN
        && token
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// 공유 하나
#[derive(Debug, Clone, PartialEq)]
pub struct Share {
    pub page: String,
    pub token: String,
    /// 하위 페이지도 읽는다
    pub deep: bool,
}

fn share_of(row: &db::Row) -> Option<Share> {
    Some(Share {
        page: db::text(row, "page")?.to_string(),
        token: db::text(row, "token")?.to_string(),
        deep: db::int(row, "deep").unwrap_or(0) != 0,
    })
}

/// 켜져 있으면 그 공유
pub fn of(page: &str) -> db::Result<Option<Share>> {
    let row = db::get(
        &db::conn(),
        "SELECT page, token, deep FROM shares WHERE page = ?",
        params![page],
    )?;
    Ok(row.as_ref().and_then(share_of))
}

/// 새 주소로 켠다. 전의 주소는 더 열리지 않는다
pub fn start(page: &str) -> db::Result<String> {
    let token = new_token();
    let sql = "INSERT INTO shares (page, token, at) VALUES (?, ?, ?) \
               ON CONFLICT (page) DO UPDATE SET token = excluded.token, at = excluded.at";
    db::run(
        &db::conn(),
        sql,
        params![page, token.clone(), now_ms() as i64],
    )?;
    Ok(token)
}

/// 주소는 그대로 두고 하위 페이지를 함께 읽을지만 바꾼다. 꺼져 있으면 false
pub fn set_deep(page: &str, deep: bool) -> db::Result<bool> {
    let n = db::run(
        &db::conn(),
        "UPDATE shares SET deep = ? WHERE page = ?",
        params![i64::from(deep), page],
    )?;
    Ok(n.changes > 0)
}

pub fn stop(page: &str) -> db::Result<()> {
    db::run(
        &db::conn(),
        "DELETE FROM shares WHERE page = ?",
        params![page],
    )?;
    Ok(())
}

/// 주소가 가리키는 공유
pub fn find(token: &str) -> db::Result<Option<Share>> {
    if !valid(token) {
        return Ok(None);
    }
    let row = db::get(
        &db::conn(),
        "SELECT page, token, deep FROM shares WHERE token = ?",
        params![token],
    )?;
    Ok(row.as_ref().and_then(share_of))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens() {
        let t = new_token();
        assert!(valid(&t), "{t}");
        assert_ne!(t, new_token());
        assert!(!valid("short"));
        assert!(!valid(&format!("{}/", &t[..LEN - 1])));
    }
}
