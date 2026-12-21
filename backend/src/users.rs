//! 화면에 보이는 사용자 이름. 로그인 아이디(username)와 따로 있고 문서의 멘션은 사용자 번호로 가리킨다
use std::collections::{BTreeSet, HashMap};

use rusqlite::Connection;

use crate::core::db::{self, DbError, Result};
use crate::params;

pub const MAX_NAME: usize = 20;
const MAX_USERNAME: usize = 40;
const MIN_PASSWORD: usize = 8;
const MAX_PASSWORD: usize = 200;

#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// 비었거나 길거나 쓸 수 없는 글자가 있다
    Invalid,
    /// 다른 사용자가 쓰는 이름
    Taken,
}

/// 앞뒤 공백을 뺀 이름. 줄바꿈과 제어 문자는 받지 않고 '@' 로 시작할 수 없다
pub fn clean(raw: &str) -> Option<String> {
    let name = raw.trim();
    let count = name.chars().count();
    let fits = (1..=MAX_NAME).contains(&count)
        && !name.starts_with('@')
        && !name.chars().any(char::is_control);
    fits.then(|| name.to_string())
}

pub fn name(c: &Connection, id: i64) -> Result<Option<String>> {
    let row = db::get(c, "SELECT name FROM users WHERE id = ?", params![id])?;
    Ok(row.and_then(|r| db::text(&r, "name").map(String::from)))
}

/// 여러 사용자의 이름을 한 번에. 없는 것은 빠진다
pub fn names(c: &Connection, ids: &BTreeSet<i64>) -> Result<HashMap<i64, String>> {
    let list = serde_json::to_string(ids).map_err(|e| DbError::msg(e.to_string()))?;
    let sql = "SELECT id, name FROM users WHERE id IN (SELECT value FROM json_each(?))";
    let rows = db::all(c, sql, params![list])?;
    Ok(rows
        .iter()
        .filter_map(|r| Some((db::int(r, "id")?, db::text(r, "name")?.to_string())))
        .collect())
}

/// 프로필 이모지를 바꾸거나(이모지 이름) 없앤다(None). 쓸 수 없는 이름이면 false
pub fn set_emoji(id: i64, emoji: Option<&str>) -> Result<bool> {
    if emoji.is_some_and(|e| !crate::docs::page::is_icon(e)) {
        return Ok(false);
    }
    let c = db::conn();
    db::run(
        &c,
        "UPDATE users SET emoji = ? WHERE id = ?",
        params![emoji, id],
    )?;
    Ok(true)
}

/// 다른 계정이 이 값을 쓰는지. 대소문자는 가리지 않고, 뺀 계정의 것도 쓰는 것으로 본다
pub fn taken(c: &Connection, column: &str, value: &str, except: Option<i64>) -> Result<bool> {
    let folded = value.to_lowercase();
    let rows = db::all(c, &format!("SELECT id, {column} AS v FROM users"), &[])?;
    Ok(rows
        .iter()
        .filter(|r| except.is_none() || db::int(r, "id") != except)
        .filter_map(|r| db::text(r, "v"))
        .any(|v| v.to_lowercase() == folded))
}

/// 새 계정의 아이디로 쓸 수 있는지
pub fn username_fits(s: &str) -> bool {
    (1..=MAX_USERNAME).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// 새로 정하는 비밀번호로 쓸 수 있는지
pub fn password_fits(s: &str) -> bool {
    (MIN_PASSWORD..=MAX_PASSWORD).contains(&s.chars().count()) && !s.chars().any(char::is_control)
}

/// 이 계정의 비밀번호 해시를 바꾸고 `keep` 을 뺀 세션을 끝낸다. 부른 쪽이 `socket::sessions_changed` 로 알린다
pub fn set_password(c: &Connection, id: i64, hash: &str, keep: Option<&str>) -> Result<()> {
    db::run(
        c,
        "UPDATE users SET password_hash = ? WHERE id = ?",
        params![hash, id],
    )?;
    end_sessions(c, id, keep)
}

/// `keep` 을 뺀 이 계정의 세션을 끝낸다
pub fn end_sessions(c: &Connection, id: i64, keep: Option<&str>) -> Result<()> {
    db::run(
        c,
        "DELETE FROM sessions WHERE json_extract(sess, '$.userId') = ? AND sid != ?",
        params![id, keep.unwrap_or("")],
    )?;
    Ok(())
}

/// 뺀 계정의 세션은 저장하지 않는다. 세션 표가 만들어진 뒤에 부른다
pub fn guard_sessions(c: &Connection) -> Result<()> {
    db::exec(
        c,
        "CREATE TRIGGER IF NOT EXISTS sessions_left BEFORE INSERT ON sessions
         WHEN EXISTS (SELECT 1 FROM users u WHERE u.id = json_extract(NEW.sess, '$.userId') AND u.left_at IS NOT NULL)
         BEGIN SELECT RAISE(IGNORE); END",
    )
}

/// 바꾼 이름. 같은 이름이면 그대로 돌려준다
pub fn rename(id: i64, raw: &str) -> Result<std::result::Result<String, Refused>> {
    let Some(name) = clean(raw) else {
        return Ok(Err(Refused::Invalid));
    };
    let c = db::conn();
    db::transaction(&c, |c| {
        if taken(c, "name", &name, Some(id))? {
            return Ok(Err(Refused::Taken));
        }
        db::run(
            c,
            "UPDATE users SET name = ? WHERE id = ?",
            params![name.as_str(), id],
        )?;
        Ok(Ok(name))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleans_names() {
        assert_eq!(clean("  수진 "), Some("수진".into()));
        assert_eq!(clean("김 수진"), Some("김 수진".into()));
        assert_eq!(clean(&"가".repeat(20)), Some("가".repeat(20)));
        assert_eq!(clean(&"가".repeat(21)), None);
        assert_eq!(clean("   "), None);
        assert_eq!(clean(""), None);
        assert_eq!(clean("@수진"), None);
        assert_eq!(clean("수\n진"), None);
        assert_eq!(clean("수\u{7}진"), None);
    }

    #[test]
    fn fits_accounts() {
        assert!(username_fits("kim.su-jin_2"));
        assert!(username_fits(&"a".repeat(40)));
        for bad in ["", "수진", "a b", "a@b", &"a".repeat(41)] {
            assert!(!username_fits(bad), "{bad}");
        }
        assert!(password_fits("비밀 번호 여덟"));
        assert!(password_fits(&"a".repeat(200)));
        for bad in ["1234567", "12345678\n", &"a".repeat(201)] {
            assert!(!password_fits(bad), "{bad}");
        }
    }
}
