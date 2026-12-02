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

/// 켜져 있으면 그 주소
pub fn token(page: &str) -> db::Result<Option<String>> {
    let row = db::get(
        &db::conn(),
        "SELECT token FROM shares WHERE page = ?",
        params![page],
    )?;
    Ok(row.and_then(|r| db::text(&r, "token").map(String::from)))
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

pub fn stop(page: &str) -> db::Result<()> {
    db::run(
        &db::conn(),
        "DELETE FROM shares WHERE page = ?",
        params![page],
    )?;
    Ok(())
}

/// 주소가 가리키는 페이지
pub fn page(token: &str) -> db::Result<Option<String>> {
    if !valid(token) {
        return Ok(None);
    }
    let row = db::get(
        &db::conn(),
        "SELECT page FROM shares WHERE token = ?",
        params![token],
    )?;
    Ok(row.and_then(|r| db::text(&r, "page").map(String::from)))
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
