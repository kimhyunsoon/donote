//! 닫힌 기기에 보내는 푸시
use std::time::Duration;

use serde_json::{Value, json};

use super::unread;
use crate::config::CONFIG;
use crate::core::db::{self, Result, Row};
use crate::core::{config, webpush};
use crate::{params, pending};

/// 보내는 동안 다시 꺼내지 않는 시간(ms)
const HOLD: i64 = 90_000;
/// 다시 보내는 간격(ms)
const AGAIN: [i64; 4] = [10_000, 60_000, 300_000, 900_000];
const AT_ONCE: i64 = 20;
const TIME: Duration = Duration::from_secs(60);
const MAX_TEXT: usize = 2000;

/// 화면이 준 구독. 모양이 틀리면 None
pub fn parse(v: &Value) -> Option<(String, String, String)> {
    let text = |v: &Value| {
        v.as_str()
            .filter(|s| !s.is_empty() && s.len() <= MAX_TEXT)
            .map(String::from)
    };
    let endpoint = text(&v["endpoint"])?;
    let known = endpoint.strip_prefix("https://").is_some_and(known_service);
    if !known && (config::production() || !endpoint.starts_with("http://")) {
        return None;
    }
    Some((
        endpoint,
        text(&v["keys"]["p256dh"])?,
        text(&v["keys"]["auth"])?,
    ))
}

/// 브라우저들이 주는 푸시 서비스의 호스트
const SERVICES: &[&str] = &[
    "fcm.googleapis.com",
    "jmt17.google.com",
    "updates.push.services.mozilla.com",
    ".push.services.mozilla.com",
    ".push.apple.com",
    ".notify.windows.com",
];

/// `https://` 뒤의 주소가 알려진 푸시 서비스인가. 점으로 시작하는 것은 그 아래 호스트다
fn known_service(rest: &str) -> bool {
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let host = rest[..end].to_ascii_lowercase();
    if host.is_empty()
        || !host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-')
    {
        return false;
    }
    SERVICES.iter().any(|s| match s.strip_prefix('.') {
        Some(_) => host.ends_with(s) && host.len() > s.len(),
        None => host == *s,
    })
}

/// 같은 기기를 다른 사용자가 쓰면 그 사용자의 것이 된다
pub fn subscribe(user: i64, s: &(String, String, String)) -> Result<()> {
    let sql = "INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth) VALUES (?, ?, ?, ?) ON CONFLICT (endpoint) DO UPDATE SET user_id = excluded.user_id, p256dh = excluded.p256dh, auth = excluded.auth";
    let c = db::conn();
    db::run(
        &c,
        sql,
        params![user, s.0.as_str(), s.1.as_str(), s.2.as_str()],
    )?;
    // 앞선 사용자의 알림은 보내지 않는다
    let sql = "DELETE FROM pushes WHERE subscription_id = (SELECT id FROM push_subscriptions WHERE endpoint = ?) AND notice_id IN (SELECT id FROM notices WHERE user_id <> ?)";
    db::run(&c, sql, params![s.0.as_str(), user])?;
    Ok(())
}

pub fn unsubscribe(user: i64, endpoint: &str) -> Result<()> {
    let sql = "DELETE FROM push_subscriptions WHERE user_id = ? AND endpoint = ?";
    db::run(&db::conn(), sql, params![user, endpoint])?;
    Ok(())
}

pub fn subscribed(user: i64, endpoint: &str) -> Result<bool> {
    let sql = "SELECT id FROM push_subscriptions WHERE user_id = ? AND endpoint = ?";
    Ok(db::get(&db::conn(), sql, params![user, endpoint])?.is_some())
}

/// 이 기기의 화면에서 이미 봤다
pub fn seen(user: i64, notice: i64, endpoint: &str) -> Result<()> {
    let sql = "DELETE FROM pushes WHERE notice_id = ? AND subscription_id IN (SELECT id FROM push_subscriptions WHERE user_id = ? AND endpoint = ?)";
    db::run(&db::conn(), sql, params![notice, user, endpoint])?;
    Ok(())
}

/// 앞에 있던 앱에서 봤다. 남의 알림이면 아무것도 지우지 않는다
pub fn seen_all(user: i64, notice: i64) -> Result<()> {
    let sql = "DELETE FROM pushes WHERE notice_id = (SELECT id FROM notices WHERE id = ? AND user_id = ?)";
    db::run(&db::conn(), sql, params![notice, user])?;
    Ok(())
}

const DUE: &str = "SELECT p.notice_id, p.subscription_id, p.tries, s.endpoint, s.p256dh, s.auth, n.user_id, n.type, n.by_user, n.title, n.text, n.place FROM pushes p JOIN push_subscriptions s ON s.id = p.subscription_id JOIN notices n ON n.id = p.notice_id WHERE p.due <= ? ORDER BY p.due LIMIT ?";

/// 때가 된 것을 꺼내 따로 보낸다
pub fn send_due(ms: i64) -> Result<()> {
    let Some(vapid) = &CONFIG.vapid else {
        return Ok(());
    };
    let rows = db::all(&db::conn(), DUE, params![ms, AT_ONCE])?;
    if rows.is_empty() {
        return Ok(());
    }
    let now = pending::current().ok();
    for r in rows {
        // 그사이 글을 마저 썼을 수 있다. Pensieve 알림은 페이지 자리가 없다
        let pensieve = db::text(&r, "type") == Some(super::PENSIEVE);
        let found = now.as_ref().filter(|_| !pensieve).and_then(|s| {
            let names = super::spots::Names::load().ok()?;
            super::spots::find(s, &names, db::text(&r, "place")?)
        });
        let body = {
            let c = db::conn();
            let sql = "UPDATE pushes SET due = ? WHERE notice_id = ? AND subscription_id = ?";
            let key = [int(&r, "notice_id"), int(&r, "subscription_id")];
            db::run(&c, sql, params![ms + HOLD, key[0], key[1]])?;
            let mut p = payload(&c, &r)?;
            if let Some(f) = found {
                p.title = f.title;
                if !f.text.is_empty() {
                    p.line = f.text;
                }
            }
            p
        };
        tokio::spawn(deliver(vapid, r, body.text()));
    }
    Ok(())
}

fn int(r: &Row, k: &str) -> i64 {
    db::int(r, k).unwrap_or(0)
}

struct Payload {
    id: i64,
    remind: bool,
    pensieve: bool,
    by: Option<String>,
    title: String,
    line: String,
    unread: i64,
}

impl Payload {
    fn text(&self) -> String {
        if self.pensieve {
            return json!({ "id": self.id, "title": self.title, "body": self.line, "unread": self.unread })
                .to_string();
        }
        let head = match (&self.by, self.remind) {
            (_, true) => "리마인더".to_string(),
            (Some(name), _) => format!("{name} 님의 멘션"),
            (None, _) => "멘션".to_string(),
        };
        let page = if self.title.is_empty() {
            "제목 없음"
        } else {
            &self.title
        };
        let body = if self.line.is_empty() {
            page.to_string()
        } else {
            format!("{}\n{page}", self.line)
        };
        json!({ "id": self.id, "title": head, "body": body, "unread": self.unread }).to_string()
    }
}

fn payload(c: &rusqlite::Connection, r: &Row) -> Result<Payload> {
    let text = |k: &str| db::text(r, k).unwrap_or("").to_string();
    let by = match db::int(r, "by_user") {
        Some(id) => crate::users::name(c, id)?,
        None => None,
    };
    Ok(Payload {
        id: int(r, "notice_id"),
        remind: text("type") == "remind",
        pensieve: text("type") == super::PENSIEVE,
        by,
        title: text("title"),
        line: text("text"),
        unread: unread(c, int(r, "user_id"))?,
    })
}

async fn deliver(vapid: &'static webpush::Vapid, r: Row, body: String) {
    let get = |k: &str| db::text(&r, k).unwrap_or("").to_string();
    let (endpoint, p256dh, auth) = (get("endpoint"), get("p256dh"), get("auth"));
    let sub = webpush::Subscription {
        endpoint: &endpoint,
        p256dh: &p256dh,
        auth: &auth,
    };
    let sent = tokio::time::timeout(TIME, webpush::send(vapid, &sub, &body)).await;
    let status = match &sent {
        Ok(Ok(_)) => None,
        Ok(Err(e)) => Some(e.status.unwrap_or(0)),
        Err(_) => Some(0),
    };
    if let Err(e) = ended(&r, status) {
        tracing::error!("push: {e}");
    }
}

/// 끝난 구독은 지운다. `failed` 는 실패한 응답의 상태
fn ended(r: &Row, failed: Option<u16>) -> Result<()> {
    let (notice, sub) = (int(r, "notice_id"), int(r, "subscription_id"));
    let c = db::conn();
    if let Some(404 | 410) = failed {
        let sql = "DELETE FROM push_subscriptions WHERE id = ? AND endpoint = ?";
        db::run(&c, sql, params![sub, db::text(r, "endpoint").unwrap_or("")])?;
        return Ok(());
    }
    let tries = int(r, "tries");
    let wait = usize::try_from(tries).ok().and_then(|n| AGAIN.get(n));
    match (failed, wait) {
        (Some(status), Some(wait)) => {
            tracing::warn!("push failed ({status})");
            let sql =
                "UPDATE pushes SET due = ?, tries = ? WHERE notice_id = ? AND subscription_id = ?";
            db::run(
                &c,
                sql,
                params![super::now_ms() + wait, tries + 1, notice, sub],
            )?;
        }
        _ => {
            let sql = "DELETE FROM pushes WHERE notice_id = ? AND subscription_id = ?";
            db::run(&c, sql, params![notice, sub])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(endpoint: &str) -> Value {
        json!({ "endpoint": endpoint, "keys": { "p256dh": "k", "auth": "a" } })
    }

    #[test]
    fn known_services_only() {
        for ok in [
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://jmt17.google.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/abc",
            "https://web.push.apple.com/QK9",
            "https://WEB.push.apple.com/QK9",
            "https://wns2-bl2p.notify.windows.com/w/?token=abc",
        ] {
            assert!(parse(&sub(ok)).is_some(), "{ok}");
        }
        for bad in [
            "https://example.com/push",
            "https://fcm.googleapis.com.example.com/x",
            "https://a.jmt17.google.com/x",
            "https://jmt17.google.com.example.com/x",
            "https://fcm.googleapis.com@example.com/x",
            "https://user@fcm.googleapis.com/x",
            "https://fcm.googleapis.com:8443/x",
            "https://push.apple.com/x",
            "https://evilpush.apple.com/x",
            "https://notify.windows.com.evil/x",
            "https://10.0.0.1/x",
            "https:///x",
            "ftp://fcm.googleapis.com/x",
        ] {
            assert!(parse(&sub(bad)).is_none(), "{bad}");
        }
    }
}
