//! 사용자마다 최근에 연 페이지
use serde_json::Value;

use crate::core::db;
use crate::core::session::now_ms;
use crate::docs::library::Snapshot;
use crate::params;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// 화면에 보이는 수
pub const SHOWN: usize = 8;
/// 지운 페이지가 섞여도 SHOWN 만큼 남도록 더 남긴다
const KEPT: i64 = 40;

pub fn visit(user: i64, page: &str) -> Result<(), Error> {
    let c = db::conn();
    let sql = "INSERT INTO visits (user_id, page, at) VALUES (?, ?, ?) \
               ON CONFLICT (user_id, page) DO UPDATE SET at = excluded.at";
    db::run(&c, sql, params![user, page, now_ms() as i64])?;
    let sql = "DELETE FROM visits WHERE user_id = ? AND page NOT IN \
               (SELECT page FROM visits WHERE user_id = ? ORDER BY at DESC LIMIT ?)";
    db::run(&c, sql, params![user, user, KEPT])?;
    Ok(())
}

/// 최근에 연 것부터. 지금 없는 페이지는 뺀다
pub fn recent(user: i64, s: &Snapshot) -> Result<Vec<Value>, Error> {
    let sql = "SELECT page FROM visits WHERE user_id = ? ORDER BY at DESC, rowid DESC";
    let rows = db::all(&db::conn(), sql, params![user])?;
    Ok(rows
        .iter()
        .filter_map(|r| db::text(r, "page"))
        .filter(|id| s.page(id).is_some())
        .take(SHOWN)
        .map(|id| s.named(id))
        .collect())
}
