//! 훅 기기 토큰: 일회용 코드로 받기, 한 번만 쓰임, 키 목록에는 기기 수로만, 같은 기기는 바꿔 끼움, 키를 지우면 함께
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::{bootstrap, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const MODERN: &str = "2026-07-28";

async fn http(
    app: &Arc<App>,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Value,
) -> (u16, Value) {
    let mut b = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::HOST, "donote.test");
    for (k, v) in headers {
        b = b.header(*k, *v);
    }
    let (_stop, rx) = watch::channel(false);
    let res = server::router(app.clone(), rx)
        .oneshot(b.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status().as_u16();
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &Arc<App>) -> String {
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({ "username": "tester", "password": "secret-pw" }).to_string(),
        ))
        .unwrap();
    let (_stop, rx) = watch::channel(false);
    let res = server::router(app.clone(), rx).oneshot(req).await.unwrap();
    assert_eq!(res.status(), 200);
    let v = res.headers()[header::SET_COOKIE].to_str().unwrap();
    v.split(';').next().unwrap().to_string()
}

async fn make_key(app: &Arc<App>, cookie: &str, scopes: Value) -> (String, i64) {
    let (status, v) = http(
        app,
        "POST",
        "/api/mcp/keys",
        &[("cookie", cookie)],
        json!({ "name": "커넥터", "scopes": scopes }),
    )
    .await;
    assert_eq!(status, 200);
    (
        format!("Bearer {}", v["secret"].as_str().unwrap()),
        v["key"]["id"].as_i64().unwrap(),
    )
}

async fn rpc(app: &Arc<App>, key: &str, method: &str, params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    let (_, v) = http(
        app,
        "POST",
        "/api/mcp",
        &[("authorization", key)],
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
    )
    .await;
    v
}

/// pensieve_setup hook 의 명령에서 일회용 코드를 꺼낸다
async fn code(app: &Arc<App>, key: &str) -> String {
    let v = rpc(
        app,
        key,
        "tools/call",
        json!({ "name": "pensieve_setup", "arguments": { "action": "hook" } }),
    )
    .await;
    let steps = &v["result"]["structuredContent"]["steps"];
    let claim = steps[2]["run"].as_str().unwrap_or_else(|| panic!("{v}"));
    assert!(
        claim.starts_with("curl -fsS -X POST 'http://donote.test/api/mcp/hook/claim'"),
        "{claim}"
    );
    assert!(claim.contains(r#"-d "{\"code\":\"dc_"#), "{claim}");
    assert!(
        claim.ends_with("| claude plugin configure pensieve-hooks@donote --values-stdin"),
        "{claim}"
    );
    let at = claim.find("dc_").unwrap();
    claim[at..]
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}

async fn claim(app: &Arc<App>, code: &str, device: &str) -> (u16, Value) {
    http(
        app,
        "POST",
        "/api/mcp/hook/claim",
        &[],
        json!({ "code": code, "device": device }),
    )
    .await
}

async fn hook_status(app: &Arc<App>, token: &str) -> u16 {
    let auth = format!("Bearer {token}");
    let input = json!({
        "session_id": "s", "hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
        "tool_input": { "command": "ls" }, "error": "No such file or directory"
    });
    http(
        app,
        "POST",
        "/api/mcp/hook",
        &[("authorization", &auth)],
        input,
    )
    .await
    .0
}

async fn keys(app: &Arc<App>, cookie: &str) -> Vec<Value> {
    let (status, v) = http(
        app,
        "GET",
        "/api/mcp/keys",
        &[("cookie", cookie)],
        json!(null),
    )
    .await;
    assert_eq!(status, 200);
    v["keys"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hook_device() {
    let dir = std::env::temp_dir().join(format!("donote-device-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "tester");
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let cookie = login(&app).await;
    let (connector, connector_id) = make_key(&app, &cookie, json!(["pensieve:write"])).await;

    // 코드는 한 번만, 모르는 코드는 거절
    let c1 = code(&app, &connector).await;
    let (status, v) = claim(&app, &c1, "nuc").await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["url"], "http://donote.test");
    let first = v["key"].as_str().unwrap().to_string();
    assert!(first.starts_with("dn_"));
    assert_eq!(claim(&app, &c1, "nuc").await.0, 404);
    assert_eq!(claim(&app, "dc_nope", "nuc").await.0, 404);
    assert_eq!(claim(&app, &first, "nuc").await.0, 404);

    // 기기 토큰은 훅만 쓰고 MCP 도구는 없다
    assert_eq!(hook_status(&app, &first).await, 200);
    let v = rpc(&app, &format!("Bearer {first}"), "tools/list", json!({})).await;
    assert_eq!(v["result"]["tools"], json!([]));

    // 목록에는 커넥터 키 하나와 기기 수만
    let list = keys(&app, &cookie).await;
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!(list[0]["id"], connector_id);
    assert_eq!(list[0]["devices"], 1);

    // 같은 기기에 다시 깔면 이전 토큰은 폐기, 다른 기기는 하나 더
    let (_, v) = claim(&app, &code(&app, &connector).await, "nuc").await;
    let second = v["key"].as_str().unwrap().to_string();
    assert_eq!(hook_status(&app, &first).await, 401);
    assert_eq!(hook_status(&app, &second).await, 200);
    let (_, v) = claim(&app, &code(&app, &connector).await, "laptop").await;
    let laptop = v["key"].as_str().unwrap().to_string();
    assert_eq!(keys(&app, &cookie).await[0]["devices"], 2);

    // 커넥터 키에서 Pensieve 를 빼면 기기 토큰도 거절
    let (status, _) = http(
        &app,
        "POST",
        &format!("/api/mcp/keys/{connector_id}/scopes"),
        &[("cookie", &cookie)],
        json!({ "scopes": ["pages:read"] }),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(hook_status(&app, &laptop).await, 403);
    http(
        &app,
        "POST",
        &format!("/api/mcp/keys/{connector_id}/scopes"),
        &[("cookie", &cookie)],
        json!({ "scopes": ["pensieve:write"] }),
    )
    .await;
    assert_eq!(hook_status(&app, &laptop).await, 200);

    // 커넥터 키를 지우면 딸린 기기 토큰도 함께
    let (status, _) = http(
        &app,
        "DELETE",
        &format!("/api/mcp/keys/{connector_id}"),
        &[("cookie", &cookie)],
        json!(null),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(hook_status(&app, &second).await, 401);
    assert_eq!(hook_status(&app, &laptop).await, 401);
    assert!(keys(&app, &cookie).await.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
