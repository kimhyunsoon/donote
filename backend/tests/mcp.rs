use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::server;
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const MODERN: &str = "2026-07-28";

async fn send(
    app: &Arc<App>,
    method: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> Response<Body> {
    let mut b = Request::builder().method(method).uri("/api/mcp");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let body = match body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let (_stop, rx) = watch::channel(false);
    server::router(app.clone(), rx)
        .oneshot(b.body(body).unwrap())
        .await
        .unwrap()
}

/// 세션으로 부르는 API. 상태와 본문
async fn api(
    app: &Arc<App>,
    method: &str,
    path: &str,
    cookie: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, cookie);
    let body = match body {
        Some(v) => {
            b = b.header(header::CONTENT_TYPE, "application/json");
            Body::from(v.to_string())
        }
        None => Body::empty(),
    };
    let (_stop, rx) = watch::channel(false);
    let res = server::router(app.clone(), rx)
        .oneshot(b.body(body).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &Arc<App>, username: &str) -> String {
    let (_stop, rx) = watch::channel(false);
    let body = json!({ "username": username, "password": "secret-pw" }).to_string();
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    let res = server::router(app.clone(), rx).oneshot(req).await.unwrap();
    assert_eq!(res.status(), 200);
    let v = res.headers()[header::SET_COOKIE].to_str().unwrap();
    v.split(';').next().unwrap().to_string()
}

/// 로그를 모아 두는 곳
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// 상태, 본문. 어떤 응답도 쿠키를 내지 않는다
async fn rpc(app: &Arc<App>, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
    let res = send(app, "POST", headers, Some(body)).await;
    assert!(res.headers().get(header::SET_COOKIE).is_none());
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn modern(method: &str, id: u32, params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn mcp_connects() {
    let dir = std::env::temp_dir().join(format!("donote-mcp-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    let log = Captured::default();
    let writer = log.clone();
    tracing::subscriber::set_global_default(
        tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish(),
    )
    .unwrap();
    let app = Arc::new(bootstrap::app().await.unwrap());
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES ('other', ?, 'other')",
        params![password::hash_sync("secret-pw")],
    )
    .unwrap();
    let mine = login(&app, "tester").await;
    let theirs = login(&app, "other").await;

    // 키는 로그인한 사람만 만들고, 이름과 범위가 맞아야 한다
    let res = send(&app, "GET", &[], None).await;
    assert_eq!(res.status(), 405);
    let (status, _) = api(&app, "GET", "/api/mcp/keys", "sid=none", None).await;
    assert_eq!(status, 401);
    for bad in [
        json!({ "name": " ", "scopes": ["pages:read"] }),
        json!({ "name": "a", "scopes": [] }),
        json!({ "name": "a", "scopes": ["pages:read", "admin"] }),
        json!({ "name": "a", "scopes": "pages:read" }),
    ] {
        let (status, _) = api(&app, "POST", "/api/mcp/keys", &mine, Some(bad)).await;
        assert_eq!(status, 400);
    }
    let make = |name: &str, scopes: Value| json!({ "name": name, "scopes": scopes });
    let (status, made) = api(
        &app,
        "POST",
        "/api/mcp/keys",
        &mine,
        Some(make(" 노트북 ", json!(["pages:write"]))),
    )
    .await;
    assert_eq!(status, 200);
    let secret = made["secret"].as_str().unwrap().to_string();
    let key_id = made["key"]["id"].as_i64().unwrap();
    assert!(secret.starts_with("dn_"));
    assert_eq!(made["key"]["name"], "노트북");
    assert_eq!(made["key"]["scopes"], json!(["pages:read", "pages:write"]));
    assert_eq!(made["key"]["prefix"], secret[..8]);
    assert!(made["key"].get("hash").is_none());
    assert!(made["key"]["last_used_at"].is_null());
    let (_, memory) = api(
        &app,
        "POST",
        "/api/mcp/keys",
        &mine,
        Some(make("기억만", json!(["pensieve:write"]))),
    )
    .await;
    let memory_secret = memory["secret"].as_str().unwrap().to_string();
    assert_eq!(
        memory["key"]["scopes"],
        json!(["pensieve:read", "pensieve:write"])
    );

    // 목록에는 키 글과 해시가 없고, 다른 계정의 키는 보이지도 지워지지도 않는다
    let (_, list) = api(&app, "GET", "/api/mcp/keys", &mine, None).await;
    let list = list["keys"].as_array().unwrap().clone();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0]["name"], "기억만");
    assert!(!list.iter().any(|k| k.to_string().contains(&secret[8..])));
    let (_, list) = api(&app, "GET", "/api/mcp/keys", &theirs, None).await;
    assert_eq!(list["keys"], json!([]));
    let (status, _) = api(
        &app,
        "DELETE",
        &format!("/api/mcp/keys/{key_id}"),
        &theirs,
        None,
    )
    .await;
    assert_eq!(status, 404);

    let auth = format!("Bearer {secret}");
    let auth = [("authorization", auth.as_str())];

    // 키가 없거나 틀리면 401
    let list = json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/list" });
    for h in [vec![], vec![("authorization", "Bearer wrong")]] {
        let res = send(&app, "POST", &h, Some(list.clone())).await;
        assert_eq!(res.status(), 401);
        assert_eq!(res.headers()["www-authenticate"], "Bearer");
    }

    // initialize 로 여는 클라이언트: 아는 판은 그대로, 모르는 판이면 가장 새 판
    for (asked, chosen) in [("2025-06-18", "2025-06-18"), ("2024-11-05", "2025-11-25")] {
        let init = json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize",
            "params": { "protocolVersion": asked, "capabilities": {}, "clientInfo": { "name": "t", "version": "1" } } });
        let (status, body) = rpc(&app, &auth, init).await;
        assert_eq!(status, 200);
        assert_eq!(body["result"]["protocolVersion"], chosen);
        assert_eq!(body["result"]["capabilities"], json!({ "tools": {} }));
    }
    let note = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
    let res = send(&app, "POST", &auth, Some(note)).await;
    assert_eq!(res.status(), 202);
    assert!(
        axum::body::to_bytes(res.into_body(), 1024)
            .await
            .unwrap()
            .is_empty()
    );
    let (status, body) = rpc(&app, &auth, list.clone()).await;
    assert_eq!(status, 200);
    assert_eq!(body["result"]["tools"][0]["name"], "pages_tree");
    assert!(body["result"].get("resultType").is_none());

    // 요청마다 판을 싣는 클라이언트
    let (status, body) = rpc(&app, &auth, modern("server/discover", 2, json!({}))).await;
    assert_eq!(status, 200);
    assert_eq!(body["result"]["resultType"], "complete");
    assert_eq!(body["result"]["supportedVersions"][0], MODERN);
    assert_eq!(body["result"]["cacheScope"], "private");
    let call = modern(
        "tools/call",
        3,
        json!({ "name": "pages_tree", "arguments": {} }),
    );
    let (status, body) = rpc(&app, &auth, call).await;
    assert_eq!(status, 200);
    let r = &body["result"];
    assert_eq!(r["resultType"], "complete");
    assert_eq!(r["isError"], false);
    assert!(r["structuredContent"]["nodes"].is_array());
    let text: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, r["structuredContent"]);

    let call = modern("tools/call", 4, json!({ "name": "nope", "arguments": {} }));
    let (_, body) = rpc(&app, &auth, call).await;
    assert_eq!(body["error"]["code"], -32602);
    let (status, body) = rpc(&app, &auth, modern("resources/list", 5, json!({}))).await;
    assert_eq!((status, &body["error"]["code"]), (404, &json!(-32601)));

    // 모르는 판은 지원하는 판을 알려 준다
    let mut old = modern("tools/list", 6, json!({}));
    old["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] = json!("1900-01-01");
    let (status, body) = rpc(&app, &auth, old).await;
    assert_eq!(status, 400);
    assert_eq!(body["error"]["code"], -32022);
    assert_eq!(body["error"]["data"]["requested"], "1900-01-01");
    let mut bare = modern("tools/list", 7, json!({}));
    bare["params"]["_meta"]
        .as_object_mut()
        .unwrap()
        .remove("io.modelcontextprotocol/clientCapabilities");
    let (status, body) = rpc(&app, &auth, bare).await;
    assert_eq!((status, &body["error"]["code"]), (400, &json!(-32602)));

    // 범위 밖의 도구는 목록에 없고 불러도 거절한다
    let memory_auth = format!("Bearer {memory_secret}");
    let memory_auth = [("authorization", memory_auth.as_str())];
    let (status, body) = rpc(&app, &memory_auth, modern("tools/list", 8, json!({}))).await;
    assert_eq!(status, 200);
    assert_eq!(body["result"]["tools"], json!([]));
    let call = modern(
        "tools/call",
        9,
        json!({ "name": "pages_tree", "arguments": {} }),
    );
    let (_, body) = rpc(&app, &memory_auth, call).await;
    assert_eq!(body["error"]["code"], -32602);
    assert!(body.get("result").is_none());

    // 범위를 바꾸면 같은 키로 바로 그 도구를 쓴다. 남의 키와 틀린 범위는 바꾸지 못한다
    let memory_id = memory["key"]["id"].as_i64().unwrap();
    let path = format!("/api/mcp/keys/{memory_id}/scopes");
    let (status, _) = api(
        &app,
        "POST",
        &path,
        &theirs,
        Some(json!({ "scopes": ["pages:read"] })),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = api(&app, "POST", &path, &mine, Some(json!({ "scopes": [] }))).await;
    assert_eq!(status, 400);
    let (status, body) = api(
        &app,
        "POST",
        &path,
        &mine,
        Some(json!({ "scopes": ["pages:read", "pensieve:read"] })),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        body["key"]["scopes"],
        json!(["pages:read", "pensieve:read"])
    );
    let (_, body) = rpc(&app, &memory_auth, modern("tools/list", 11, json!({}))).await;
    assert_eq!(body["result"]["tools"][0]["name"], "pages_tree");

    // 쓰면 마지막 사용이 적힌다
    let (_, list) = api(&app, "GET", "/api/mcp/keys", &mine, None).await;
    assert!(
        list["keys"]
            .as_array()
            .unwrap()
            .iter()
            .all(|k| k["last_used_at"].is_string())
    );

    // 다른 곳에서 연 화면의 요청은 막는다
    let h = [auth[0], ("origin", "https://evil.example")];
    let res = send(&app, "POST", &h, Some(list)).await;
    assert_eq!(res.status(), 403);

    for method in ["GET", "DELETE"] {
        let res = send(&app, method, &auth, None).await;
        assert_eq!(res.status(), 405);
        assert_eq!(res.headers()["allow"], "POST");
    }

    // 폐기한 키는 401 이고 목록에서 빠진다. 두 번 폐기하면 404
    let path = format!("/api/mcp/keys/{key_id}");
    let (status, _) = api(&app, "DELETE", &path, &mine, None).await;
    assert_eq!(status, 200);
    let (status, _) = api(&app, "DELETE", &path, &mine, None).await;
    assert_eq!(status, 404);
    let res = send(
        &app,
        "POST",
        &auth,
        Some(modern("tools/list", 10, json!({}))),
    )
    .await;
    assert_eq!(res.status(), 401);
    let (_, list) = api(&app, "GET", "/api/mcp/keys", &mine, None).await;
    assert_eq!(list["keys"].as_array().unwrap().len(), 1);
    let (status, _) = api(
        &app,
        "POST",
        &format!("/api/mcp/keys/{key_id}/scopes"),
        &mine,
        Some(json!({ "scopes": ["pages:read"] })),
    )
    .await;
    assert_eq!(status, 404);

    // 로그에는 키 id 만 남고 키 글은 없다
    let log = String::from_utf8(log.0.lock().unwrap().clone()).unwrap();
    assert!(
        log.contains(&format!("mcp tools/list key={key_id} ")),
        "{log}"
    );
    for s in [&secret, &memory_secret] {
        assert!(!log.contains(&s[3..]), "{log}");
    }
}
