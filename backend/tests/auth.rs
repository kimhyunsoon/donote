use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::{App, handle};
use serde_json::{Value, json};

async fn send(
    app: &Arc<App>,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> Response<Body> {
    let mut b = Request::builder().method(method).uri(path);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let body = match body {
        Some(v) => {
            let s = v.to_string();
            b = b
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, s.len());
            Body::from(s)
        }
        None => Body::empty(),
    };
    handle(app.clone(), b.body(body).unwrap()).await
}

async fn json_of(res: Response<Body>) -> Value {
    let bytes = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    serde_json::from_slice(&bytes).unwrap()
}

fn cookie_of(res: &Response<Body>) -> Option<String> {
    let v = res.headers().get(header::SET_COOKIE)?.to_str().unwrap();
    Some(v.split(';').next().unwrap().to_string())
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn login_then_tree_then_logout() {
    let dir = std::env::temp_dir().join(format!("donote-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());

    let res = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(res.status(), 200);

    for path in ["/api/tree", "/api/auth/me"] {
        let res = send(&app, "GET", path, None, None).await;
        assert_eq!(res.status(), 401, "{path}");
    }

    let wrong = json!({ "username": "tester", "password": "nope" });
    let res = send(&app, "POST", "/api/auth/login", None, Some(wrong)).await;
    assert_eq!(res.status(), 401);
    assert!(cookie_of(&res).is_none());

    let right = json!({ "username": "tester", "password": "secret-pw" });
    let res = send(&app, "POST", "/api/auth/login", None, Some(right)).await;
    assert_eq!(res.status(), 200);
    let cookie = cookie_of(&res).expect("session cookie");

    let res = send(&app, "GET", "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["username"], "tester");

    let res = send(&app, "GET", "/api/tree", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_of(res).await, json!({ "commit": null, "nodes": [] }));

    let res = send(&app, "POST", "/api/auth/logout", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    let res = send(&app, "GET", "/api/tree", Some(&cookie), None).await;
    assert_eq!(res.status(), 401);

    let _ = std::fs::remove_dir_all(&dir);
}
