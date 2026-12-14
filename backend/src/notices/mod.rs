//! 멘션, 리마인더, Pensieve 제안 알림. 문서에서 찾아 DB 에 적고, 열린 화면에는 소켓으로, 나머지 기기에는 푸시로 알린다
pub mod mentions;
pub mod push;
pub mod reminders;
pub mod spots;

use std::time::Duration;

use rusqlite::Connection;
use serde_json::{Value, json};

use crate::config::CONFIG;
use crate::core::dates::TZ;
use crate::core::db::{self, DbError, Result, Row};
use crate::docs::library::Snapshot;
use crate::{params, pending, socket};

const CHECK: Duration = Duration::from_millis(500);
/// 화면에 주는 수
const SHOWN: i64 = 100;
/// 사용자마다 남기는 수
const KEPT: i64 = 300;

pub fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// 지금의 한국 시각. `2026-12-01T14:00`
pub fn now_text() -> String {
    chrono::Utc::now()
        .with_timezone(&TZ)
        .format("%Y-%m-%dT%H:%M")
        .to_string()
}

pub struct New<'a> {
    pub user: i64,
    pub kind: &'a str,
    pub by: Option<i64>,
    pub place: &'a str,
    pub found: &'a spots::Found,
    pub at: &'a str,
}

/// Pensieve 제안 알림의 종류. place 와 page 에는 화면이 열 주소(`#/pensieve/proposals/p_..`)를 적는다
pub const PENSIEVE: &str = "pensieve";

/// 알림 하나와 그 사용자의 기기에 보낼 푸시를 적는다
fn add(c: &Connection, n: &New) -> Result<i64> {
    let row = Shown {
        page: &n.found.page,
        title: &n.found.title,
        text: &n.found.text,
    };
    insert(c, n.user, n.kind, n.by, n.place, &row, n.at)
}

/// 알림에 적는 페이지, 제목, 글
struct Shown<'a> {
    page: &'a str,
    title: &'a str,
    text: &'a str,
}

fn insert(
    c: &Connection,
    user: i64,
    kind: &str,
    by: Option<i64>,
    place: &str,
    r: &Shown,
    at: &str,
) -> Result<i64> {
    let sql = "INSERT INTO notices (user_id, type, by_user, place, page, title, text, at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
    let id = db::run(
        c,
        sql,
        params![user, kind, by, place, r.page, r.title, r.text, at],
    )?
    .last_insert_rowid;
    if CONFIG.vapid.is_some() {
        let sql = "INSERT INTO pushes (notice_id, subscription_id, due) SELECT ?, id, ? FROM push_subscriptions WHERE user_id = ?";
        let due = now_ms() + CONFIG.push_ms as i64;
        db::run(c, sql, params![id, due, user])?;
    }
    let sql = "DELETE FROM notices WHERE user_id = ? AND id NOT IN (SELECT id FROM notices WHERE user_id = ? ORDER BY id DESC LIMIT ?)";
    db::run(c, sql, params![user, user, KEPT])?;
    Ok(id)
}

/// Pensieve 제안 알림을 적는다. 열린 화면에는 부른 쪽이 쓰기를 마친 뒤 `socket::notice` 로 알린다
pub fn pensieve(
    c: &Connection,
    user: i64,
    by: Option<i64>,
    open: &str,
    title: &str,
    text: &str,
) -> Result<i64> {
    let row = Shown {
        page: open,
        title,
        text,
    };
    insert(c, user, PENSIEVE, by, open, &row, &now_text())
}

/// 화면에 줄 모양. 자리가 아직 있으면 지금의 페이지와 글을 보인다
fn view(now: &Snapshot, names: &spots::Names, r: &Row) -> Value {
    let text = |k: &str| db::text(r, k).unwrap_or("").to_string();
    let place = text("place");
    if r["type"] == PENSIEVE {
        return json!({
            "id": r["id"],
            "type": r["type"],
            "by": r["by_name"],
            "page": null,
            "title": text("title"),
            "spot": null,
            "text": text("text"),
            "at": r["at"],
            "read": !r["read_at"].is_null(),
            "open": place,
        });
    }
    let found = spots::find(now, names, &place);
    // 글은 지웠어도 자리는 있을 수 있다
    let shown = found.as_ref().map(|f| f.text.clone());
    let shown = shown.filter(|t| !t.is_empty()).unwrap_or(text("text"));
    let home = found.as_ref().map(|f| f.page.clone()).or_else(|| {
        let page = text("page");
        now.page(&page).map(|_| page)
    });
    let title = home.as_deref().and_then(|p| now.page(p));
    json!({
        "id": r["id"],
        "type": r["type"],
        "by": r["by_name"],
        "page": home,
        "title": title.map_or(text("title"), |p| p.title.clone()),
        "spot": found.map(|f| f.spot()),
        "text": shown,
        "at": r["at"],
        "read": !r["read_at"].is_null(),
    })
}

const SELECT: &str =
    "SELECT n.*, u.name AS by_name FROM notices n LEFT JOIN users u ON u.id = n.by_user";

fn views(rows: &[Row]) -> Result<Vec<Value>> {
    let now = pending::current().map_err(|e| DbError::msg(e.to_string()))?;
    let names = spots::Names::load()?;
    Ok(rows.iter().map(|r| view(&now, &names, r)).collect())
}

/// 새것부터
pub fn list(user: i64) -> Result<Vec<Value>> {
    let sql = format!("{SELECT} WHERE n.user_id = ? ORDER BY n.id DESC LIMIT ?");
    let rows = db::all(&db::conn(), &sql, params![user, SHOWN])?;
    views(&rows)
}

pub fn one(user: i64, id: i64) -> Result<Option<Value>> {
    let sql = format!("{SELECT} WHERE n.user_id = ? AND n.id = ?");
    let rows = db::all(&db::conn(), &sql, params![user, id])?;
    Ok(views(&rows)?.pop())
}

pub fn unread(c: &Connection, user: i64) -> Result<i64> {
    let sql = "SELECT COUNT(*) AS n FROM notices WHERE user_id = ? AND read_at IS NULL";
    Ok(db::get(c, sql, params![user])?
        .and_then(|r| db::int(&r, "n"))
        .unwrap_or(0))
}

/// `id` 가 없으면 모두 읽은 것으로 한다. 그 사용자의 다른 화면에도 알린다
pub fn read(user: i64, id: Option<i64>) -> Result<i64> {
    let (changed, left) = {
        let c = db::conn();
        let sql = "UPDATE notices SET read_at = datetime('now') WHERE user_id = ? AND read_at IS NULL AND (? IS NULL OR id = ?)";
        let changed = db::run(&c, sql, params![user, id, id])?.changes;
        // 읽은 것은 푸시하지 않는다
        let sql = "DELETE FROM pushes WHERE notice_id IN (SELECT id FROM notices WHERE user_id = ? AND read_at IS NOT NULL)";
        db::run(&c, sql, params![user])?;
        (changed, unread(&c, user)?)
    };
    if changed > 0 {
        socket::notice(user, id.unwrap_or(0));
    }
    Ok(left)
}

fn step() -> std::result::Result<(), Box<dyn std::error::Error + Send + Sync>> {
    mentions::send_due(now_ms())?;
    reminders::tick(&now_text())?;
    Ok(())
}

/// 꺼져 있던 동안의 것부터 알린다
pub fn start() -> Result<()> {
    mentions::catch_up()?;
    tokio::spawn(async {
        loop {
            match tokio::task::spawn_blocking(step).await {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::error!("notices: {e}"),
                Err(e) => tracing::error!("notices: {e}"),
            }
            if let Err(e) = push::send_due(now_ms()) {
                tracing::error!("push: {e}");
            }
            tokio::time::sleep(CHECK).await;
        }
    });
    Ok(())
}
