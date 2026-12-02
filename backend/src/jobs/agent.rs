//! donote-agent 를 부르는 쪽
use std::time::Duration;

use bytes::Bytes;
use http_body_util::{BodyExt, Full, Limited};
use hyper::Request;
use hyper::client::conn::http1;
use hyper_util::rt::TokioIo;
use serde_json::{Value, json};
use tokio::net::TcpStream;
use tokio::time::timeout;

use crate::config::CONFIG;
use crate::core::db;

const CALL_TIME: Duration = Duration::from_secs(20);
const MAX_REPLY: usize = 32 * 1024 * 1024;

type Error = Box<dyn std::error::Error + Send + Sync>;

async fn send(method: &str, path: &str, body: Option<Value>) -> Result<(u16, Value), Error> {
    let token = CONFIG.agent_token.as_deref().ok_or("no agent token")?;
    let url = CONFIG.agent_url.trim_end_matches('/');
    let host = url.strip_prefix("http://").ok_or("agent url")?;
    let stream = TcpStream::connect(host).await?;
    let (mut sender, conn) = http1::handshake(TokioIo::new(stream)).await?;
    tokio::spawn(conn);
    let bytes = body.map_or_else(Bytes::new, |b| Bytes::from(b.to_string()));
    let req = Request::builder()
        .method(method)
        .uri(path)
        .header("host", host)
        .header("authorization", format!("Bearer {token}"))
        .body(Full::new(bytes))?;
    let res = sender.send_request(req).await?;
    let status = res.status().as_u16();
    let bytes = Limited::new(res.into_body(), MAX_REPLY)
        .collect()
        .await?
        .to_bytes();
    Ok((status, serde_json::from_slice(&bytes)?))
}

async fn call(method: &str, path: &str, body: Option<Value>) -> Result<(u16, Value), Error> {
    timeout(CALL_TIME, send(method, path, body)).await?
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Edit,
    Research,
}

/// 실행 번호. 실행기가 다른 것을 돌리고 있으면 None
pub async fn start(
    kind: Kind,
    prompt: &str,
    session: Option<(&str, bool)>,
) -> Result<Option<String>, Error> {
    let kind = match kind {
        Kind::Edit => "edit",
        Kind::Research => "research",
    };
    let mut body = json!({ "kind": kind, "prompt": prompt });
    if let Some((id, resume)) = session {
        body["sessionId"] = json!(id);
        body["resume"] = json!(resume);
    }
    let (status, v) = call("POST", "/run", Some(body)).await?;
    match (status, v["id"].as_str()) {
        (201, Some(id)) => Ok(Some(id.to_string())),
        (409, _) => Ok(None),
        _ => Err(format!("agent answered {status}").into()),
    }
}

/// 실행기가 모르는 번호면 None
pub async fn poll(id: &str, after: usize) -> Result<Option<Value>, Error> {
    match call("GET", &format!("/run/{id}?after={after}"), None).await? {
        (200, v) => Ok(Some(v)),
        (404, _) => Ok(None),
        (status, _) => Err(format!("agent answered {status}").into()),
    }
}

/// 돌고 있는 것을 끝낸다. 돌아온 뒤에는 아무도 사본을 쓰지 않는다
pub async fn cancel() -> Result<(), Error> {
    match call("POST", "/run/current/cancel", None).await? {
        (200, _) => Ok(()),
        (status, _) => Err(format!("agent answered {status}").into()),
    }
}

pub async fn logged_in() -> Result<bool, Error> {
    let (status, v) = call("GET", "/status", None).await?;
    v["loggedIn"]
        .as_bool()
        .ok_or_else(|| format!("agent answered {status}").into())
}

/// 요청이 Claude 로그인 문제로 실패했다. 로그인 정보가 남아 있어도 만료된 것은 실행해야 알 수 있다
pub fn login_failed() {
    let sql = "INSERT INTO claude_login (id, at) VALUES (1, datetime('now')) ON CONFLICT (id) DO UPDATE SET at = excluded.at";
    if let Err(e) = db::run(&db::conn(), sql, &[]) {
        tracing::error!("claude login: {}", e.0);
    }
}

/// 요청이 Claude 를 통과했다
pub fn login_passed() {
    if let Err(e) = db::run(&db::conn(), "DELETE FROM claude_login", &[]) {
        tracing::error!("claude login: {}", e.0);
    }
}

pub fn login_lost() -> db::Result<bool> {
    Ok(db::get(&db::conn(), "SELECT 1 AS n FROM claude_login", &[])?.is_some())
}
