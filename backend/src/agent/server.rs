use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};
use subtle::ConstantTimeEq;
use tokio::sync::watch;
use tokio::time::timeout;

use super::Options;
use super::claude::{self, Job, Kind};

const MAX_BODY: usize = 4 * 1024 * 1024;
const MAX_EVENTS: usize = 2000;
const STATUS_TIME: Duration = Duration::from_secs(10);

struct Run {
    id: String,
    events: Vec<Value>,
    /// 프로세스가 모두 끝난 뒤의 결과
    result: Option<Value>,
    cancel: watch::Sender<bool>,
    ended: watch::Receiver<bool>,
}

struct Agent {
    options: Options,
    /// 지금 도는 것이나 마지막으로 끝난 것
    run: Mutex<Option<Run>>,
}

type Shared = State<Arc<Agent>>;

impl Agent {
    fn run(&self) -> MutexGuard<'_, Option<Run>> {
        self.run.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn reply(status: u16, v: Value) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (
        status,
        [(header::CONTENT_TYPE, "application/json; charset=utf-8")],
        v.to_string(),
    )
        .into_response()
}

fn allowed(headers: &HeaderMap, token: &str) -> bool {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.as_bytes().strip_prefix(b"Bearer "))
        .is_some_and(|given| given.ct_eq(token.as_bytes()).into())
}

async fn guard(State(a): Shared, req: Request, next: Next) -> Response {
    if !allowed(req.headers(), &a.options.token) {
        return reply(401, json!({ "error": "unauthorized" }));
    }
    next.run(req).await
}

fn job_of(v: &Value) -> Option<Job> {
    let kind = match v["kind"].as_str()? {
        "edit" => Kind::Edit,
        "research" => Kind::Research,
        _ => return None,
    };
    let session = match (kind, v["sessionId"].as_str()) {
        (Kind::Edit, Some(id)) if is_uuid(id) => {
            Some((id.to_string(), v["resume"].as_bool().unwrap_or(false)))
        }
        (Kind::Research, None) => None,
        _ => return None,
    };
    Some(Job {
        kind,
        prompt: v["prompt"].as_str()?.to_string(),
        session,
    })
}

fn is_uuid(s: &str) -> bool {
    s.len() == 36
        && s.bytes().enumerate().all(|(i, b)| match i {
            8 | 13 | 18 | 23 => b == b'-',
            _ => b.is_ascii_hexdigit(),
        })
}

async fn start(State(a): Shared, body: Body) -> Response {
    let Ok(bytes) = to_bytes(body, MAX_BODY).await else {
        return reply(413, json!({ "error": "too_large" }));
    };
    let Some(job) = serde_json::from_slice(&bytes)
        .ok()
        .as_ref()
        .and_then(job_of)
    else {
        return reply(400, json!({ "error": "invalid_request" }));
    };
    let mut slot = a.run();
    if slot.as_ref().is_some_and(|r| r.result.is_none()) {
        return reply(409, json!({ "error": "busy" }));
    }
    let mut b = [0u8; 8];
    rand::fill(&mut b[..]);
    let id = hex::encode(b);
    let (cancel, cancelled) = watch::channel(false);
    let (end, ended) = watch::channel(false);
    *slot = Some(Run {
        id: id.clone(),
        events: vec![],
        result: None,
        cancel,
        ended,
    });
    drop(slot);
    let agent = a.clone();
    tokio::spawn(async move {
        let out = claude::run(&agent.options, job, cancelled, |e| {
            if let Some(r) = agent.run().as_mut().filter(|r| r.events.len() < MAX_EVENTS) {
                r.events.push(e);
            }
        })
        .await;
        let result = match out {
            Ok(v) => json!({ "ok": true, "output": v }),
            Err(f) => json!({ "ok": false, "error": f.as_str() }),
        };
        if let Some(r) = agent.run().as_mut() {
            r.result = Some(result);
        }
        let _ = end.send(true);
    });
    reply(201, json!({ "id": id }))
}

async fn poll(State(a): Shared, Path(id): Path<String>, req: Request) -> Response {
    let after = req
        .uri()
        .query()
        .and_then(|q| q.strip_prefix("after="))
        .and_then(|n| n.parse::<usize>().ok())
        .unwrap_or(0);
    let slot = a.run();
    let Some(r) = slot.as_ref().filter(|r| r.id == id) else {
        return reply(404, json!({ "error": "not_found" }));
    };
    let events = r.events.get(after..).unwrap_or_default();
    reply(200, json!({ "events": events, "result": r.result }))
}

/// 프로세스가 모두 끝난 뒤에 답한다. `current` 는 무엇이든 지금 도는 것
async fn cancel(State(a): Shared, Path(id): Path<String>) -> Response {
    let ended = {
        let slot = a.run();
        let Some(r) = slot.as_ref().filter(|r| id == "current" || r.id == id) else {
            return reply(200, json!({ "ok": true }));
        };
        let _ = r.cancel.send(true);
        r.ended.clone()
    };
    wait_end(ended).await;
    reply(200, json!({ "ok": true }))
}

async fn wait_end(mut ended: watch::Receiver<bool>) {
    let _ = ended.wait_for(|e| *e).await;
}

async fn status(State(a): Shared) -> Response {
    let out = timeout(
        STATUS_TIME,
        claude::command(&a.options)
            .args(["auth", "status"])
            .stdin(std::process::Stdio::null())
            .output(),
    )
    .await;
    let Ok(Ok(out)) = out else {
        return reply(503, json!({ "error": "unavailable" }));
    };
    match serde_json::from_slice::<Value>(&out.stdout) {
        Ok(v) if v["loggedIn"].is_boolean() => reply(200, json!({ "loggedIn": v["loggedIn"] })),
        _ => reply(503, json!({ "error": "unavailable" })),
    }
}

pub async fn serve(
    options: Options,
    stop: impl Future<Output = ()> + Send + 'static,
) -> std::io::Result<()> {
    let listener = tokio::net::TcpListener::bind(("0.0.0.0", options.port)).await?;
    tracing::info!("Agent listening at port {}", options.port);
    let agent = Arc::new(Agent {
        options,
        run: Mutex::new(None),
    });
    let app = Router::new()
        .route("/run", post(start))
        .route("/run/{id}", get(poll))
        .route("/run/{id}/cancel", post(cancel))
        .route("/status", get(status))
        .layer(middleware::from_fn_with_state(agent.clone(), guard))
        .with_state(agent.clone());
    axum::serve(listener, app)
        .with_graceful_shutdown(stop)
        .await?;
    // 도는 것을 끝내고 나간다
    let ended = agent.run().as_ref().map(|r| {
        let _ = r.cancel.send(true);
        r.ended.clone()
    });
    if let Some(e) = ended {
        wait_end(e).await;
    }
    Ok(())
}
