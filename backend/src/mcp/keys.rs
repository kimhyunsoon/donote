//! MCP 키. 계정마다 여러 개를 만들고 키마다 할 수 있는 일(범위)을 고른다.
//! 키 글은 만들 때 한 번만 돌려주고, 저장과 찾기는 SHA-256 해시로 한다.
//! 기기 토큰은 키에 딸린 떠올리기 전용 키다. 기기의 AI 가 일회용 코드로 받아 훅에 넣고,
//! 목록에는 따로 보이지 않으며 딸린 키를 폐기하면 함께 폐기된다.
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use crate::core::db;
use crate::params;

const HEAD: &str = "dn_";
/// 난수 부분의 글자 수. base62 43자가 256비트를 넘는다
const BODY_LEN: usize = 43;
/// 목록에서 구분하는 앞 글자 수 (`dn_` 포함)
const PREFIX_LEN: usize = 8;
pub const NAME_MAX: usize = 40;

const BASE62: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    PagesRead,
    PagesWrite,
    PensieveRead,
    PensieveWrite,
    /// Claude Code 훅의 떠올리기와 압축 뒤 시작 묶음만. MCP 도구는 쓰지 못한다
    PensieveRecall,
}

impl Scope {
    pub const ALL: [Scope; 5] = [
        Scope::PagesRead,
        Scope::PagesWrite,
        Scope::PensieveRead,
        Scope::PensieveWrite,
        Scope::PensieveRecall,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Scope::PagesRead => "pages:read",
            Scope::PagesWrite => "pages:write",
            Scope::PensieveRead => "pensieve:read",
            Scope::PensieveWrite => "pensieve:write",
            Scope::PensieveRecall => "pensieve:recall",
        }
    }

    pub fn parse(s: &str) -> Option<Scope> {
        Scope::ALL.into_iter().find(|x| x.name() == s)
    }

    /// 쓰기는 같은 곳의 읽기를 포함한다
    fn implied(self) -> Option<Scope> {
        match self {
            Scope::PagesWrite => Some(Scope::PagesRead),
            Scope::PensieveWrite => Some(Scope::PensieveRead),
            _ => None,
        }
    }
}

/// 고른 범위를 정해진 순서로, 포함되는 읽기까지 채운다. 모르는 값이 있거나 비면 None
pub fn normalize(names: &[&str]) -> Option<Vec<Scope>> {
    let mut picked = Vec::new();
    for n in names {
        let s = Scope::parse(n)?;
        picked.push(s);
        picked.extend(s.implied());
    }
    let out: Vec<Scope> = Scope::ALL
        .into_iter()
        .filter(|s| picked.contains(s))
        .collect();
    (!out.is_empty()).then_some(out)
}

/// 확인된 키
#[derive(Clone, Debug)]
pub struct Key {
    pub id: i64,
    pub user_id: i64,
    pub name: String,
    pub scopes: Vec<Scope>,
}

impl Key {
    pub fn allows(&self, scope: Scope) -> bool {
        self.scopes.contains(&scope)
    }
}

fn hash(secret: &str) -> String {
    hex::encode(Sha256::digest(secret.as_bytes()))
}

fn new_secret() -> String {
    let mut out = String::with_capacity(HEAD.len() + BODY_LEN);
    out.push_str(HEAD);
    let mut buf = [0u8; 64];
    while out.len() < HEAD.len() + BODY_LEN {
        rand::fill(&mut buf);
        // 248 = 62 * 4. 그 위를 버려야 글자마다 같은 확률이다
        for b in buf.iter().filter(|b| **b < 248) {
            if out.len() == HEAD.len() + BODY_LEN {
                break;
            }
            out.push(BASE62[(*b % 62) as usize] as char);
        }
    }
    out
}

fn scopes_of(row: &db::Row) -> Vec<Scope> {
    let raw = db::text(row, "scopes").unwrap_or("[]");
    serde_json::from_str::<Vec<String>>(raw)
        .unwrap_or_default()
        .iter()
        .filter_map(|s| Scope::parse(s))
        .collect()
}

/// 이름의 앞뒤 공백을 빼고 받을 수 있으면 그 이름
pub fn clean_name(raw: &str) -> Option<String> {
    let name = raw.trim();
    let ok =
        !name.is_empty() && name.chars().count() <= NAME_MAX && !name.chars().any(char::is_control);
    ok.then(|| name.to_string())
}

/// 새 키. 목록의 한 줄과 키 글
pub fn create(user_id: i64, name: &str, scopes: &[Scope]) -> db::Result<(Value, String)> {
    let secret = new_secret();
    let names: Vec<&str> = scopes.iter().map(|s| s.name()).collect();
    let c = db::conn();
    let r = db::run(
        &c,
        "INSERT INTO mcp_keys (user_id, name, prefix, hash, scopes) VALUES (?, ?, ?, ?, ?)",
        params![
            user_id,
            name,
            &secret[..PREFIX_LEN],
            hash(&secret),
            json!(names).to_string()
        ],
    )?;
    let row = one(&c, user_id, r.last_insert_rowid)?
        .ok_or_else(|| db::DbError::msg("created key is missing"))?;
    Ok((row, secret))
}

const COLUMNS: &str = "id, name, prefix, scopes, \
    strftime('%Y-%m-%dT%H:%M', created_at, '+9 hours') AS created_at, \
    strftime('%Y-%m-%dT%H:%M', last_used_at, '+9 hours') AS last_used_at, \
    (SELECT COUNT(*) FROM mcp_keys d WHERE d.parent_id = mcp_keys.id AND d.revoked_at IS NULL) AS devices";

fn shown(row: db::Row) -> Value {
    let scopes: Vec<&str> = scopes_of(&row).iter().map(|s| s.name()).collect();
    let mut row = row;
    row.insert("scopes".into(), json!(scopes));
    Value::Object(row)
}

fn one(c: &rusqlite::Connection, user_id: i64, id: i64) -> db::Result<Option<Value>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM mcp_keys WHERE id = ? AND user_id = ? AND parent_id IS NULL"
    );
    Ok(db::get(c, &sql, params![id, user_id])?.map(shown))
}

/// 이 계정의 폐기하지 않은 키. 새 것이 먼저. 시각은 한국 시각. 기기 토큰은 딸린 키의 devices 로 센다
pub fn list(user_id: i64) -> db::Result<Vec<Value>> {
    let sql = format!(
        "SELECT {COLUMNS} FROM mcp_keys \
         WHERE user_id = ? AND parent_id IS NULL AND revoked_at IS NULL ORDER BY id DESC"
    );
    Ok(db::all(&db::conn(), &sql, params![user_id])?
        .into_iter()
        .map(shown)
        .collect())
}

/// 폐기하지 않은 이 계정의 키의 범위를 바꾼다. 바꾼 목록의 한 줄, 없으면 None
pub fn set_scopes(user_id: i64, id: i64, scopes: &[Scope]) -> db::Result<Option<Value>> {
    let names: Vec<&str> = scopes.iter().map(|s| s.name()).collect();
    let c = db::conn();
    let r = db::run(
        &c,
        "UPDATE mcp_keys SET scopes = ? \
         WHERE id = ? AND user_id = ? AND parent_id IS NULL AND revoked_at IS NULL",
        params![json!(names).to_string(), id, user_id],
    )?;
    if r.changes == 0 {
        return Ok(None);
    }
    one(&c, user_id, id)
}

/// 이 계정의 키를 딸린 기기 토큰과 함께 폐기한다. 없거나 이미 폐기했으면 false
pub fn revoke(user_id: i64, id: i64) -> db::Result<bool> {
    let c = db::conn();
    let r = db::run(
        &c,
        "UPDATE mcp_keys SET revoked_at = datetime('now') \
         WHERE id = ? AND user_id = ? AND parent_id IS NULL AND revoked_at IS NULL",
        params![id, user_id],
    )?;
    if r.changes == 0 {
        return Ok(false);
    }
    db::run(
        &c,
        "UPDATE mcp_keys SET revoked_at = datetime('now') \
         WHERE parent_id = ? AND user_id = ? AND revoked_at IS NULL",
        params![id, user_id],
    )?;
    Ok(true)
}

/// 기기 토큰 이름의 앞. 뒤에 기기 이름을 붙인다
const DEVICE_HEAD: &str = "Claude Code 훅";

fn device_name(device: &str) -> String {
    let device: String = device
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string();
    if device.is_empty() {
        return DEVICE_HEAD.to_string();
    }
    let room = NAME_MAX - DEVICE_HEAD.chars().count() - 3;
    let device: String = device.chars().take(room).collect();
    format!("{DEVICE_HEAD} ({device})")
}

/// 키에 딸린 기기 토큰을 새로 만들고 키 글을 돌려준다. 같은 기기 이름의 이전 토큰은 폐기한다.
/// 딸린 키가 폐기됐거나 Pensieve 읽기 범위가 없으면 None
pub fn issue_device(user_id: i64, parent_id: i64, device: &str) -> db::Result<Option<String>> {
    let c = db::conn();
    let parent = db::get(
        &c,
        "SELECT scopes FROM mcp_keys \
         WHERE id = ? AND user_id = ? AND parent_id IS NULL AND revoked_at IS NULL",
        params![parent_id, user_id],
    )?;
    if !parent.is_some_and(|row| scopes_of(&row).contains(&Scope::PensieveRead)) {
        return Ok(None);
    }
    let name = device_name(device);
    db::run(
        &c,
        "UPDATE mcp_keys SET revoked_at = datetime('now') \
         WHERE parent_id = ? AND user_id = ? AND name = ? AND revoked_at IS NULL",
        params![parent_id, user_id, &name],
    )?;
    let secret = new_secret();
    db::run(
        &c,
        "INSERT INTO mcp_keys (user_id, name, prefix, hash, scopes, parent_id) VALUES (?, ?, ?, ?, ?, ?)",
        params![
            user_id,
            &name,
            &secret[..PREFIX_LEN],
            hash(&secret),
            json!([Scope::PensieveRecall.name()]).to_string(),
            parent_id
        ],
    )?;
    Ok(Some(secret))
}

/// 일회용 코드가 쓰일 수 있는 시간
const CODE_TTL: Duration = Duration::from_secs(600);
/// 한 계정이 쥘 수 있는 쓰지 않은 코드 수. 넘으면 오래된 것부터 버린다
const CODES_PER_USER: usize = 5;
const CODE_HEAD: &str = "dc_";

struct Code {
    hash: String,
    user_id: i64,
    parent_id: i64,
    until: Instant,
}

/// 쓰지 않은 일회용 코드. 서버가 다시 뜨면 사라지고, AI 가 새로 받으면 된다
static CODES: LazyLock<Mutex<Vec<Code>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// 키에 딸린 기기 토큰으로 바꿀 일회용 코드를 만든다
pub fn new_code(user_id: i64, parent_id: i64) -> String {
    let code = format!("{CODE_HEAD}{}", &new_secret()[HEAD.len()..]);
    let now = Instant::now();
    let mut codes = CODES.lock().unwrap_or_else(|e| e.into_inner());
    codes.retain(|x| x.until > now);
    let mine = codes.iter().filter(|x| x.user_id == user_id).count();
    if mine >= CODES_PER_USER
        && let Some(i) = codes.iter().position(|x| x.user_id == user_id)
    {
        codes.remove(i);
    }
    codes.push(Code {
        hash: hash(&code),
        user_id,
        parent_id,
        until: now + CODE_TTL,
    });
    code
}

/// 일회용 코드를 쓴다. 맞고 아직 쓸 수 있으면 (계정, 딸린 키)
pub fn take_code(code: &str) -> Option<(i64, i64)> {
    if !code.starts_with(CODE_HEAD) {
        return None;
    }
    let h = hash(code);
    let now = Instant::now();
    let mut codes = CODES.lock().unwrap_or_else(|e| e.into_inner());
    codes.retain(|x| x.until > now);
    let i = codes.iter().position(|x| x.hash == h)?;
    let c = codes.remove(i);
    Some((c.user_id, c.parent_id))
}

/// 키 글로 쓸 수 있는 키를 찾는다. 찾으면 마지막 사용을 1분에 한 번 적는다
pub fn find(secret: &str) -> db::Result<Option<Key>> {
    if !secret.starts_with(HEAD) || secret.len() != HEAD.len() + BODY_LEN {
        return Ok(None);
    }
    let c = db::conn();
    // 기기 토큰은 딸린 키가 살아 있을 때만 쓰고, 그 키에 Pensieve 읽기가 없으면 범위가 없다
    let row = db::get(
        &c,
        "SELECT k.id, k.user_id, k.name, k.scopes, k.parent_id, p.scopes AS parent_scopes \
         FROM mcp_keys k LEFT JOIN mcp_keys p ON p.id = k.parent_id AND p.user_id = k.user_id \
         WHERE k.hash = ? AND k.revoked_at IS NULL \
         AND (k.parent_id IS NULL OR (p.id IS NOT NULL AND p.revoked_at IS NULL))",
        params![hash(secret)],
    )?;
    let Some(row) = row else {
        return Ok(None);
    };
    let mut scopes = scopes_of(&row);
    if db::int(&row, "parent_id").is_some() {
        let parent: Vec<String> =
            serde_json::from_str(db::text(&row, "parent_scopes").unwrap_or("[]"))
                .unwrap_or_default();
        if !parent.iter().any(|s| s == Scope::PensieveRead.name()) {
            scopes.clear();
        }
    }
    let key = Key {
        id: db::int(&row, "id").unwrap_or(0),
        user_id: db::int(&row, "user_id").unwrap_or(0),
        name: db::text(&row, "name").unwrap_or("").to_string(),
        scopes,
    };
    db::run(
        &c,
        "UPDATE mcp_keys SET last_used_at = datetime('now') WHERE id = ? \
         AND (last_used_at IS NULL OR last_used_at <= datetime('now', '-60 seconds'))",
        params![key.id],
    )?;
    Ok(Some(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets() {
        let s = new_secret();
        assert_eq!(s.len(), HEAD.len() + BODY_LEN);
        assert!(s.starts_with(HEAD));
        assert!(s[HEAD.len()..].bytes().all(|b| b.is_ascii_alphanumeric()));
        assert_ne!(s, new_secret());
        assert_eq!(hash(&s).len(), 64);
    }

    #[test]
    fn scopes_include_reads() {
        let names =
            |v: Option<Vec<Scope>>| v.map(|v| v.iter().map(|s| s.name()).collect::<Vec<_>>());
        assert_eq!(
            names(normalize(&["pensieve:write", "pages:read"])),
            Some(vec!["pages:read", "pensieve:read", "pensieve:write"])
        );
        assert_eq!(
            names(normalize(&["pages:write", "pages:write"])),
            Some(vec!["pages:read", "pages:write"])
        );
        assert_eq!(
            names(normalize(&["pensieve:recall"])),
            Some(vec!["pensieve:recall"])
        );
        assert_eq!(names(normalize(&[])), None);
        assert_eq!(names(normalize(&["pages:read", "admin"])), None);
    }

    #[test]
    fn names() {
        assert_eq!(
            clean_name("  노트북 Claude ").as_deref(),
            Some("노트북 Claude")
        );
        assert_eq!(clean_name("   "), None);
        assert_eq!(clean_name("a\nb"), None);
        assert_eq!(clean_name(&"가".repeat(NAME_MAX + 1)), None);
    }
}
