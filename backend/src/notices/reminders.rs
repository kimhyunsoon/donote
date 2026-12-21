//! 예약을 따로 적지 않고 지금 문서에서 때가 된 것을 찾는다.
//! 마지막으로 확인한 때와 알린 것을 함께 적어 한 번만 알린다. 건 사람에게만 보내고, 건 사람을 모르는 예전 것은 모두에게 보낸다
use std::collections::{BTreeMap, BTreeSet};

use chrono::{NaiveDateTime, TimeDelta};

use super::spots::{self, Names, Reminder};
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

/// 받는 사람. 모두에게 보낼 것은 None
type To = Option<BTreeSet<i64>>;

/// `from` 뒤부터 `now` 까지의 것을 (자리, 시각)마다 모은다.
/// 한 자리에 같은 시각이 여럿이면 건 사람을 모두 합치고, 건 사람을 모르는 것이 있으면 모두에게 보낸다
fn due(
    list: impl Iterator<Item = Reminder>,
    from: &str,
    now: &str,
) -> BTreeMap<(String, String), To> {
    let mut out: BTreeMap<(String, String), To> = BTreeMap::new();
    for r in list.filter(|r| r.at.as_str() > from && r.at.as_str() <= now) {
        let to = out
            .entry((r.place, r.at))
            .or_insert_with(|| Some(BTreeSet::new()));
        match (to.as_mut(), r.by) {
            (Some(set), Some(by)) => {
                set.insert(by);
            }
            _ => *to = None,
        }
    }
    out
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
    let due = due(
        docs.docs.values().flat_map(|d| spots::reminders(d)),
        &from,
        now,
    );
    let names = Names::load()?;
    let found: Vec<_> = due
        .into_iter()
        .filter_map(|((place, at), to)| Some((spots::find(&docs, &names, &place)?, place, at, to)))
        .collect();
    let added = {
        let c = db::conn();
        db::transaction::<_, DbError>(&c, |c| {
            let mut added = vec![];
            let users: BTreeSet<i64> = db::all(
                c,
                "SELECT id FROM users WHERE left_at IS NULL ORDER BY id",
                &[],
            )?
            .iter()
            .filter_map(|r| db::int(r, "id"))
            .collect();
            for (found, place, at, to) in &found {
                let sql = "INSERT OR IGNORE INTO reminded (place, at) VALUES (?, ?)";
                if db::run(c, sql, params![place.as_str(), at.as_str()])?.changes == 0 {
                    continue;
                }
                let to = to.as_ref().map_or(users.clone(), |to| &users & to);
                for user in &to {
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
