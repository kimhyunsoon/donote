//! 화면의 Pensieve 제안: 목록과 하나 보기, 승인, 반려, 철회, 알림, 끈 전체 기억의 보관 보기
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::pensieve::store::{self, Who};
use donote_backend::pensieve::today;
use donote_backend::{bootstrap, params, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

async fn http(
    app: &Arc<App>,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: Option<Value>,
) -> (u16, Value) {
    let mut b = Request::builder().method(method).uri(path);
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
    let res = server::router(app.clone(), rx)
        .oneshot(b.body(body).unwrap())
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

async fn login(app: &Arc<App>, username: &str) -> String {
    let body = json!({ "username": username, "password": "secret-pw" }).to_string();
    let req = Request::builder()
        .method("POST")
        .uri("/api/auth/login")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body))
        .unwrap();
    let (_stop, rx) = watch::channel(false);
    let res = server::router(app.clone(), rx).oneshot(req).await.unwrap();
    assert_eq!(res.status(), 200);
    let v = res.headers()[header::SET_COOKIE].to_str().unwrap();
    v.split(';').next().unwrap().to_string()
}

fn user(name: &str) -> i64 {
    let c = db::conn();
    db::run(
        &c,
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![name, password::hash_sync("secret-pw"), name],
    )
    .unwrap();
    db::get(&c, "SELECT id FROM users WHERE username = ?", params![name])
        .unwrap()
        .and_then(|r| db::int(&r, "id"))
        .unwrap()
}

fn who(user: i64) -> Who {
    Who { user, key: None }
}

/// store 를 부르고 성공한 값을 돌려준다
fn ok(r: store::Result<Value>) -> Value {
    match r {
        Ok(v) => v,
        Err(store::Error::Bad(m)) => panic!("{m}"),
        Err(store::Error::Changed(m, _)) => panic!("{m}"),
        Err(store::Error::Db(e)) => panic!("{e}"),
    }
}

fn write(user: i64, args: Value) -> Value {
    ok(store::write(&db::conn(), who(user), &args, today()))
}

fn rule(title: &str) -> Value {
    json!({
        "kind": "rule", "subtype": "default", "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"], "keys": ["제안화면", "proposal", "시험"],
        "sources": [{ "kind": "conversation" }], "basis": "user",
        "props": { "layer": "all" },
    })
}

async fn get(app: &Arc<App>, cookie: &str, path: &str) -> (u16, Value) {
    http(app, "GET", path, &[("cookie", cookie)], None).await
}

async fn post(app: &Arc<App>, cookie: &str, path: &str, body: Value) -> (u16, Value) {
    http(app, "POST", path, &[("cookie", cookie)], Some(body)).await
}

/// 그 제목의 기억 수
fn count_entries(title: &str) -> i64 {
    db::get(
        &db::conn(),
        "SELECT COUNT(*) AS n FROM pv_entries WHERE title = ?",
        params![title],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "n"))
    .unwrap()
}

/// 가장 최근 알림
async fn last_notice(app: &Arc<App>, cookie: &str) -> Value {
    let (status, v) = get(app, cookie, "/api/notices").await;
    assert_eq!(status, 200);
    v["notices"][0].clone()
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pensieve_proposals() {
    let dir = std::env::temp_dir().join(format!("donote-pv-proposals-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        // 빈 Pensieve 에서 시작한다. 기본 규칙 채우기는 pensieve_seed 시험이 본다
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let boss_id = db::get(
        &db::conn(),
        "SELECT id FROM users WHERE username = 'boss'",
        params![],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "id"))
    .unwrap();
    let alice_id = user("alice");
    user("bob");
    let boss = login(&app, "boss").await;
    let alice = login(&app, "alice").await;
    let bob = login(&app, "bob").await;

    // 덧붙이기 제안: 오너에게 알림이 가고 그 주소는 제안 화면이다
    let p1 = write(alice_id, rule("제안화면 덧붙이기"))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let n = last_notice(&app, &boss).await;
    assert_eq!(n["type"], "pensieve");
    assert_eq!(n["title"], "Pensieve 제안");
    assert_eq!(n["by"], "alice");
    assert_eq!(n["text"], "덧붙이기: 제안화면 덧붙이기");
    assert_eq!(n["open"], format!("#/pensieve/proposals/{p1}"));
    assert!(n["page"].is_null() && n["spot"].is_null());
    let (status, one) = get(&app, &boss, &format!("/api/notices/{}", n["id"])).await;
    assert_eq!(status, 200);
    assert_eq!(one["notice"]["open"], n["open"]);

    // 목록: 오너는 기다리는 것 모두, 제안한 계정은 자기 것, 남은 아무것도
    let (_, v) = get(&app, &boss, "/api/pensieve/proposals").await;
    assert_eq!(v["owner"], true);
    assert_eq!(v["pending"], 1);
    assert_eq!(v["proposals"][0]["id"], p1.as_str());
    assert_eq!(v["proposals"][0]["title"], "제안화면 덧붙이기");
    assert_eq!(v["proposals"][0]["by"], "alice");
    let (_, v) = get(&app, &alice, "/api/pensieve/proposals").await;
    assert_eq!(v["owner"], false);
    assert_eq!(v["proposals"].as_array().unwrap().len(), 1);
    let (_, v) = get(&app, &bob, "/api/pensieve/proposals").await;
    assert_eq!(v["proposals"], json!([]));
    let path = format!("/api/pensieve/proposals/{p1}");
    assert_eq!(get(&app, &bob, &path).await.0, 404);

    // 하나 보기: 오너는 정할 수 있고, 제안한 계정은 거둘 수 있다
    let (_, v) = get(&app, &boss, &path).await;
    assert_eq!(v["action"], "create");
    assert_eq!(
        (v["can_approve"].as_bool(), v["can_reject"].as_bool()),
        (Some(true), Some(true))
    );
    assert_eq!(v["can_withdraw"], false);
    assert!(v["entry"].is_null());
    // 승인하면 생길 기억을 미리 보이고, 되돌린 쓰기라 id 는 없다
    assert!(v["current"].is_null());
    assert_eq!(v["after"]["title"], "제안화면 덧붙이기");
    assert!(v["after"]["id"].is_null());
    assert_eq!(v["after"]["body"][0]["c"][0], "제안화면 덧붙이기 본문");
    assert_eq!(v["after_scope"]["layer"], "all");
    assert_eq!(v["after_scope"]["house"], false);
    assert_eq!(
        count_entries("제안화면 덧붙이기"),
        0,
        "미리 보기는 남지 않는다"
    );
    let title = v["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "title")
        .unwrap();
    assert!(title["now"].is_null());
    assert_eq!(title["proposed"], "제안화면 덧붙이기");
    assert!(v["fields"].to_string().contains("제안화면 덧붙이기 본문"));
    assert!(!v["fields"].to_string().contains("layer"), "{v}");
    // 칸 값은 화면이 한글로 바꾸도록 구조 그대로 온다
    let field = |key: &str| {
        v["fields"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["key"] == key)
            .unwrap()["proposed"]
            .clone()
    };
    assert_eq!(
        field("kind"),
        json!({ "kind": "rule", "subtype": "default" })
    );
    assert_eq!(field("areas"), json!(["tools"]));
    assert_eq!(field("sources")[0]["kind"], "conversation");
    let (_, v) = get(&app, &alice, &path).await;
    assert_eq!(v["can_approve"], false);
    assert_eq!(v["can_withdraw"], true);

    // 제안한 계정은 승인하지 못하고, 글자가 아닌 반려 사유는 받지 않는다
    let (status, v) = post(&app, &alice, &format!("{path}/approve"), json!({})).await;
    assert_eq!(
        (status, v["error"].as_str()),
        (409, Some("conflict")),
        "{v}"
    );
    let (status, _) = post(&app, &boss, &format!("{path}/reject"), json!({ "note": 3 })).await;
    assert_eq!(status, 400);

    // 승인: 전체 기억이 생기고 제안한 계정에 알림이 간다
    let (status, v) = post(&app, &boss, &format!("{path}/approve"), json!({})).await;
    assert_eq!(status, 200, "{v}");
    let made = v["id"].as_str().unwrap().to_string();
    let n = last_notice(&app, &alice).await;
    assert_eq!(n["title"], "Pensieve 제안 승인");
    assert_eq!(n["by"], "boss");
    assert_eq!(n["text"], "덧붙이기: 제안화면 덧붙이기");
    let (status, _) = post(&app, &boss, &format!("{path}/approve"), json!({})).await;
    assert_eq!(status, 409, "끝난 제안은 다시 정하지 않는다");
    let (_, v) = get(&app, &boss, "/api/pensieve/proposals").await;
    assert_eq!(v["pending"], 0);
    let (_, v) = get(&app, &alice, &path).await;
    assert_eq!(v["status"], "approved");
    assert_eq!(v["result_id"], made.as_str());
    // 끝난 덧붙이기는 미리 보기도 대상 기억도 없지만 제목은 남는다
    assert!(v["after"].is_null() && v["current"].is_null());
    assert_eq!(v["title"], "제안화면 덧붙이기");
    assert_eq!(v["can_withdraw"], false);

    // 다른 계정의 하나 보기: 전체 기억이고 이 계정의 것이 아니다
    let (_, v) = get(&app, &alice, &format!("/api/pensieve/{made}")).await;
    assert_eq!(v["layer"], "all");
    assert_eq!(v["mine"], false);
    let (_, v) = get(&app, &boss, &format!("/api/pensieve/{made}")).await;
    assert_eq!(v["mine"], true);

    // 고치기 제안 뒤 오너가 먼저 고치면, 지금 rev 를 받아야 승인된다. 관계의 상대는 제목으로 온다
    let made_other = write(boss_id, rule("제안화면 이을 전체 기억"))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p2 = write(
        alice_id,
        json!({ "id": made, "rev": 1, "title": "제안화면 고친 제목", "reason": "다듬기",
                "links": [{ "rel": "related", "to": made_other }] }),
    )["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    write(
        boss_id,
        json!({ "id": made, "rev": 1, "keys": ["제안화면", "proposal", "먼저"] }),
    );
    let path = format!("/api/pensieve/proposals/{p2}");
    let (_, v) = get(&app, &boss, &path).await;
    assert_eq!(v["action"], "update");
    assert_eq!(v["moved"], true);
    assert_eq!(
        (v["base_rev"].as_i64(), v["now_rev"].as_i64()),
        (Some(1), Some(2))
    );
    assert_eq!(v["entry"]["id"], made.as_str());
    assert_eq!(v["fields"][0]["key"], "title");
    assert_eq!(v["fields"][0]["now"], "제안화면 덧붙이기");
    assert_eq!(v["fields"][0]["proposed"], "제안화면 고친 제목");
    assert_eq!(v["reason"], "다듬기");
    // 지금 규칙은 오너가 먼저 고친 것까지, 승인하면 그 위에 제안이 얹힌다
    assert_eq!(v["current"]["title"], "제안화면 덧붙이기");
    assert!(v["current"]["keys"].to_string().contains("먼저"));
    assert_eq!(v["after"]["title"], "제안화면 고친 제목");
    assert!(v["after"]["keys"].to_string().contains("먼저"));
    assert_eq!(v["after"]["id"], made.as_str());
    assert_eq!(v["current_scope"]["off"], Value::Null);
    let links = v["fields"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["key"] == "links")
        .unwrap();
    assert!(links["now"].is_null());
    assert!(links["proposed"][0]["from"].is_null());
    assert_eq!(
        links["proposed"][0]["to"]["title"],
        "제안화면 이을 전체 기억"
    );
    let (status, v) = post(&app, &boss, &format!("{path}/approve"), json!({})).await;
    assert_eq!((status, v["error"].as_str()), (409, Some("changed")), "{v}");
    let (status, v) = post(&app, &boss, &format!("{path}/approve"), json!({ "rev": 2 })).await;
    assert_eq!(status, 200, "{v}");
    let (_, v) = get(&app, &boss, &format!("/api/pensieve/{made}")).await;
    assert_eq!(v["title"], "제안화면 고친 제목");

    // 반려: 사유가 제안한 계정의 알림에 간다
    let p3 = write(alice_id, rule("제안화면 반려될 것"))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/api/pensieve/proposals/{p3}");
    let (status, _) = post(
        &app,
        &boss,
        &format!("{path}/reject"),
        json!({ "note": "이미 있어요" }),
    )
    .await;
    assert_eq!(status, 200);
    let n = last_notice(&app, &alice).await;
    assert_eq!(n["title"], "Pensieve 제안 반려");
    assert_eq!(
        n["text"],
        "덧붙이기: 제안화면 반려될 것 (사유: 이미 있어요)"
    );
    let (_, v) = get(&app, &alice, &path).await;
    assert_eq!(v["status"], "rejected");
    assert_eq!(v["decided_note"], "이미 있어요");

    // 사유 없이도 반려한다. 반려한 것은 오너 목록 아래에 남고 다시 승인할 수 있다
    let p5 = write(alice_id, rule("제안화면 사유 없이 반려"))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let (status, _) = post(
        &app,
        &boss,
        &format!("/api/pensieve/proposals/{p5}/reject"),
        json!({}),
    )
    .await;
    assert_eq!(status, 200);
    assert_eq!(
        last_notice(&app, &alice).await["text"],
        "덧붙이기: 제안화면 사유 없이 반려"
    );
    let p6 = write(alice_id, rule("제안화면 기다리는 것"))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let (_, v) = get(&app, &boss, "/api/pensieve/proposals").await;
    let order: Vec<&str> = v["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(order.first(), Some(&p6.as_str()), "{order:?}");
    assert!(order.contains(&p3.as_str()) && order.contains(&p5.as_str()));
    assert_eq!(v["pending"], 1);
    let (_, v) = get(&app, &boss, &path).await;
    assert_eq!(
        (v["can_approve"].as_bool(), v["can_reject"].as_bool()),
        (Some(true), Some(false))
    );
    assert_eq!(v["after"]["title"], "제안화면 반려될 것");
    let (status, v) = post(&app, &boss, &format!("{path}/approve"), json!({})).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(count_entries("제안화면 반려될 것"), 1);
    post(
        &app,
        &alice,
        &format!("/api/pensieve/proposals/{p6}/withdraw"),
        json!({}),
    )
    .await;

    // 철회: 제안한 계정만, 알림 없이 오너 목록에서 빠진다
    let p4 = write(alice_id, rule("제안화면 거둘 것"))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/api/pensieve/proposals/{p4}");
    let (status, _) = post(&app, &boss, &format!("{path}/withdraw"), json!({})).await;
    assert_eq!(status, 409);
    let before = last_notice(&app, &boss).await["id"].clone();
    let (status, v) = post(&app, &alice, &format!("{path}/withdraw"), json!({})).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(last_notice(&app, &boss).await["id"], before);
    let (_, v) = get(&app, &boss, "/api/pensieve/proposals").await;
    assert_eq!(v["pending"], 0);

    // 내리기 제안: 승인하면 모든 계정에서 내려지고 보관에서 열어 볼 수 있다
    let pid = ok(store::retire(
        &db::conn(),
        who(alice_id),
        &json!({ "id": made, "reason": "더는 맞지 않음" }),
        today(),
    ))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    let path = format!("/api/pensieve/proposals/{pid}");
    let (_, v) = get(&app, &boss, &path).await;
    assert_eq!(v["action"], "retire");
    assert_eq!(v["fields"], json!([]));
    assert_eq!(v["after"], Value::Null);
    assert_eq!(v["can_approve"], true);
    assert_eq!(v["entry"]["title"], "제안화면 고친 제목");
    assert!(v["entry"]["text"].as_str().unwrap().contains("본문"));
    let (status, v) = post(&app, &boss, &format!("{path}/approve"), json!({})).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["id"], made.as_str());
    for who in [&alice, &bob, &boss] {
        let (_, v) = get(&app, who, "/api/pensieve").await;
        assert!(!v.to_string().contains(&made), "내린 것은 목록에 없다");
        assert_eq!(v["off"], Value::Null);
        let (_, v) = get(&app, who, "/api/pensieve?retired=1").await;
        assert!(v["results"].to_string().contains(&made), "보관에 있다: {v}");
        let (status, v) = get(&app, who, &format!("/api/pensieve/{made}")).await;
        assert_eq!(status, 200);
        assert_eq!(v["status"], "retired");
        assert_eq!(v["off"], Value::Null);
    }
    let (_, v) = get(&app, &boss, &path).await;
    assert_eq!(v["status"], "approved");
    assert_eq!(v["result_id"], made.as_str());
    let _ = std::fs::remove_dir_all(&dir);
}
