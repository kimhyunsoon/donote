//! 화면에 보이는 사용자 이름. 로그인 아이디(username)와 따로 있고 문서의 멘션은 사용자 번호로 가리킨다
use std::collections::{BTreeSet, HashMap};

use rusqlite::Connection;

use crate::core::db::{self, DbError, Result};
use crate::params;

pub const MAX_NAME: usize = 20;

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

/// 바꾼 이름. 같은 이름이면 그대로 돌려준다
pub fn rename(id: i64, raw: &str) -> Result<std::result::Result<String, Refused>> {
    let Some(name) = clean(raw) else {
        return Ok(Err(Refused::Invalid));
    };
    let c = db::conn();
    db::transaction(&c, |c| {
        let others = db::all(c, "SELECT name FROM users WHERE id != ?", params![id])?;
        let folded = name.to_lowercase();
        let taken = others
            .iter()
            .filter_map(|r| db::text(r, "name"))
            .any(|n| n.to_lowercase() == folded);
        if taken {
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
}
