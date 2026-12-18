use std::io::Write;
use std::sync::{Arc, Mutex};

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::{server, store};
use futures_util::StreamExt;
use serde_json::{Value, json};
use std::time::Duration;
use tokio::sync::watch;
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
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
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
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

    // initialize 로 여는 클라이언트: 아는 버전은 그대로, 모르는 버전이면 가장 새 버전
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
    assert_eq!(body["result"]["tools"].as_array().unwrap().len(), 11);
    assert!(body["result"].get("resultType").is_none());

    // 요청마다 버전을 싣는 클라이언트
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

    // 모르는 버전은 지원하는 버전을 알려 준다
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
    // 새 방식 목록 결과에는 캐시 칸이 있어야 클라이언트가 받는다
    assert_eq!(body["result"]["cacheScope"], "private");
    assert!(body["result"]["ttlMs"].as_u64().is_some(), "{body}");
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(names.len(), 14);
    assert!(
        names.iter().all(|n| n.starts_with("pensieve_")),
        "{names:?}"
    );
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
    let names: Vec<&str> = body["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|t| t["name"].as_str())
        .collect();
    assert!(!names.contains(&"pages_edit"), "{names:?}");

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

    page_tools(&app, &auth, &memory_auth, &mine, key_id).await;
    file_tools(&app, &auth, &memory_auth).await;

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

/// 도구를 부른 결과. 오류면 Err 에 오류 본문
async fn tool(
    app: &Arc<App>,
    auth: &[(&str, &str)],
    name: &str,
    args: Value,
) -> Result<Value, Value> {
    let call = modern("tools/call", 99, json!({ "name": name, "arguments": args }));
    let (status, body) = rpc(app, auth, call).await;
    assert_eq!(status, 200, "{body}");
    let r = &body["result"];
    assert!(r.is_object(), "{body}");
    let text: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(text, r["structuredContent"]);
    if r["isError"] == true {
        Err(r["structuredContent"].clone())
    } else {
        Ok(r["structuredContent"].clone())
    }
}

async fn ok(app: &Arc<App>, auth: &[(&str, &str)], name: &str, args: Value) -> Value {
    match tool(app, auth, name, args).await {
        Ok(v) => v,
        Err(e) => panic!("{name}: {e}"),
    }
}

async fn refused(app: &Arc<App>, auth: &[(&str, &str)], name: &str, args: Value) -> Value {
    match tool(app, auth, name, args).await {
        Ok(v) => panic!("{name} 가 되어 버림: {v}"),
        Err(e) => e,
    }
}

fn block<'a>(page: &'a Value, id: &str) -> &'a Value {
    page["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == id)
        .unwrap_or_else(|| panic!("{id} 없음: {page}"))
}

fn texts(page: &Value) -> Vec<String> {
    page["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["c"][0].as_str().unwrap_or("").to_string())
        .collect()
}

/// 마지막 커밋의 작성자와 메시지
fn last_commit() -> (String, String) {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(store::repo().dir())
        .args(["log", "-1", "--format=%an <%ae>%n%s", "main"])
        .output()
        .unwrap();
    let text = String::from_utf8(out.stdout).unwrap();
    let (who, what) = text.trim().split_once('\n').unwrap();
    (who.to_string(), what.to_string())
}

/// 올리기 주소로 multipart 파일 하나를 보낸다
async fn post_file(app: &Arc<App>, path: &str, name: &str, data: &[u8]) -> (u16, Value) {
    let boundary = "donoteboundary";
    let mut body = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n"
    )
    .into_bytes();
    body.extend_from_slice(data);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    let req = Request::builder()
        .method("POST")
        .uri(path)
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(Body::from(body))
        .unwrap();
    let (_stop, rx) = watch::channel(false);
    let res = server::router(app.clone(), rx).oneshot(req).await.unwrap();
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn file_tools(app: &Arc<App>, auth: &[(&str, &str)], reader: &[(&str, &str)]) {
    // 파일 도구는 페이지를 고칠 수 있는 키에만 보인다
    let names = |v: &Value| -> Vec<String> {
        v["result"]["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["name"].as_str().unwrap().to_string())
            .collect()
    };
    let (_, list) = rpc(app, auth, modern("tools/list", 20, json!({}))).await;
    assert!(names(&list).contains(&"pages_import".to_string()));
    assert!(names(&list).contains(&"pages_upload".to_string()));
    let (_, list) = rpc(app, reader, modern("tools/list", 21, json!({}))).await;
    assert!(
        !names(&list)
            .iter()
            .any(|n| n == "pages_import" || n == "pages_upload")
    );

    // 공개 주소가 아니거나 http 가 아니면 받지 않는다
    for url in [
        "http://127.0.0.1/a.png",
        "http://169.254.169.254/latest/meta-data",
        "http://[::1]/a.png",
        "https://example.com:8443/a.png",
        "file:///etc/passwd",
        "not a url",
    ] {
        let e = refused(app, auth, "pages_import", json!({ "url": url })).await;
        assert!(e["error"].as_str().unwrap().contains("주소"), "{url}: {e}");
    }
    let e = refused(app, auth, "pages_import", json!({})).await;
    assert!(e["error"].as_str().unwrap().contains("url"));

    // 올리기 주소는 한 번만 쓴다
    let got = ok(app, auth, "pages_upload", json!({ "name": "그림.gif" })).await;
    let url = got["url"].as_str().unwrap();
    assert!(url.starts_with("http://"), "{got}");
    let path = &url[url.find("/api/").unwrap()..];
    let gif = b"GIF89a\x02\x00\x03\x00\x00\x00\x00;";
    let (status, body) = post_file(app, path, "x.bin", gif).await;
    assert_eq!(status, 201, "{body}");
    assert_eq!(body["file"]["name"], "그림.gif");
    assert_eq!(body["file"]["mime"], "image/gif");
    assert_eq!(body["block"]["t"], "file");
    assert_eq!(body["block"]["as"], "thumb");
    let id = body["file"]["id"].as_str().unwrap().to_string();
    let info = ok(app, auth, "pages_file", json!({ "file": id })).await;
    assert_eq!(info["mime"], "image/gif");
    let (status, _) = post_file(app, path, "x.bin", gif).await;
    assert_eq!(status, 404);
    let (status, _) = post_file(app, "/api/mcp/upload/nope", "x.bin", gif).await;
    assert_eq!(status, 404);

    // 빈 파일은 받지 않고 주소도 쓰지 않은 것이 된다
    let got = ok(app, auth, "pages_upload", json!({})).await;
    let url = got["url"].as_str().unwrap();
    let path = url[url.find("/api/").unwrap()..].to_string();
    let (status, _) = post_file(app, &path, "empty.txt", b"").await;
    assert_eq!(status, 400);
}

async fn page_tools(
    app: &Arc<App>,
    auth: &[(&str, &str)],
    reader: &[(&str, &str)],
    cookie: &str,
    key_id: i64,
) {
    let me = db::get(
        &db::conn(),
        "SELECT id FROM users WHERE username = 'tester'",
        &[],
    )
    .unwrap()
    .unwrap()["id"]
        .as_i64()
        .unwrap();

    // 열린 화면에 알리는지 보려고 실제 포트로 소켓을 연다
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (_stop, rx) = watch::channel(false);
    tokio::spawn(axum::serve(listener, server::router(app.clone(), rx)).into_future());
    let url = format!("ws://127.0.0.1:{port}/api/socket?tab=tabmcp");
    let mut req = url.into_client_request().unwrap();
    req.headers_mut().append("cookie", cookie.parse().unwrap());
    let origin = format!("http://127.0.0.1:{port}");
    req.headers_mut().append("origin", origin.parse().unwrap());
    let (mut ws, _) = tokio_tungstenite::connect_async(req).await.unwrap();

    // 안내에는 멘션에 쓰는 사용자와 키 주인이 있다
    let guide = ok(app, auth, "pages_guide", json!({})).await;
    assert!(guide["guide"].as_str().unwrap().contains("pages_edit"));
    assert_eq!(guide["me"], me);
    assert_eq!(guide["users"].as_array().unwrap().len(), 2);

    // 새 페이지와 처음 블럭. 블럭 id 는 서버가 채운다
    let made = ok(
        app,
        auth,
        "pages_create",
        json!({ "title": "MCP 시험", "blocks": [
            { "t": "text", "c": ["첫 줄"] },
            { "t": "check", "on": false, "c": ["할 일 하나"] }
        ] }),
    )
    .await;
    let page = made["page"].as_str().unwrap().to_string();
    assert_eq!(made["added"].as_array().unwrap().len(), 2);
    assert!(made["commit"].is_string());
    let (who, what) = last_commit();
    assert_eq!(who, "mcp <mcp@donote>");
    assert_eq!(what, "노트북: pages_create MCP 시험");
    let tree = ok(app, auth, "pages_tree", json!({})).await;
    assert!(tree.to_string().contains(&page));

    // 열린 화면에 바로 알린다
    let told = loop {
        let msg = timeout(Duration::from_secs(10), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let Message::Text(t) = msg
            && t.as_str() != "{}"
        {
            break serde_json::from_str::<Value>(t.as_str()).unwrap();
        }
    };
    assert_eq!(told["page"], page);

    // 읽기는 블럭과 rev 를 주고 나눠 읽을 수 있다
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    assert_eq!(texts(&read), ["첫 줄", "할 일 하나"]);
    assert_eq!(
        (read["total"].clone(), read["next_offset"].clone()),
        (json!(2), Value::Null)
    );
    let first = read["blocks"][0].clone();
    assert!(first["rev"].is_string());
    let part = ok(
        app,
        auth,
        "pages_read",
        json!({ "page": page, "offset": 1, "limit": 1 }),
    )
    .await;
    assert_eq!(texts(&part), ["할 일 하나"]);
    let part = ok(app, auth, "pages_read", json!({ "page": page, "limit": 1 })).await;
    assert_eq!(part["next_offset"], 1);
    let e = refused(app, auth, "pages_read", json!({ "page": "p_none" })).await;
    assert!(e["error"].as_str().unwrap().contains("pages_tree"), "{e}");

    let found = ok(app, auth, "pages_search", json!({ "query": "할 일" })).await;
    assert_eq!(found["results"][0]["id"], page);

    // 할 일 세 개를 끝에 차례로 더한다
    let ops: Vec<Value> = (1..=3)
        .map(|i| json!({ "op": "insert", "block": { "t": "check", "on": false, "c": [format!("더한 일 {i}")] } }))
        .collect();
    let done = ok(app, auth, "pages_edit", json!({ "page": page, "ops": ops })).await;
    assert_eq!(done["added"].as_array().unwrap().len(), 3);
    assert_eq!(done["revs"].as_object().unwrap().len(), 5);
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    assert_eq!(
        texts(&read),
        ["첫 줄", "할 일 하나", "더한 일 1", "더한 일 2", "더한 일 3"]
    );
    let (_, what) = last_commit();
    assert_eq!(what, "노트북: pages_edit MCP 시험");

    // 읽은 블럭을 그대로 고쳐 보낸다. rev 가 다르면 지금 블럭과 함께 거절한다
    let mut edited = first.clone();
    edited["c"] = json!(["고친 첫 줄"]);
    let mut stale = edited.clone();
    stale["rev"] = json!("0000");
    let e = refused(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "set", "block": stale }] }),
    )
    .await;
    assert!(e["error"].as_str().unwrap().contains("rev"), "{e}");
    assert_eq!(
        e["now"]["blocks"][first["id"].as_str().unwrap()]["c"],
        json!(["첫 줄"])
    );
    ok(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "set", "block": edited }] }),
    )
    .await;
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    assert_eq!(texts(&read)[0], "고친 첫 줄");

    // 검사기의 문장을 그대로 준다
    let e = refused(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "insert", "block": { "t": "heading", "level": 9, "c": ["x"] } }] }),
    )
    .await;
    let why = e["error"].as_str().unwrap();
    assert!(why.contains("level"), "{why}");
    let e = refused(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "move" }] }),
    )
    .await;
    assert!(e["error"].as_str().unwrap().contains("pages_guide"), "{e}");

    // 새 리마인더의 주인은 키 주인이다
    let done = ok(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "insert", "block": { "t": "remind", "at": "2026-12-24T09:00", "c": ["선물"] } }] }),
    )
    .await;
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    let id = done["added"][0].as_str().unwrap();
    assert_eq!(block(&read, id)["by"], me);

    // 표를 만들고 칸과 행을 고친다
    let cols = json!([
        { "id": "c_what", "t": "content", "name": "내용" },
        { "id": "c_cost", "t": "money", "name": "금액" }
    ]);
    let e = refused(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "table_create", "block": { "view": "calendar" }, "cols": cols }] }),
    )
    .await;
    assert!(e["error"].as_str().unwrap().contains("일시"), "{e}");
    let done = ok(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "table_create", "cols": cols, "rows": [
            { "c_what": ["가위"], "c_cost": 3000 },
            { "c_what": ["풀"] }
        ] }] }),
    )
    .await;
    let table = done["added"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|i| i.starts_with("t_"))
        .unwrap()
        .to_string();
    assert!(done["tables"][&table].is_string());
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    let rows = read["tables"][&table]["rows"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 2);
    let glue = rows[1]["id"].as_str().unwrap();
    let cell = |was: Value| json!({ "page": page, "ops": [{ "op": "cell", "table": table, "row": glue, "col": "c_cost", "value": 500, "was": was }] });
    let e = refused(app, auth, "pages_edit", cell(json!(100))).await;
    assert!(e.get("now").is_some(), "{e}");
    ok(app, auth, "pages_edit", cell(Value::Null)).await;
    ok(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [{ "op": "table_create", "cols": cols, "rows": [] }, { "op": "row_insert", "table": table, "row": { "c_what": ["자"] } }] }),
    )
    .await;
    // 같은 묶음에서 만든 열의 칸도 종류를 채운다. 아래 페이지를 블럭으로 만든다
    let done = ok(
        app,
        auth,
        "pages_edit",
        json!({ "page": page, "ops": [
            { "op": "col_insert", "table": table, "col": { "id": "c_done", "t": "check", "name": "상태" }, "after": "c_cost" },
            { "op": "cell", "table": table, "row": glue, "col": "c_done", "value": true, "was": null },
            { "op": "insert", "block": { "t": "page" }, "page": { "title": "블럭으로 만든 페이지" } }
        ] }),
    )
    .await;
    let sub = done["added"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .find(|i| i.starts_with("p_"))
        .unwrap()
        .to_string();
    let read = ok(app, auth, "pages_read", json!({ "page": sub })).await;
    assert_eq!(
        (read["title"].clone(), read["parent"].clone()),
        (json!("블럭으로 만든 페이지"), json!(page))
    );
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    assert_eq!(
        read["blocks"].as_array().unwrap().last().unwrap()["page"],
        sub
    );
    assert_eq!(read["tables"][&table]["rows"][1]["c_done"], true);
    let rows = &read["tables"][&table]["rows"];
    assert_eq!(rows[1]["c_cost"], 500);
    assert_eq!(rows[2]["c_what"], json!(["자"]));
    assert_eq!(read["tables"].as_object().unwrap().len(), 2);
    let part = ok(app, auth, "pages_read", json!({ "page": page, "limit": 1 })).await;
    assert_eq!(part["tables"], json!({}));

    // 아래 페이지를 만들고 맨 위로 꺼냈다가 되돌린다
    let child = ok(
        app,
        auth,
        "pages_create",
        json!({ "title": "아래", "parent": page }),
    )
    .await;
    let child = child["page"].as_str().unwrap().to_string();
    let read = ok(app, auth, "pages_read", json!({ "page": page })).await;
    assert!(
        read["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["page"] == child)
    );
    ok(
        app,
        auth,
        "pages_move",
        json!({ "page": child, "parent": null }),
    )
    .await;
    let read = ok(app, auth, "pages_read", json!({ "page": child })).await;
    assert!(read["parent"].is_null());
    ok(
        app,
        auth,
        "pages_move",
        json!({ "page": child, "parent": null, "after": null }),
    )
    .await;
    let tree = ok(app, auth, "pages_tree", json!({})).await;
    assert_eq!(tree["nodes"][0]["id"], child);
    ok(
        app,
        auth,
        "pages_move",
        json!({ "page": child, "parent": page, "after": null }),
    )
    .await;
    let read = ok(app, auth, "pages_read", json!({ "page": child })).await;
    assert_eq!(read["parent"], page);

    // 아래 페이지와 합쳐 열 개를 넘으면 지우지 않는다
    let mut up = page.clone();
    for i in 0..10 {
        let made = ok(
            app,
            auth,
            "pages_create",
            json!({ "title": format!("깊이 {i}"), "parent": up }),
        )
        .await;
        up = made["page"].as_str().unwrap().to_string();
    }
    let e = refused(app, auth, "pages_delete", json!({ "page": page })).await;
    assert!(e["error"].as_str().unwrap().contains("10개"), "{e}");
    let gone = ok(app, auth, "pages_delete", json!({ "page": up })).await;
    assert_eq!(gone["changed"].as_array().unwrap().len(), 2);
    let e = refused(app, auth, "pages_read", json!({ "page": up })).await;
    assert!(e["error"].is_string());

    // 읽기 키로는 쓰지 못한다
    let call = modern(
        "tools/call",
        98,
        json!({ "name": "pages_edit", "arguments": { "page": page, "ops": [] } }),
    );
    let (_, body) = rpc(app, reader, call).await;
    assert_eq!(body["error"]["code"], -32602);
    ok(app, reader, "pages_read", json!({ "page": page })).await;

    // 쓰기 호출은 기록에 남는다
    let rows = db::all(&db::conn(), "SELECT * FROM mcp_log ORDER BY id", &[]).unwrap();
    assert!(
        rows.iter()
            .all(|r| r["key_id"] == key_id && r["user_id"] == me)
    );
    assert!(
        rows.iter()
            .any(|r| r["ok"] == 0 && r["tool"] == "pages_edit")
    );
    let made = rows.iter().find(|r| r["tool"] == "pages_create").unwrap();
    assert_eq!(made["ok"], 1);
    assert!(made["commit_id"].is_string());
    assert!(made["pages"].as_str().unwrap().contains(&page));
    assert!(!rows.iter().any(|r| r["tool"] == "pages_read"));
}
