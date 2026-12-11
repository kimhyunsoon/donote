use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::server;
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const KEY: &str = "dn_test_key_for_mcp";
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
        std::env::set_var("MCP_KEY", KEY);
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let auth = format!("Bearer {KEY}");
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

    // 다른 곳에서 연 화면의 요청은 막는다
    let h = [auth[0], ("origin", "https://evil.example")];
    let res = send(&app, "POST", &h, Some(list)).await;
    assert_eq!(res.status(), 403);

    for method in ["GET", "DELETE"] {
        let res = send(&app, method, &auth, None).await;
        assert_eq!(res.status(), 405);
        assert_eq!(res.headers()["allow"], "POST");
    }
}
