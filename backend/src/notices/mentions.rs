//! 새로 들어간 멘션만 한 번 알린다. 글을 마저 쓸 때까지 잠깐 기다린다
use std::collections::BTreeSet;

use super::spots::{self, Mention, Names};
use super::{New, add, now_ms, now_text};
use crate::config::CONFIG;
use crate::core::db::{self, DbError, Result};
use crate::docs::library::Snapshot;
use crate::{params, pending, socket};

/// 계속 고쳐도 이만큼(ms) 지나면 알린다
const LONGEST: i64 = 60_000;

/// 누가 바꿨는지
#[derive(Clone, Copy)]
pub enum Change {
    By(Option<i64>),
    /// 되돌린 것이라 돌아온 멘션을 알리지 않는다
    Back,
}

/// 저장하기 전과 뒤에 바뀐 문서의 멘션
fn changed(before: &Snapshot, after: &Snapshot) -> (Vec<Mention>, Vec<Mention>) {
    let paths: BTreeSet<&String> = before.docs.keys().chain(after.docs.keys()).collect();
    let (mut old, mut new) = (vec![], vec![]);
    for path in paths {
        let (a, b) = (before.docs.get(path), after.docs.get(path));
        if a.map(|d| &d.rev) == b.map(|d| &d.rev) {
            continue;
        }
        old.extend(a.iter().flat_map(|d| spots::mentions(d)));
        new.extend(b.iter().flat_map(|d| spots::mentions(d)));
    }
    (old, new)
}

fn has(list: &[Mention], m: &Mention) -> bool {
    list.iter().any(|x| x.place == m.place && x.user == m.user)
}

/// 저장한 뒤에 부른다
pub fn saved(before: &Snapshot, after: &Snapshot, change: Change) -> Result<()> {
    let (old, new) = changed(before, after);
    if new.is_empty() {
        return Ok(());
    }
    let mut gone: Vec<&Mention> = old.iter().filter(|m| !has(&new, m)).collect();
    let now = now_ms();
    let wait = CONFIG.mention_ms as i64;
    let c = db::conn();
    db::transaction::<_, DbError>(&c, |c| {
        for m in &new {
            let key = params![m.place.as_str(), m.user];
            let sql = "SELECT due, until FROM mentions WHERE place = ? AND user_id = ?";
            if db::get(c, sql, key)?.is_some() {
                // 아직 쓰는 중이다
                let sql = "UPDATE mentions SET due = min(?, until) WHERE place = ? AND user_id = ? AND due IS NOT NULL";
                db::run(c, sql, params![now + wait, m.place.as_str(), m.user])?;
                continue;
            }
            let insert = |by: Option<i64>, due: Option<i64>, until: Option<i64>| {
                let sql = "INSERT INTO mentions (place, user_id, by_user, due, until) VALUES (?, ?, ?, ?, ?)";
                db::run(c, sql, params![m.place.as_str(), m.user, by, due, until])
            };
            if has(&old, m) {
                insert(None, None, None)?;
                continue;
            }
            // 블럭을 나누거나 이어서 자리만 바뀌었다
            if let Some(i) = gone.iter().position(|g| m.moved_from(g)) {
                let from = gone.remove(i);
                let sql =
                    "SELECT by_user, due, until FROM mentions WHERE place = ? AND user_id = ?";
                let row = db::get(c, sql, params![from.place.as_str(), from.user])?;
                let get = |k: &str| row.as_ref().and_then(|r| db::int(r, k));
                insert(get("by_user"), get("due").map(|_| now + wait), get("until"))?;
                continue;
            }
            match change {
                // 자기 자신을 부른 것은 알리지 않는다
                Change::By(by) if by == Some(m.user) => insert(by, None, None)?,
                Change::By(by) => insert(by, Some(now + wait), Some(now + LONGEST))?,
                Change::Back => insert(None, None, None)?,
            };
        }
        Ok(())
    })
}

fn current() -> Result<std::sync::Arc<Snapshot>> {
    pending::current().map_err(|e| DbError::msg(e.to_string()))
}

/// 처음 켰으면 있던 멘션은 모두 알린 것으로 본다. 아니면 적기 전에 꺼진 것을 마저 알린다
pub fn catch_up() -> Result<()> {
    let now = current()?;
    let first = {
        let c = db::conn();
        let sql = "SELECT at FROM reminder_clock WHERE id = 1";
        db::get(&c, sql, params![])?.is_none()
    };
    let due = (!first).then(|| now_ms() + CONFIG.mention_ms as i64);
    let c = db::conn();
    db::transaction::<_, DbError>(&c, |c| {
        for m in now.docs.values().flat_map(|d| spots::mentions(d)) {
            let sql =
                "INSERT OR IGNORE INTO mentions (place, user_id, due, until) VALUES (?, ?, ?, ?)";
            db::run(c, sql, params![m.place.as_str(), m.user, due, due])?;
        }
        if first {
            let sql = "INSERT INTO reminder_clock (id, at) VALUES (1, ?)";
            db::run(c, sql, params![now_text()])?;
        }
        Ok(())
    })
}

/// 때가 된 것을 알린다. 그사이 지운 것은 부르지 않은 것이다
pub fn send_due(ms: i64) -> Result<()> {
    let sql = "SELECT place, user_id, by_user FROM mentions WHERE due <= ?";
    let rows = db::all(&db::conn(), sql, params![ms])?;
    if rows.is_empty() {
        return Ok(());
    }
    let now = current()?;
    let names = Names::load()?;
    for r in rows {
        let place = db::text(&r, "place").unwrap_or("");
        let Some(user) = db::int(&r, "user_id") else {
            continue;
        };
        let found =
            spots::find(&now, &names, place).filter(|_| spots::mentioned(&now, place, user));
        let added = {
            let c = db::conn();
            db::transaction::<_, DbError>(&c, |c| {
                let key = params![place, user];
                let Some(found) = &found else {
                    let sql = "DELETE FROM mentions WHERE place = ? AND user_id = ?";
                    db::run(c, sql, key)?;
                    return Ok(None);
                };
                let sql = "UPDATE mentions SET due = NULL, until = NULL WHERE place = ? AND user_id = ? AND due <= ?";
                if db::run(c, sql, params![place, user, ms])?.changes == 0 {
                    return Ok(None);
                }
                let new = New {
                    user,
                    kind: "mention",
                    by: db::int(&r, "by_user"),
                    place,
                    found,
                    at: &now_text(),
                };
                add(c, &new).map(Some)
            })?
        };
        if let Some(id) = added {
            socket::notice(user, id);
        }
    }
    Ok(())
}
