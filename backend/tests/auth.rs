use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, Response, header};
use bytes::Bytes;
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

async fn call(app: &Arc<App>, req: Request<Body>) -> Response<Body> {
    let (_stop, rx) = watch::channel(false);
    server::router(app.clone(), rx).oneshot(req).await.unwrap()
}

/// 읽히기 시작하면 표시하는 본문. 첫 조각 뒤로는 끝나지 않는다
fn watched_body(read: Arc<AtomicBool>) -> Body {
    let mut first = true;
    Body::from_stream(futures_util::stream::poll_fn(move |_| {
        read.store(true, Ordering::SeqCst);
        if std::mem::take(&mut first) {
            Poll::Ready(Some(Ok::<_, std::io::Error>(Bytes::from(vec![b'-'; 1024]))))
        } else {
            Poll::Pending
        }
    }))
}

/// 큰 multipart 를 보내고 본문을 읽었는지와 상태를 본다
async fn big_upload(app: &Arc<App>, path: &str, cookie: Option<&str>, len: usize) -> (u16, bool) {
    let read = Arc::new(AtomicBool::new(false));
    let mut b = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "multipart/form-data; boundary=x")
        .header(header::CONTENT_LENGTH, len);
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    let req = b.body(watched_body(read.clone())).unwrap();
    let res = tokio::time::timeout(Duration::from_secs(5), call(app, req))
        .await
        .expect("answered without the body");
    (res.status().as_u16(), read.load(Ordering::SeqCst))
}

fn login_from(addr: &str, body: &Value, cookie: Option<&str>) -> Request<Body> {
    let s = body.to_string();
    let mut b = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header("x-forwarded-for", format!("10.0.0.1, {addr}"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(header::CONTENT_LENGTH, s.len());
    if let Some(c) = cookie {
        b = b.header(header::COOKIE, c);
    }
    b.body(Body::from(s)).unwrap()
}

/// 세션 행의 (sess, expires)
fn session_row(cookie: &str) -> Option<(String, i64)> {
    let value = cookie.strip_prefix("sessionId=").unwrap();
    let sid = &value[..value.rfind('.').unwrap()];
    db::conn()
        .query_row(
            "SELECT sess, expires FROM sessions WHERE sid = ?",
            [sid],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()
}

/// Set-Cookie 의 Expires (초)
fn cookie_expires(res: &Response<Body>) -> i64 {
    let v = res.headers()[header::SET_COOKIE].to_str().unwrap();
    let e = v
        .split("; ")
        .find_map(|p| p.strip_prefix("Expires="))
        .unwrap();
    chrono::DateTime::parse_from_rfc2822(e).unwrap().timestamp()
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
    // 쓰지 않는 표는 줄이 있어도 기동할 때 지운다
    old.execute_batch(
        "CREATE TABLE threads (id INTEGER PRIMARY KEY, title TEXT NOT NULL);
         CREATE TABLE jobs (id INTEGER PRIMARY KEY, thread_id INTEGER NOT NULL REFERENCES threads(id), prompt TEXT NOT NULL);
         CREATE TABLE job_events (id INTEGER PRIMARY KEY, job_id INTEGER NOT NULL REFERENCES jobs(id), seq INTEGER NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL);
         CREATE TABLE claude_login (id INTEGER PRIMARY KEY CHECK (id = 1), at TEXT NOT NULL);
         INSERT INTO threads VALUES (1, 'x');
         INSERT INTO jobs VALUES (1, 1, 'x');
         INSERT INTO job_events VALUES (1, 1, 1, 'x', 'x');
         INSERT INTO claude_login VALUES (1, 'x');",
    )
    .unwrap();
    drop(old);
    let app = Arc::new(bootstrap::app().await.unwrap());
    donote_backend::db::migrate().unwrap();
    {
        let c = db::conn();
        let sql = "SELECT name FROM sqlite_master WHERE name IN ('threads', 'jobs', 'job_events', 'claude_login')";
        assert!(db::all(&c, sql, &[]).unwrap().is_empty());
    }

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
    assert_eq!(res.status(), 404);

    // 화면의 진단 기록은 로그인한 사용자에게서만 받는다
    let diag = json!({ "entries": [{ "kind": "error", "msg": "x" }] });
    let res = send(&app, "POST", "/api/diag", None, Some(diag.clone())).await;
    assert_eq!(res.status(), 401);
    let res = send(&app, "POST", "/api/diag", Some(&cookie), Some(diag)).await;
    assert_eq!(res.status(), 200);
    let res = send(&app, "POST", "/api/diag", Some(&cookie), Some(json!({}))).await;
    assert_eq!(res.status(), 400);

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
        json!([
            { "id": 2, "name": "other", "emoji": null },
            { "id": 1, "name": "김 수진", "emoji": null }
        ])
    );
    // 프로필 이모지는 본인 것만 바꾸고 없앨 수 있다
    let emoji = |v: Value| {
        send(
            &app,
            "POST",
            "/api/auth/emoji",
            Some(&cookie),
            Some(json!({ "emoji": v })),
        )
    };
    for bad in [
        json!(""),
        json!("Smile"),
        json!("a/b"),
        json!(3),
        json!("a".repeat(41)),
    ] {
        assert_eq!(emoji(bad.clone()).await.status(), 400, "{bad}");
    }
    assert_eq!(emoji(json!("grinning-face")).await.status(), 200);
    let res = send(&app, "GET", "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["emoji"], "grinning-face");
    let res = send(&app, "GET", "/api/users", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["users"][1]["emoji"], "grinning-face");
    assert_eq!(emoji(Value::Null).await.status(), 200);
    let res = send(&app, "GET", "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(json_of(res).await["emoji"], Value::Null);
    assert_eq!(emoji(json!("grinning-face")).await.status(), 200);
    let res = send(
        &app,
        "POST",
        "/api/auth/emoji",
        None,
        Some(json!({ "emoji": "x" })),
    )
    .await;
    assert_eq!(res.status(), 401);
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
    let me = json_of(res).await;
    assert_eq!(me["name"], "김 수진");
    assert_eq!(me["emoji"], "grinning-face");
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

    // 로그인하지 않은 큰 업로드는 본문을 받기 전에 401
    assert_eq!(
        big_upload(&app, "/api/files", None, 60 << 20).await,
        (401, false)
    );
    // 로그인 없이 받는 라우트의 multipart 는 1MiB 까지
    assert_eq!(
        big_upload(&app, "/api/auth/login", None, 2 << 20).await,
        (413, false)
    );

    let res = send(&app, "POST", "/api/auth/login", None, Some(right.clone())).await;
    let login_expires = cookie_expires(&res);
    let cookie = cookie_of(&res).unwrap();
    let (sess, expires) = session_row(&cookie).unwrap();
    assert_eq!(expires / 1000, login_expires);
    // 로그인한 뒤에도 한도를 넘는 업로드는 본문을 받기 전에 413
    assert_eq!(
        big_upload(&app, "/api/files", Some(&cookie), 60 << 20).await,
        (413, false)
    );

    // 쿠키가 같은 요청은 세션을 다시 쓰지 않고 Set-Cookie 도 없다
    for path in ["/api/users", "/api/health", "/api/auth/me"] {
        let res = send(&app, "GET", path, Some(&cookie), None).await;
        assert_eq!(res.status(), 200, "{path}");
        assert!(res.headers().get(header::SET_COOKIE).is_none(), "{path}");
    }
    assert_eq!(session_row(&cookie).unwrap(), (sess.clone(), expires));

    // 남은 기한이 하루 넘게 줄었으면 다시 쓰고, 쿠키 만료와 행의 만료가 같다
    let day = 24 * 60 * 60 * 1000;
    let mut stored: Value = serde_json::from_str(&sess).unwrap();
    let older = expires - 2 * day;
    stored["cookie"]["expires"] = json!(
        chrono::DateTime::from_timestamp_millis(older)
            .unwrap()
            .format("%Y-%m-%dT%H:%M:%S%.3fZ")
            .to_string()
    );
    let value = cookie.strip_prefix("sessionId=").unwrap();
    db::conn()
        .execute(
            "UPDATE sessions SET sess = ?, expires = ? WHERE sid = ?",
            rusqlite::params![
                stored.to_string(),
                older,
                &value[..value.rfind('.').unwrap()]
            ],
        )
        .unwrap();
    let res = send(&app, "GET", "/api/users", Some(&cookie), None).await;
    assert_eq!(res.status(), 200);
    let renewed = cookie_expires(&res);
    assert_eq!(cookie_of(&res).as_deref(), Some(cookie.as_str()));
    let (_, now_expires) = session_row(&cookie).unwrap();
    assert_eq!(now_expires / 1000, renewed);
    assert!(now_expires > older + day);
    let res = send(&app, "GET", "/api/users", Some(&cookie), None).await;
    assert!(res.headers().get(header::SET_COOKIE).is_none());

    // 로그인하면 세션 id 가 바뀌고 옛 쿠키는 풀린다
    let res = send(
        &app,
        "POST",
        "/api/auth/login",
        Some(&cookie),
        Some(right.clone()),
    )
    .await;
    assert_eq!(res.status(), 200);
    let fresh = cookie_of(&res).unwrap();
    assert_ne!(fresh, cookie);
    assert!(session_row(&cookie).is_none());
    assert_eq!(
        send(&app, "GET", "/api/auth/me", Some(&cookie), None)
            .await
            .status(),
        401
    );
    assert_eq!(
        send(&app, "GET", "/api/auth/me", Some(&fresh), None)
            .await
            .status(),
        200
    );
    let cookie = fresh;

    // 다른 주소에서 연 화면의 POST 는 403, 같은 주소와 Origin 없는 요청은 받는다
    let named = |origin: Option<&str>, proto: Option<&str>| {
        let s = json!({ "name": "김 수진" }).to_string();
        let mut b = Request::builder()
            .method("POST")
            .uri("/api/auth/name")
            .header(header::HOST, "donote.example")
            .header(header::COOKIE, &cookie)
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CONTENT_LENGTH, s.len());
        if let Some(o) = origin {
            b = b.header(header::ORIGIN, o);
        }
        if let Some(p) = proto {
            b = b.header("x-forwarded-proto", p);
        }
        call(&app, b.body(Body::from(s)).unwrap())
    };
    let status = |r: Response<Body>| r.status().as_u16();
    assert_eq!(
        status(named(Some("https://evil.example"), Some("https")).await),
        403
    );
    assert_eq!(
        status(named(Some("https://donote.example.evil"), Some("https")).await),
        403
    );
    assert_eq!(
        status(named(Some("http://donote.example"), Some("https")).await),
        403
    );
    assert_eq!(status(named(Some("null"), None).await), 403);
    assert_eq!(
        status(named(Some("https://donote.example"), Some("https")).await),
        200
    );
    assert_eq!(
        status(named(Some("http://donote.example"), None).await),
        200
    );
    assert_eq!(status(named(None, None).await), 200);
    let res = call(
        &app,
        Request::builder()
            .uri("/api/users")
            .header(header::HOST, "donote.example")
            .header(header::ORIGIN, "https://evil.example")
            .header(header::COOKIE, &cookie)
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(res.status(), 200);

    // 없는 아이디와 비밀번호가 문자열이 아닌 요청도 같은 401
    for body in [
        json!({ "username": "nobody", "password": "secret-pw" }),
        json!({ "username": "tester" }),
        json!({ "username": "tester", "password": 1 }),
        json!({ "username": "tester", "password": "" }),
        json!({ "username": "nobody" }),
    ] {
        let res = call(&app, login_from("10.9.0.1", &body, None)).await;
        assert_eq!(res.status(), 401, "{body}");
        assert_eq!(
            json_of(res).await,
            json!({ "error": "invalid_credentials" }),
            "{body}"
        );
    }

    // 500 은 고정 문구만
    let res = call(
        &app,
        Request::builder()
            .method("POST")
            .uri("/api/auth/login")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(res.status(), 500);
    assert_eq!(
        json_of(res).await,
        json!({ "statusCode": 500, "error": "Internal Server Error", "message": "Internal Server Error" })
    );

    // 한 주소에서 실패가 이어지면 그 주소의 다음 시도를 늦게 받는다
    let wrong_pw = json!({ "username": "tester", "password": "nope" });
    for _ in 0..6 {
        let res = call(&app, login_from("10.9.0.2", &wrong_pw, None)).await;
        assert_eq!(res.status(), 401);
    }
    let started = Instant::now();
    let res = call(&app, login_from("10.9.0.2", &right, None)).await;
    assert_eq!(res.status(), 200);
    assert!(started.elapsed() >= Duration::from_secs(1));
    // 다른 주소는 그대로이고, 성공하면 잊는다
    let started = Instant::now();
    let res = call(&app, login_from("10.9.0.3", &right, None)).await;
    assert_eq!(res.status(), 200);
    assert!(started.elapsed() < Duration::from_secs(1));
    let started = Instant::now();
    let res = call(&app, login_from("10.9.0.2", &wrong_pw, None)).await;
    assert_eq!(res.status(), 401);
    assert!(started.elapsed() < Duration::from_secs(1));

    let _ = std::fs::remove_dir_all(&dir);
}
