use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{Request, header};
use chrono::{DateTime, TimeZone};
use donote_backend::backup::{due, push};
use donote_backend::core::app::{App, handle};
use donote_backend::core::dates::TZ;
use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::Author;
use donote_backend::{bootstrap, store};
use serde_json::{Value, json};

fn at(day: u32, hour: u32, min: u32) -> DateTime<chrono_tz::Tz> {
    TZ.with_ymd_and_hms(2026, 12, day, hour, min, 0).unwrap()
}

#[test]
fn once_a_day_after_four_with_hourly_retries() {
    // 한 번도 안 했으면 바로
    assert!(due(at(2, 1, 0), None, None));
    // 오늘 4시 전이면 어제 4시 뒤의 것으로 충분하다
    assert!(!due(at(2, 3, 59), Some(at(1, 4, 0)), None));
    assert!(due(at(2, 3, 59), Some(at(1, 3, 0)), None));
    assert!(due(at(2, 4, 0), Some(at(1, 4, 0)), None));
    assert!(!due(at(2, 23, 0), Some(at(2, 4, 0)), None));
    // 꺼져 있다 켜져도 한다
    assert!(due(at(9, 15, 0), Some(at(2, 4, 0)), None));
    // 실패하면 한 시간 뒤
    assert!(!due(at(2, 4, 59), Some(at(1, 4, 0)), Some(at(2, 4, 0))));
    assert!(due(at(2, 5, 0), Some(at(1, 4, 0)), Some(at(2, 4, 0))));
    // 1일 첫날도 앞 달로 넘어간다
    assert!(!due(
        at(1, 2, 0),
        TZ.with_ymd_and_hms(2026, 11, 30, 4, 0, 0).single(),
        None
    ));
}

async fn call(app: &Arc<App>, method: &str, path: &str, cookie: &str, body: Value) -> (u16, Value) {
    let mut b = Request::builder().method(method).uri(path);
    b = b.header(header::COOKIE, cookie);
    let bytes = if body.is_null() {
        vec![]
    } else {
        let bytes = body.to_string().into_bytes();
        b = b
            .header(header::CONTENT_TYPE, "application/json")
            .header(header::CONTENT_LENGTH, bytes.len());
        bytes
    };
    let res = handle(app.clone(), b.body(Body::from(bytes)).unwrap()).await;
    let status = res.status().as_u16();
    let body = axum::body::to_bytes(res.into_body(), 1 << 20)
        .await
        .unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn text(title: &str) -> String {
    format!("{{\"v\":1,\"title\":\"{title}\",\"icon\":null,\"parent\":null}}\n")
}

fn save(title: &str) -> String {
    let s = store::repo().snapshot().unwrap();
    let docs = Docs::from([("/pages/p_todo.jsonl".into(), text(title))]);
    store::repo()
        .commit(s.commit.as_deref(), &docs, Author::Manual, "저장")
        .unwrap()
        .unwrap()
}

fn remote_head(remote: &Path) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(remote)
        .args(["rev-parse", "main"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

// DB 연결이 프로세스에 하나라 서버를 쓰는 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn pushes_without_holding_writes() {
    let dir = std::env::temp_dir().join(format!("donote-backup-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let remote = dir.join("remote.git");
    let url = remote.to_str().unwrap();
    let made = Command::new("git")
        .args(["init", "-q", "--bare", "-b", "main", url])
        .status()
        .unwrap();
    assert!(made.success());
    // SAFETY: 다른 시험은 환경변수를 읽지 않는다
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let state = |cookie: String| {
        let app = app.clone();
        async move { call(&app, "GET", "/api/backup", &cookie, Value::Null).await }
    };
    assert_eq!(state(String::new()).await.0, 401);
    let login = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            r#"{"username":"tester","password":"secret-pw"}"#,
        ))
        .unwrap();
    let res = handle(app.clone(), login).await;
    let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
    let cookie = cookie.split(';').next().unwrap().to_string();

    // 백업할 것이 없으면 성공으로 적지 않는다
    assert!(!push(url).await.unwrap());
    let (_, v) = state(cookie.clone()).await;
    assert_eq!(v, json!({ "on": false, "at": null }));

    let first = save("하나");
    assert!(push(url).await.unwrap());
    assert_eq!(remote_head(&remote), first);
    let (_, v) = state(cookie.clone()).await;
    let ok = v["at"].as_str().unwrap().to_string();
    assert_eq!(ok.len(), 16, "{ok}");
    // 바뀐 것이 없어도 닿으면 성공이다
    assert!(push(url).await.unwrap());

    // 보내는 동안에도 저장한다. 받는 쪽을 붙잡아 둔다
    save("둘");
    let hook = remote.join("hooks/pre-receive");
    let (began, go) = (dir.join("began"), dir.join("go"));
    let script = format!(
        "#!/bin/sh\ntouch '{}'\nwhile [ ! -e '{}' ]; do sleep 0.05; done\n",
        began.display(),
        go.display()
    );
    fs::write(&hook, script).unwrap();
    Command::new("chmod").arg("+x").arg(&hook).status().unwrap();
    let sending = tokio::spawn({
        let url = url.to_string();
        async move { push(&url).await.unwrap() }
    });
    let start = Instant::now();
    while !began.exists() {
        assert!(start.elapsed() < Duration::from_secs(20));
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    drop(store::write_lock());
    let during = save("셋");
    assert!(!sending.is_finished());
    fs::write(&go, "").unwrap();
    assert!(sending.await.unwrap());
    assert_ne!(remote_head(&remote), during, "시작할 때의 커밋만 보낸다");
    assert!(push(url).await.unwrap());
    assert_eq!(remote_head(&remote), during);

    // 커밋하지 않은 편집도 함께 보낸다
    let (status, v) = call(&app, "GET", "/api/pages/p_todo", &cookie, Value::Null).await;
    assert_eq!(status, 200);
    let ops = json!({ "ops": [{ "op": "head", "rev": v["head"], "title": "넷" }] });
    let (status, v) = call(&app, "POST", "/api/pages/p_todo/ops", &cookie, ops).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(store::repo().head().unwrap().unwrap(), during);
    assert!(push(url).await.unwrap());
    let head = store::repo().head().unwrap().unwrap();
    assert_ne!(head, during);
    assert_eq!(remote_head(&remote), head);
    let sent = store::repo().snapshot().unwrap().to_docs();
    assert_eq!(sent["/pages/p_todo.jsonl"], text("넷"));

    // 상대에 모르는 커밋이 있으면 덮어쓰지 않는다
    let other = Command::new("git")
        .arg("-C")
        .arg(&remote)
        .args(["-c", "user.name=x", "-c", "user.email=x@x", "commit-tree"])
        .args(["main^{tree}", "-m", "다른 것"])
        .output()
        .unwrap();
    let other = String::from_utf8(other.stdout).unwrap().trim().to_string();
    Command::new("git")
        .arg("-C")
        .arg(&remote)
        .args(["update-ref", "refs/heads/main", &other])
        .status()
        .unwrap();
    assert!(push(url).await.is_err());
    assert_eq!(remote_head(&remote), other);
    let gone = dir.join("gone.git");
    assert!(push(gone.to_str().unwrap()).await.is_err());
    let (_, v) = state(cookie).await;
    assert!(v["at"].as_str().unwrap() >= ok.as_str());
    let _ = fs::remove_dir_all(&dir);
}
