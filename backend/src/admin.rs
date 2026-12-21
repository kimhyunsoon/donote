//! 관리자(전체 계층의 오너)가 하는 일: 계정 만들기와 빼기, 팀과 오너, 관리자, 팀 이름, 회사 이름.
//! 모든 함수는 `act` 의 트랜잭션 안에서 부른다. 거절하면 그 안에서 바꾼 것도 되돌려진다
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::core::db::{self, Row};
use crate::docs::check::random_id;
use crate::docs::paths::nfc;
use crate::params;
use crate::pensieve::now;
use crate::pensieve::store::{self, KIND_TEAM, LAYER_ALL, ROLE_MEMBER, ROLE_OWNER};
use crate::users;

const TEAM_MAX: usize = 40;
/// 회사 이름은 목록의 줄마다 붙어 팀 이름보다 짧게 둔다
const COMPANY_MAX: usize = 20;
/// 화면의 다른 묶음 이름과 헷갈리지 않게 쓰지 않는 이름
const RESERVED: [&str; 2] = ["전체", "개인"];

pub enum Error {
    /// 상태, 오류 이름, 함께 줄 값
    No(u16, &'static str, Value),
    Db(db::DbError),
}

impl From<db::DbError> for Error {
    fn from(e: db::DbError) -> Self {
        Error::Db(e)
    }
}

impl From<store::Error> for Error {
    fn from(e: store::Error) -> Self {
        Error::Db(e.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

fn no<T>(status: u16, code: &'static str) -> Result<T> {
    Err(Error::No(status, code, Value::Null))
}

/// 관리자로서 한다. 확인과 일이 한 트랜잭션이다
pub fn act<T>(c: &Connection, by: i64, f: impl FnOnce(&Connection) -> Result<T>) -> Result<T> {
    db::transaction(c, |c| {
        if !store::owns_all(c, by)? {
            return no(403, "forbidden");
        }
        f(c)
    })
}

fn log(
    c: &Connection,
    by: i64,
    user: Option<i64>,
    action: &str,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<()> {
    db::run(
        c,
        "INSERT INTO admin_log (by_user, user_id, action, before, after, at) VALUES (?, ?, ?, ?, ?, ?)",
        params![by, user, action, before, after, now()],
    )?;
    Ok(())
}

fn need_account(c: &Connection, id: i64) -> Result<()> {
    let sql = "SELECT 1 AS n FROM users WHERE id = ? AND left_at IS NULL";
    match db::get(c, sql, params![id])? {
        Some(_) => Ok(()),
        None => no(404, "not_found"),
    }
}

fn need_team(c: &Connection, id: &str) -> Result<()> {
    let sql = "SELECT 1 AS n FROM pv_layers WHERE id = ? AND kind = ?";
    match db::get(c, sql, params![id, KIND_TEAM])? {
        Some(_) => Ok(()),
        None => no(404, "not_found"),
    }
}

/// 이 계정이 속한 팀들의 id 와 오너인지
fn teams_of(c: &Connection, user: i64) -> Result<Vec<(String, bool)>> {
    let rows = db::all(
        c,
        "SELECT m.layer, m.role FROM pv_members m JOIN pv_layers l ON l.id = m.layer \
         WHERE m.user_id = ? AND l.kind = ? ORDER BY l.name, l.id",
        params![user, KIND_TEAM],
    )?;
    let of = |r: &Row, k: &str| db::text(r, k).unwrap_or("").to_string();
    Ok(rows
        .iter()
        .map(|r| (of(r, "layer"), of(r, "role") == ROLE_OWNER))
        .collect())
}

/// 이 계정이 오너에서 빠지면 오너가 없어지는 팀이 있을 때, 확인(`sure`)하지 않았으면 그 팀 이름과 함께 거절한다
fn ask_ownerless(
    c: &Connection,
    user: i64,
    leaving: &[(String, bool)],
    keep: Option<&str>,
    sure: bool,
) -> Result<()> {
    if sure {
        return Ok(());
    }
    let mut names = vec![];
    for (team, _) in leaving
        .iter()
        .filter(|(t, o)| *o && Some(t.as_str()) != keep)
    {
        let row = db::get(
            c,
            "SELECT name FROM pv_layers l WHERE id = ?1 AND NOT EXISTS \
             (SELECT 1 FROM pv_members m WHERE m.layer = l.id AND m.role = ?2 AND m.user_id != ?3)",
            params![team, ROLE_OWNER, user],
        )?;
        names.extend(row.and_then(|r| db::text(&r, "name").map(String::from)));
    }
    if names.is_empty() {
        return Ok(());
    }
    Err(Error::No(409, "last_owner", json!({ "teams": names })))
}

fn drop_teams(c: &Connection, user: i64) -> Result<()> {
    db::run(
        c,
        "DELETE FROM pv_members WHERE user_id = ? AND layer IN (SELECT id FROM pv_layers WHERE kind = ?)",
        params![user, KIND_TEAM],
    )?;
    Ok(())
}

fn joined(teams: &[(String, bool)]) -> Option<String> {
    let ids: Vec<&str> = teams.iter().map(|(t, _)| t.as_str()).collect();
    (!ids.is_empty()).then(|| ids.join(","))
}

/// 모든 계정. 뺀 계정은 `left` 로 나눈다
pub fn accounts(c: &Connection) -> Result<Value> {
    let rows = db::all(
        c,
        "SELECT id, username, name, emoji, left_at IS NOT NULL AS gone FROM users ORDER BY name, id",
        &[],
    )?;
    let mut list = vec![];
    for r in &rows {
        let id = db::int(r, "id").unwrap_or(0);
        let teams = teams_of(c, id)?;
        let first = teams.first();
        list.push(json!({
            "id": id,
            "username": r["username"],
            "name": r["name"],
            "emoji": r["emoji"],
            "team": first.map(|t| &t.0),
            "teams": teams.len(),
            "team_owner": first.is_some_and(|t| t.1),
            "admin": store::owns_all(c, id)?,
            "left": db::int(r, "gone") == Some(1),
        }));
    }
    Ok(json!({ "accounts": list }))
}

/// 새 계정. 팀과 관리자는 만든 뒤에 정한다. 비밀번호는 해시로 받는다
pub fn create_account(
    c: &Connection,
    by: i64,
    username: &str,
    name: &str,
    hash: &str,
) -> Result<Value> {
    if !users::username_fits(username) {
        return no(400, "invalid_username");
    }
    let Some(name) = users::clean(name) else {
        return no(400, "invalid_account_name");
    };
    if users::taken(c, "username", username, None)? {
        return no(409, "username_taken");
    }
    if users::taken(c, "name", &name, None)? {
        return no(409, "account_name_taken");
    }
    let done = db::run(
        c,
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![username, hash, &name],
    )?;
    let id = done.last_insert_rowid;
    log(c, by, Some(id), "account_create", None, Some(username))?;
    Ok(json!({ "id": id }))
}

/// 다른 계정의 비밀번호를 다시 정하고 그 계정의 세션을 끝낸다. 자기 것은 설정에서 바꾼다
pub fn reset_password(c: &Connection, by: i64, user: i64, hash: &str) -> Result<()> {
    if by == user {
        return no(409, "self");
    }
    need_account(c, user)?;
    users::set_password(c, user, hash, None)?;
    log(c, by, Some(user), "password", None, None)
}

/// 계정을 뺀다. 로그인, 세션, 연결 키, 푸시를 끊고 팀과 관리자에서 뺀다. 글과 이름은 남는다
pub fn remove_account(c: &Connection, by: i64, user: i64, sure: bool) -> Result<()> {
    if by == user {
        return no(409, "self");
    }
    need_account(c, user)?;
    let teams = teams_of(c, user)?;
    ask_ownerless(c, user, &teams, None, sure)?;
    db::run(c, "DELETE FROM pv_members WHERE user_id = ?", params![user])?;
    db::run(
        c,
        "UPDATE users SET left_at = ? WHERE id = ?",
        params![now(), user],
    )?;
    db::run(
        c,
        "UPDATE mcp_keys SET revoked_at = datetime('now') WHERE user_id = ? AND revoked_at IS NULL",
        params![user],
    )?;
    db::run(
        c,
        "DELETE FROM push_subscriptions WHERE user_id = ?",
        params![user],
    )?;
    users::end_sessions(c, user, None)?;
    log(
        c,
        by,
        Some(user),
        "account_remove",
        joined(&teams).as_deref(),
        None,
    )
}

/// 뺀 계정을 다시 넣는다. 팀과 관리자, 연결 키는 돌아오지 않는다
pub fn restore_account(c: &Connection, by: i64, user: i64) -> Result<()> {
    let done = db::run(
        c,
        "UPDATE users SET left_at = NULL WHERE id = ? AND left_at IS NOT NULL",
        params![user],
    )?;
    if done.changes == 0 {
        return no(404, "not_found");
    }
    log(c, by, Some(user), "account_restore", None, None)
}

/// 계정의 팀을 정한다. None 이면 팀에서 뺀다. 화면에서는 한 팀만 두고, 새 팀에서는 구성원으로 시작한다
pub fn set_team(c: &Connection, by: i64, user: i64, team: Option<&str>, sure: bool) -> Result<()> {
    need_account(c, user)?;
    if let Some(t) = team {
        need_team(c, t)?;
    }
    let had = teams_of(c, user)?;
    let same = match team {
        Some(t) => had.len() == 1 && had[0].0 == t,
        None => had.is_empty(),
    };
    if same {
        return Ok(());
    }
    // 여러 팀 가운데 남는 팀에서는 오너 자리를 지킨다
    ask_ownerless(c, user, &had, team, sure)?;
    let role = if had.iter().any(|(t, o)| *o && Some(t.as_str()) == team) {
        ROLE_OWNER
    } else {
        ROLE_MEMBER
    };
    drop_teams(c, user)?;
    if let Some(t) = team {
        db::run(
            c,
            "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, ?)",
            params![t, user, role, now()],
        )?;
    }
    log(c, by, Some(user), "team", joined(&had).as_deref(), team)
}

fn flag(on: bool) -> Option<&'static str> {
    Some(if on { "1" } else { "0" })
}

/// 팀 오너로 두거나 구성원으로 되돌린다
pub fn set_owner(c: &Connection, by: i64, user: i64, owner: bool, sure: bool) -> Result<()> {
    need_account(c, user)?;
    let teams = teams_of(c, user)?;
    let Some((team, now_owner)) = teams.first() else {
        return no(409, "no_team");
    };
    if *now_owner == owner {
        return Ok(());
    }
    if !owner {
        ask_ownerless(c, user, &teams[..1], None, sure)?;
    }
    let role = if owner { ROLE_OWNER } else { ROLE_MEMBER };
    db::run(
        c,
        "UPDATE pv_members SET role = ? WHERE layer = ? AND user_id = ?",
        params![role, team, user],
    )?;
    log(c, by, Some(user), "team_owner", flag(!owner), flag(owner))
}

/// 관리자로 두거나 뺀다. 마지막 관리자는 뺄 수 없다
pub fn set_admin(c: &Connection, by: i64, user: i64, admin: bool) -> Result<()> {
    need_account(c, user)?;
    if store::owns_all(c, user)? == admin {
        return Ok(());
    }
    if admin {
        db::run(
            c,
            "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, ?) \
             ON CONFLICT (layer, user_id) DO UPDATE SET role = excluded.role, at = excluded.at",
            params![LAYER_ALL, user, ROLE_OWNER, now()],
        )?;
    } else {
        let others = db::get(
            c,
            "SELECT 1 AS n FROM pv_members WHERE layer = ? AND role = ? AND user_id != ?",
            params![LAYER_ALL, ROLE_OWNER, user],
        )?;
        if others.is_none() {
            return no(409, "last_admin");
        }
        db::run(
            c,
            "DELETE FROM pv_members WHERE layer = ? AND user_id = ?",
            params![LAYER_ALL, user],
        )?;
    }
    log(c, by, Some(user), "admin", flag(!admin), flag(admin))
}

pub fn teams(c: &Connection) -> Result<Value> {
    let rows = db::all(
        c,
        "SELECT id, name, (SELECT COUNT(*) FROM pv_members m WHERE m.layer = l.id) AS members \
         FROM pv_layers l WHERE kind = ? ORDER BY name, id",
        params![KIND_TEAM],
    )?;
    let mut list = vec![];
    for r in &rows {
        let owners = db::all(
            c,
            "SELECT u.name FROM pv_members m JOIN users u ON u.id = m.user_id \
             WHERE m.layer = ? AND m.role = ? ORDER BY u.name, u.id",
            params![db::text(r, "id"), ROLE_OWNER],
        )?;
        let owners: Vec<&Value> = owners.iter().map(|o| &o["name"]).collect();
        list.push(json!({
            "id": r["id"], "name": r["name"], "members": r["members"], "owners": owners,
        }));
    }
    Ok(json!({ "teams": list }))
}

/// 쓸 수 있는 계층 이름(회사, 팀)으로 다듬는다. `except` 계층의 지금 이름은 겹쳐도 된다
fn layer_name(c: &Connection, raw: &str, except: Option<&str>, max: usize) -> Result<String> {
    let name = nfc(raw).split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() || name.chars().count() > max || name.chars().any(char::is_control) {
        return no(400, "invalid_name");
    }
    let folded = name.to_lowercase();
    // 회사 이름도 여기에 있다
    let rows = db::all(c, "SELECT id, name FROM pv_layers", &[])?;
    let taken = rows
        .iter()
        .filter(|r| except.is_none() || db::text(r, "id") != except)
        .filter_map(|r| db::text(r, "name"))
        .chain(RESERVED)
        .any(|n| n.to_lowercase() == folded);
    if taken {
        return no(409, "name_taken");
    }
    Ok(name)
}

pub fn create_team(c: &Connection, by: i64, raw: &str) -> Result<Value> {
    let name = layer_name(c, raw, None, TEAM_MAX)?;
    let id = random_id('t');
    db::run(
        c,
        "INSERT INTO pv_layers (id, name, kind) VALUES (?, ?, ?)",
        params![&id, &name, KIND_TEAM],
    )?;
    log(
        c,
        by,
        None,
        "team_create",
        None,
        Some(&format!("{id} {name}")),
    )?;
    Ok(json!({ "id": id, "name": name }))
}

pub fn rename_team(c: &Connection, by: i64, id: &str, raw: &str) -> Result<Value> {
    need_team(c, id)?;
    rename(c, by, id, raw, TEAM_MAX, "team_rename")
}

pub fn rename_company(c: &Connection, by: i64, raw: &str) -> Result<Value> {
    rename(c, by, LAYER_ALL, raw, COMPANY_MAX, "company_rename")
}

/// 계층 이름을 바꾸고 다듬어 정해진 이름을 준다
fn rename(c: &Connection, by: i64, id: &str, raw: &str, max: usize, action: &str) -> Result<Value> {
    let name = layer_name(c, raw, Some(id), max)?;
    let row = db::get(c, "SELECT name FROM pv_layers WHERE id = ?", params![id])?;
    let old = row.as_ref().and_then(|r| db::text(r, "name")).unwrap_or("");
    if old != name {
        db::run(
            c,
            "UPDATE pv_layers SET name = ? WHERE id = ?",
            params![&name, id],
        )?;
        let (before, after) = (format!("{id} {old}"), format!("{id} {name}"));
        log(c, by, None, action, Some(&before), Some(&after))?;
    }
    Ok(json!({ "name": name }))
}
