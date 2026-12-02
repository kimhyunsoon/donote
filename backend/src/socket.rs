//! 바뀐 페이지와 블럭을 열린 화면에 알린다. 내용은 싣지 않고 화면이 API 로 다시 읽는다.
//! 서버에서 화면으로만 보낸다
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use axum::extract::ws::rejection::WebSocketUpgradeRejection;
use axum::extract::ws::{CloseFrame, Message, Utf8Bytes, WebSocket, WebSocketUpgrade};
use axum::http::{HeaderMap, HeaderName, Uri, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{MethodRouter, get};
use serde_json::json;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::{broadcast, watch};
use tokio::time::{Instant, MissedTickBehavior, interval_at, timeout};

use crate::config::CONFIG;
use crate::core::app::{App, handle};
use crate::core::session;
use crate::docs::notice::Notice;

/// 이보다 밀린 기기는 끊는다. 다시 이어지면 모두 새로 읽는다
const BACKLOG: usize = 256;
const SEND: Duration = Duration::from_secs(5);
const CLOSE: Duration = Duration::from_secs(1);
/// 화면은 보내는 것이 없다
const MAX_INCOMING: usize = 4096;
const MAX_TAB: usize = 40;

const GOING_AWAY: u16 = 1001;
const TOO_SLOW: u16 = 1013;
/// 화면은 이 값을 보면 다시 잇지 않고 로그인을 확인한다
const SIGNED_OUT: u16 = 4401;

/// 이어져 있음을 화면이 아는 글
const ALIVE: Utf8Bytes = Utf8Bytes::from_static("{}");

enum Event {
    /// 고친 탭에는 보내지 않는다
    Changed {
        tab: Option<String>,
        texts: Vec<Utf8Bytes>,
    },
    /// 이 사용자의 알림
    Notice { user: i64, text: Utf8Bytes },
    /// 요청의 상태나 하던 일, 사용자 이름처럼 모든 화면에 알릴 것
    All(Utf8Bytes),
    /// 끝난 세션이 있다
    Sessions,
}

static EVENTS: LazyLock<broadcast::Sender<Arc<Event>>> =
    LazyLock::new(|| broadcast::channel(BACKLOG).0);

/// 저장한 뒤에 부른다. 받는 쪽을 기다리지 않는다
pub fn notify(tab: Option<&str>, notices: &[Notice]) {
    if notices.is_empty() {
        return;
    }
    let texts = notices.iter().map(|n| n.text().into()).collect();
    let tab = tab.map(String::from);
    let _ = EVENTS.send(Arc::new(Event::Changed { tab, texts }));
}

/// 새 알림이나 읽은 알림. 0 은 모두
pub fn notice(user: i64, id: i64) {
    let text = json!({ "notice": id }).to_string().into();
    let _ = EVENTS.send(Arc::new(Event::Notice { user, text }));
}

pub fn job(id: i64) {
    let text = json!({ "job": id }).to_string().into();
    let _ = EVENTS.send(Arc::new(Event::All(text)));
}

/// 사용자 이름이 바뀌었다
pub fn users() {
    let text = Utf8Bytes::from_static(r#"{"users":true}"#);
    let _ = EVENTS.send(Arc::new(Event::All(text)));
}

/// 세션을 끝낸 뒤에 부른다
pub fn sessions_changed() {
    let _ = EVENTS.send(Arc::new(Event::Sessions));
}

pub fn route(app: Arc<App>, stop: watch::Receiver<bool>) -> MethodRouter {
    let rest = app.clone();
    get(
        move |uri: Uri,
              headers: HeaderMap,
              ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>| {
            std::future::ready(connect(app.clone(), stop.clone(), uri, headers, ws))
        },
    )
    .fallback(move |req| handle(rest.clone(), req))
}

fn refuse(status: u16, code: &str) -> Response {
    tracing::info!("socket refused: {code}");
    let body = json!({ "error": code }).to_string();
    let kind = [(header::CONTENT_TYPE, "application/json; charset=utf-8")];
    let status = axum::http::StatusCode::from_u16(status).unwrap_or_default();
    (status, kind, body).into_response()
}

fn connect(
    app: Arc<App>,
    stop: watch::Receiver<bool>,
    uri: Uri,
    headers: HeaderMap,
    ws: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Response {
    if !same_origin(&headers) {
        return refuse(403, "forbidden");
    }
    let Some(who) = Who::new(app, &headers) else {
        return refuse(401, "unauthorized");
    };
    let Ok(ws) = ws else {
        return refuse(400, "invalid_request");
    };
    let tab = uri
        .query()
        .and_then(|q| q.split('&').find_map(|p| p.strip_prefix("tab=")))
        .and_then(tab_id);
    // 이어진 뒤의 변경을 빠뜨리지 않게 답하기 전부터 받는다
    let events = EVENTS.subscribe();
    ws.max_message_size(MAX_INCOMING)
        .max_frame_size(MAX_INCOMING)
        .on_upgrade(move |socket| run(socket, who, tab, events, stop))
}

/// 탭마다 다른 값
pub fn tab_id(s: &str) -> Option<String> {
    let fits = !s.is_empty() && s.len() <= MAX_TAB && s.bytes().all(|b| b.is_ascii_alphanumeric());
    fits.then(|| s.to_string())
}

/// 하나뿐인 값
fn only(headers: &HeaderMap, name: HeaderName) -> Option<&str> {
    let mut all = headers.get_all(name).iter();
    let first = all.next()?.to_str().ok()?;
    all.next().is_none().then_some(first)
}

/// 이 주소에서 연 화면인지
fn same_origin(headers: &HeaderMap) -> bool {
    let (Some(origin), Some(host)) = (
        only(headers, header::ORIGIN),
        only(headers, header::HOST).filter(|h| !h.is_empty()),
    ) else {
        return false;
    };
    let forwarded = headers
        .get("x-forwarded-proto")
        .and_then(|v| v.to_str().ok())
        .map(|p| p.split(',').next().unwrap_or("").trim());
    let scheme = if forwarded == Some("https") {
        "https"
    } else {
        "http"
    };
    origin.eq_ignore_ascii_case(&format!("{scheme}://{host}"))
}

struct Who {
    app: Arc<App>,
    cookie: String,
    user: i64,
}

impl Who {
    fn new(app: Arc<App>, headers: &HeaderMap) -> Option<Who> {
        let parts: Vec<&str> = headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .collect();
        let cookie = session::cookie_value(Some(&parts.join("; ")))?;
        let user = user_of(&app, &cookie)?;
        Some(Who { app, cookie, user })
    }

    /// 이을 때의 세션이 아직 그대로인지
    fn signed_in(&self) -> bool {
        user_of(&self.app, &self.cookie) == Some(self.user)
    }
}

fn user_of(app: &App, cookie: &str) -> Option<i64> {
    match session::load(&app.session, Some(cookie)) {
        Ok(s) => s.user_id(),
        Err(e) => {
            tracing::error!("socket session: {}", e.0);
            None
        }
    }
}

async fn run(
    mut socket: WebSocket,
    who: Who,
    tab: Option<String>,
    mut events: broadcast::Receiver<Arc<Event>>,
    mut stop: watch::Receiver<bool>,
) {
    if !send(&mut socket, Message::Text(ALIVE)).await {
        return;
    }
    let period = Duration::from_secs(CONFIG.socket_seconds.max(1));
    let mut beat = interval_at(Instant::now() + period, period);
    beat.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let mut heard = true;
    loop {
        tokio::select! {
            () = stopped(&mut stop) => return close(socket, GOING_AWAY).await,
            got = socket.recv() => match got {
                Some(Ok(Message::Close(_)) | Err(_)) | None => return,
                Some(Ok(_)) => heard = true,
            },
            event = events.recv() => {
                let event = match event {
                    Ok(e) => e,
                    Err(RecvError::Lagged(_)) => return close(socket, TOO_SLOW).await,
                    Err(RecvError::Closed) => return close(socket, GOING_AWAY).await,
                };
                if !who.signed_in() {
                    return close(socket, SIGNED_OUT).await;
                }
                let texts = match event.as_ref() {
                    Event::Changed { tab: from, .. } if from.is_some() && *from == tab => continue,
                    Event::Changed { texts, .. } => texts.as_slice(),
                    Event::Notice { user, .. } if *user != who.user => continue,
                    Event::Notice { text, .. } | Event::All(text) => std::slice::from_ref(text),
                    Event::Sessions => continue,
                };
                for text in texts {
                    if !send(&mut socket, Message::Text(text.clone())).await {
                        return;
                    }
                }
            }
            _ = beat.tick() => {
                if !heard {
                    return;
                }
                heard = false;
                if !who.signed_in() {
                    return close(socket, SIGNED_OUT).await;
                }
                // 화면의 코드는 ping 을 볼 수 없어 글도 함께 보낸다
                let ping = send(&mut socket, Message::Ping(Default::default())).await;
                if !ping || !send(&mut socket, Message::Text(ALIVE)).await {
                    return;
                }
            }
        }
    }
}

async fn stopped(stop: &mut watch::Receiver<bool>) {
    let _ = stop.wait_for(|s| *s).await;
}

/// 받지 않는 기기를 기다리다 멈추지 않는다
async fn send(socket: &mut WebSocket, m: Message) -> bool {
    matches!(timeout(SEND, socket.send(m)).await, Ok(Ok(())))
}

async fn close(mut socket: WebSocket, code: u16) {
    let frame = CloseFrame {
        code,
        reason: Utf8Bytes::default(),
    };
    let _ = timeout(CLOSE, async {
        if socket.send(Message::Close(Some(frame))).await.is_ok() {
            while let Some(Ok(_)) = socket.recv().await {}
        }
    })
    .await;
}
