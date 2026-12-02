use std::collections::BTreeMap;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::core::db;
use donote_backend::docs::repo::Author;
use donote_backend::server;
use donote_backend::store;
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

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
    let (_stop, rx) = watch::channel(false);
    let router = server::router(app.clone(), rx);
    router.oneshot(b.body(body).unwrap()).await.unwrap()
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
async fn login_then_documents_then_logout() {
    let dir = std::env::temp_dir().join(format!("donote-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    // 이름 칸이 없던 DB 도 올라간다
    std::fs::create_dir_all(&dir).unwrap();
    let old = rusqlite::Connection::open(dir.join("donote.db")).unwrap();
    old.execute_batch(
        "CREATE TABLE users (id INTEGER PRIMARY KEY, username TEXT NOT NULL UNIQUE, password_hash TEXT NOT NULL, created_at TEXT NOT NULL DEFAULT (datetime('now')))",
    )
    .unwrap();
    let hash = donote_backend::core::password::hash("secret-pw".into()).await;
    old.execute(
        "INSERT INTO users (username, password_hash) VALUES ('tester', ?), ('other', ?)",
        [&hash, &hash],
    )
    .unwrap();
    drop(old);
    let app = Arc::new(bootstrap::app().await.unwrap());

    let res = send(&app, "GET", "/api/health", None, None).await;
    assert_eq!(res.status(), 200);

    for path in [
        "/api/pages",
        "/api/pages/p_a",
        "/api/search?q=a",
        "/api/auth/me",
    ] {
        let res = send(&app, "GET", path, None, None).await;
        assert_eq!(res.status(), 401, "{path}");
    }

    let wrong = json!({ "username": "tester", "password": "nope" });
    let res = send(&app, "POST", "/api/auth/login", None, Some(wrong)).await;
    assert_eq!(res.status(), 401);
    assert!(cookie_of(&res).is_none());

    let right = json!({ "username": "tester", "password": "secret-pw" });
    let res = send(&app, "POST", "/api/auth/login", None, Some(right.clone())).await;
    assert_eq!(res.status(), 200);
    let cookie = cookie_of(&res).expect("session cookie");

    let res = send(&app, "GET", "/api/auth/me", Some(&cookie), None).await;
    let me = json_of(res).await;
    assert_eq!(
        (&me["username"], &me["name"]),
        (&json!("tester"), &json!("tester"))
    );
    let res = send(&app, "GET", "/api/claude", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["state"], "off");

    let res = send(&app, "GET", "/api/pages", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_of(res).await["nodes"], json!([]));

    let text = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n{\"id\":\"b_1\",\"t\":\"text\",\"c\":[{\"user\":1},{\"file\":\"f1\"}]}\n";
    let docs = BTreeMap::from([("/pages/p_a.jsonl".to_string(), text.to_string())]);
    store::repo()
        .commit(None, &docs, Author::Manual, "x")
        .unwrap();
    db::run(
        &db::conn(),
        "INSERT INTO files (id, name, mime, size) VALUES ('f1', '영수증.pdf', 'application/pdf', 10)",
        &[],
    )
    .unwrap();
    let res = send(&app, "GET", "/api/pages/p_a", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    let page = json_of(res).await;
    assert_eq!(
        page["blocks"][0]["c"],
        json!([{ "user": 1 }, { "file": "f1" }])
    );
    assert_eq!(page["files"]["f1"]["name"], "영수증.pdf");
    assert_eq!(page["users"]["1"], "tester");

    // 이름은 본인 것만 바꾸고 로그인 아이디는 그대로다
    let rename = |name: Value| {
        send(
            &app,
            "POST",
            "/api/auth/name",
            Some(&cookie),
            Some(json!({ "name": name })),
        )
    };
    for bad in [
        json!(""),
        json!("   "),
        json!("@수진"),
        json!("가".repeat(21)),
        json!("수\n진"),
        json!(3),
    ] {
        assert_eq!(rename(bad.clone()).await.status(), 400, "{bad}");
    }
    assert_eq!(rename(json!("OTHER")).await.status(), 409);
    let res = rename(json!("  김 수진 ")).await;
    assert_eq!(res.status(), 200);
    assert_eq!(json_of(res).await["name"], "김 수진");
    assert_eq!(rename(json!("김 수진")).await.status(), 200);
    let res = send(&app, "GET", "/api/pages/p_a", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["users"]["1"], "김 수진");
    let res = send(&app, "GET", "/api/users", Some(&cookie), None).await;
    assert_eq!(
        json_of(res).await["users"],
        json!([{ "id": 2, "name": "other" }, { "id": 1, "name": "김 수진" }])
    );
    let res = send(
        &app,
        "POST",
        "/api/auth/name",
        None,
        Some(json!({ "name": "x" })),
    )
    .await;
    assert_eq!(res.status(), 401);
    let res = send(&app, "POST", "/api/auth/login", None, Some(right.clone())).await;
    assert_eq!(json_of(res).await["name"], "김 수진");
    for path in [
        "/api/pages/p_none",
        "/api/pages/..%2fdonote.db",
        "/api/tree",
    ] {
        let res = send(&app, "GET", path, Some(&cookie), None).await;
        assert_eq!(res.status(), 404, "{path}");
    }
    let res = send(&app, "GET", "/api/search?q=%EA%B8%80", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["results"][0]["title"], "글");

    let res = send(&app, "POST", "/api/auth/logout", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    let res = send(&app, "GET", "/api/pages", Some(&cookie), None).await;
    assert_eq!(res.status(), 401);

    let _ = std::fs::remove_dir_all(&dir);
}
