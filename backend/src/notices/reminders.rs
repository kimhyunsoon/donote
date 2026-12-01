//! 예약을 따로 적지 않고 지금 문서에서 때가 된 것을 찾는다.
//! 마지막으로 확인한 때와 알린 것을 함께 적어 한 번만 알린다
use std::collections::BTreeSet;

use chrono::{NaiveDateTime, TimeDelta};

use super::spots::{self, Names};
use super::{New, add};
use crate::core::db::{self, DbError, Result};
use crate::{params, pending, socket};

/// 때가 지나고 늦게 저장된 것도 이만큼(분)은 알린다
const LATE: i64 = 2;
/// 알린 것을 적어 두는 기간(분)
const KEPT: i64 = 24 * 60;

fn shift(at: &str, minutes: i64) -> String {
    const FORMAT: &str = "%Y-%m-%dT%H:%M";
    NaiveDateTime::parse_from_str(at, FORMAT)
        .map(|t| t + TimeDelta::minutes(minutes))
        .map_or_else(|_| at.to_string(), |t| t.format(FORMAT).to_string())
}

fn last() -> Result<Option<String>> {
    let row = db::get(
        &db::conn(),
        "SELECT at FROM reminder_clock WHERE id = 1",
        params![],
    )?;
    Ok(row.and_then(|r| db::text(&r, "at").map(String::from)))
}

/// 1분에 한 번 확인한다. 꺼져 있던 동안 지난 것도 여기서 나온다
pub fn tick(now: &str) -> Result<()> {
    if last()?.is_some_and(|l| l.as_str() >= now) {
        return Ok(());
    }
    check(now)
}

/// `now` 까지의 것을 알린다. 시계가 뒤로 가도 이미 확인한 때는 다시 보지 않는다
pub fn check(now: &str) -> Result<()> {
    let checked = last()?;
    // 넣을 때 이미 지난 것은 알리지 않는다
    let from = checked.as_deref().map_or(now.to_string(), |l| {
        std::cmp::min(l.to_string(), shift(now, -LATE))
    });
    let docs = pending::current().map_err(|e| DbError::msg(e.to_string()))?;
    let due: BTreeSet<(String, String)> = docs
        .docs
        .values()
        .flat_map(|d| spots::reminders(d))
        .filter(|(_, at)| at.as_str() > from.as_str() && at.as_str() <= now)
        .collect();
    let names = Names::load()?;
    let found: Vec<_> = due
        .into_iter()
        .filter_map(|(place, at)| Some((spots::find(&docs, &names, &place)?, place, at)))
        .collect();
    let added = {
        let c = db::conn();
        db::transaction::<_, DbError>(&c, |c| {
            let mut added = vec![];
            let users: Vec<i64> = db::all(c, "SELECT id FROM users ORDER BY id", &[])?
                .iter()
                .filter_map(|r| db::int(r, "id"))
                .collect();
            for (found, place, at) in &found {
                let sql = "INSERT OR IGNORE INTO reminded (place, at) VALUES (?, ?)";
                if db::run(c, sql, params![place.as_str(), at.as_str()])?.changes == 0 {
                    continue;
                }
                for user in &users {
                    let new = New {
                        user: *user,
                        kind: "remind",
                        by: None,
                        place,
                        found,
                        at,
                    };
                    added.push((*user, add(c, &new)?));
                }
            }
            let sql = "INSERT INTO reminder_clock (id, at) VALUES (1, ?) ON CONFLICT (id) DO UPDATE SET at = max(at, excluded.at)";
            db::run(c, sql, params![now])?;
            let sql = "DELETE FROM reminded WHERE at < ?";
            db::run(c, sql, params![shift(&from, -KEPT)])?;
            Ok(added)
        })?
    };
    for (user, id) in added {
        socket::notice(user, id);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::shift;

    #[test]
    fn minutes() {
        assert_eq!(shift("2026-12-01T00:01", -2), "2026-11-30T23:59");
        assert_eq!(shift("2026-12-31T23:30", 45), "2027-01-01T00:15");
    }
}
