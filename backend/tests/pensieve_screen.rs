//! 화면의 Pensieve 열람 API. 세션 오너의 기억(과 끄지 않은 전체 기억)만 보인다
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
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

async fn make_key(app: &Arc<App>, cookie: &str) -> String {
    let (status, v) = http(
        app,
        "POST",
        "/api/mcp/keys",
        &[("cookie", cookie)],
        Some(json!({ "name": "노트북", "scopes": ["pensieve:write"] })),
    )
    .await;
    assert_eq!(status, 200);
    format!("Bearer {}", v["secret"].as_str().unwrap())
}

async fn tool(app: &Arc<App>, key: &str, name: &str, args: Value) -> Value {
    let msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": name,
            "arguments": args,
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}
            }
        }
    });
    let (status, v) = http(
        app,
        "POST",
        "/api/mcp",
        &[("authorization", key)],
        Some(msg),
    )
    .await;
    assert_eq!(status, 200, "{v}");
    let r = &v["result"];
    assert_eq!(r["isError"], false, "{v}");
    r["structuredContent"].clone()
}

async fn get(app: &Arc<App>, cookie: &str, path: &str) -> (u16, Value) {
    http(app, "GET", path, &[("cookie", cookie)], None).await
}

fn ids(v: &Value) -> Vec<&str> {
    v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap())
        .collect()
}

fn conv() -> Value {
    json!([{ "kind": "conversation" }])
}

fn ks() -> Value {
    json!(["시험", "test", "기억"])
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pensieve_screen() {
    let dir = std::env::temp_dir().join(format!("donote-pensieve-screen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES ('other', ?, 'other')",
        params![password::hash_sync("secret-pw")],
    )
    .unwrap();
    let mine = login(&app, "tester").await;
    let theirs = login(&app, "other").await;
    let (w, tw) = (make_key(&app, &mine).await, make_key(&app, &theirs).await);

    // 내 기억: 규칙 하나를 두 번 고치고 프로젝트에 잇고, 사례는 내린다
    let rule = tool(&app, &w, "pensieve_write", json!({ "kind": "rule", "subtype": "must", "title": "처음 제목", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user", "body": [{ "t": "text", "c": ["처음 본문"] }] })).await;
    let rule_id = rule["id"].as_str().unwrap().to_string();
    tool(&app, &w, "pensieve_write", json!({ "id": rule_id, "rev": 1, "title": "고친 제목", "body": [{ "t": "toggle", "c": ["접힘"] }, { "t": "text", "c": ["새 본문"] }], "reason": "다듬음" })).await;
    let project = tool(&app, &w, "pensieve_write", json!({ "kind": "project", "title": "donote", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user" })).await;
    let project_id = project["id"].as_str().unwrap().to_string();
    tool(
        &app,
        &w,
        "pensieve_link",
        json!({ "add": [{ "from": rule_id, "to": project_id, "rel": "applies_to" }] }),
    )
    .await;
    let case = tool(&app, &w, "pensieve_write", json!({ "kind": "case", "subtype": "fix", "title": "내린 사례", "areas": ["ops"], "keys": ks(), "sources": conv(), "basis": "ai", "body": [{ "t": "text", "c": ["참조 ", { "memory": rule_id }] }] })).await;
    let case_id = case["id"].as_str().unwrap().to_string();
    tool(
        &app,
        &w,
        "pensieve_retire",
        json!({ "id": case_id, "reason": "더 맞지 않음" }),
    )
    .await;
    let chore = tool(&app, &w, "pensieve_write", json!({ "kind": "chore", "title": "손으로 하는 보고", "areas": ["work"], "keys": ks(), "sources": conv(), "basis": "user", "body": [{ "t": "text", "c": ["매달"] }] })).await;
    let chore_id = chore["id"].as_str().unwrap().to_string();

    // 남의 기억
    let other = tool(&app, &tw, "pensieve_write", json!({ "kind": "rule", "subtype": "must", "title": "남의 규칙", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user", "body": [{ "t": "text", "c": ["남"] }] })).await;
    let other_id = other["id"].as_str().unwrap().to_string();

    // 로그인 없이는 못 본다
    for path in [
        "/api/pensieve".to_string(),
        format!("/api/pensieve/{rule_id}"),
        format!("/api/pensieve/{rule_id}/history"),
        format!("/api/pensieve/{rule_id}/history/1"),
    ] {
        let (status, _) = http(&app, "GET", &path, &[], None).await;
        assert_eq!(status, 401, "{path}");
    }

    // 목록: 할 일 후보까지 넣고 내린 것은 보관에서만, 개수는 유효한 것만
    let (status, v) = get(&app, &mine, "/api/pensieve").await;
    assert_eq!(status, 200, "{v}");
    let list = ids(&v);
    assert!(
        list.contains(&rule_id.as_str())
            && list.contains(&project_id.as_str())
            && list.contains(&chore_id.as_str()),
        "{v}"
    );
    assert!(
        !list.contains(&case_id.as_str()) && !list.contains(&other_id.as_str()),
        "{v}"
    );
    assert_eq!(v["counts"]["rule"], 1);
    assert_eq!(v["counts"]["case"], 0);
    assert_eq!(v["counts"]["chore"], 1);
    assert_eq!(v["overdue"], 0);
    assert_eq!(v["stored"], 4);
    // 계층으로 거르기
    let (status, v) = get(&app, &mine, "/api/pensieve?layer=personal&kind=rule").await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(ids(&v), [rule_id.as_str()]);
    assert_eq!(v["stored"], 4);
    assert_eq!(v["teams"], json!([]));
    let (status, v) = get(&app, &mine, "/api/pensieve?layer=t_none").await;
    assert_eq!(status, 200, "{v}");
    assert!(ids(&v).is_empty(), "{v}");
    assert_eq!(v["stored"], 0);
    let (_, v) = get(&app, &mine, "/api/pensieve?retired=1").await;
    assert_eq!(ids(&v), [case_id.as_str()]);
    let (_, v) = get(&app, &mine, "/api/pensieve?kind=rule&q=%EA%B3%A0%EC%B9%9C").await;
    assert_eq!(ids(&v), [rule_id.as_str()]);
    let (_, v) = get(&app, &mine, "/api/pensieve?q=%EB%82%A8%EC%9D%98").await;
    assert!(ids(&v).is_empty(), "{v}");
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET review_due = '2000-01-01' WHERE id = ?",
        params![&chore_id],
    )
    .unwrap();
    let (_, v) = get(&app, &mine, "/api/pensieve?due=1").await;
    assert_eq!(ids(&v), [chore_id.as_str()]);
    // 할 일은 사실이라 기한 뒤 30일이 더 지나면 만료로 보이고, 기한 지난 목록에 함께 나온다
    assert_eq!(v["results"][0]["status"], "expired");
    assert_eq!(v["overdue"], 1);
    // 기한 지난 것은 보관과 함께 보이므로 종류별 개수에서 빠진다
    assert_eq!(v["counts"]["chore"], 0);
    let (status, _) = get(&app, &mine, "/api/pensieve?kind=nope").await;
    assert_eq!(status, 400);

    // 관계도: 보이는 지금 기억과 관계만. 내린 것과 남의 것은 없다
    let (status, _) = http(&app, "GET", "/api/pensieve/graph", &[], None).await;
    assert_eq!(status, 401);
    let (status, v) = get(&app, &mine, "/api/pensieve/graph").await;
    assert_eq!(status, 200, "{v}");
    let mut seen: Vec<&str> = v["memories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    seen.sort_unstable();
    let mut want = [rule_id.as_str(), project_id.as_str(), chore_id.as_str()];
    want.sort_unstable();
    assert_eq!(seen, want, "{v}");
    assert_eq!(
        v["links"],
        json!([{ "from": rule_id, "to": project_id, "rel": "applies_to" }])
    );
    let (_, v) = get(&app, &theirs, "/api/pensieve/graph").await;
    assert_eq!(v["links"], json!([]), "{v}");
    assert!(!v.to_string().contains(&rule_id), "{v}");

    // 하나 보기: 본문의 블럭 id 가 남고, 관계와 참조한 기억의 이름이 있다
    let (status, v) = get(&app, &mine, &format!("/api/pensieve/{rule_id}")).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["title"], "고친 제목");
    assert_eq!(v["rev"], 2);
    assert!(
        v["body"][0]["id"]
            .as_str()
            .is_some_and(|b| b.starts_with("b_")),
        "{v}"
    );
    assert!(
        v.get("history").is_none() && v.get("user_id").is_none(),
        "{v}"
    );
    let links = v["links"].as_array().unwrap();
    assert!(
        links
            .iter()
            .any(|l| l["id"] == project_id && l["rel"] == "applies_to" && l["dir"] == "out"),
        "{v}"
    );
    let (_, v) = get(&app, &mine, &format!("/api/pensieve/{case_id}")).await;
    assert_eq!(v["status"], "retired");
    assert_eq!(v["memories"][&rule_id]["title"], "고친 제목");

    // 이력: 최근 것이 먼저, 관계에는 상대 제목, 쓴 키 이름
    let (status, v) = get(&app, &mine, &format!("/api/pensieve/{rule_id}/history")).await;
    assert_eq!(status, 200, "{v}");
    let h = v["history"].as_array().unwrap();
    let actions: Vec<&str> = h.iter().map(|x| x["action"].as_str().unwrap()).collect();
    assert_eq!(actions, ["link", "update", "create"]);
    assert_eq!(h[0]["link"]["title"], "donote");
    assert_eq!(h[1]["reason"], "다듬음");
    assert_eq!(h[2]["key"], "노트북");
    assert!(h.iter().all(|x| x.get("before").is_none()), "{v}");

    // 그때의 본문: rev 1 은 고치기 전, rev 2 는 지금, 없는 rev 는 404
    let (status, v) = get(&app, &mine, &format!("/api/pensieve/{rule_id}/history/1")).await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["title"], "처음 제목");
    assert_eq!(v["rev"], 1);
    assert_eq!(v["body"][0]["c"][0], "처음 본문");
    assert!(v.get("user_id").is_none(), "{v}");
    let (_, v) = get(&app, &mine, &format!("/api/pensieve/{rule_id}/history/2")).await;
    assert_eq!(v["title"], "고친 제목");
    assert_eq!(v["body"][1]["c"][0], "새 본문");
    let (_, v) = get(&app, &mine, &format!("/api/pensieve/{case_id}/history/1")).await;
    assert_eq!(v["title"], "내린 사례");
    for rev in ["3", "0", "x"] {
        let (status, _) = get(
            &app,
            &mine,
            &format!("/api/pensieve/{rule_id}/history/{rev}"),
        )
        .await;
        assert_eq!(status, 404, "{rev}");
    }

    // 다른 계정의 기억은 없는 id 와 같다
    for (cookie, id) in [(&theirs, &rule_id), (&theirs, &case_id), (&mine, &other_id)] {
        for path in [
            format!("/api/pensieve/{id}"),
            format!("/api/pensieve/{id}/history"),
            format!("/api/pensieve/{id}/history/1"),
        ] {
            let (status, v) = get(&app, cookie, &path).await;
            assert_eq!(status, 404, "{path} {v}");
            assert_eq!(v, json!({ "error": "not_found" }), "{path}");
        }
    }
    let (_, v) = get(&app, &theirs, "/api/pensieve").await;
    assert_eq!(ids(&v), [other_id.as_str()]);
    assert_eq!(v["counts"]["rule"], 1);
    assert_eq!(v["counts"]["project"], 0);
    let (status, _) = get(&app, &mine, "/api/pensieve/m_none").await;
    assert_eq!(status, 404);

    // 보관: 로그인과 오너가 있어야 하고, 남의 것과 없는 것은 없는 id 와 같다
    let retire = |id: &str| format!("/api/pensieve/{id}/retire");
    let (status, _) = http(&app, "POST", &retire(&chore_id), &[], Some(json!({}))).await;
    assert_eq!(status, 401);
    for (cookie, id) in [(&theirs, &chore_id), (&mine, &other_id)] {
        let (status, v) = http(
            &app,
            "POST",
            &retire(id),
            &[("cookie", cookie)],
            Some(json!({})),
        )
        .await;
        assert_eq!(status, 404, "{id} {v}");
    }
    let (status, v) = http(
        &app,
        "POST",
        &retire(&chore_id),
        &[("cookie", &mine)],
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 200, "{v}");
    assert_eq!(v["status"], "retired");
    let (_, v) = get(&app, &mine, &format!("/api/pensieve/{chore_id}")).await;
    assert_eq!(v["status"], "retired", "{v}");
    let (_, v) = get(&app, &mine, &format!("/api/pensieve/{chore_id}/history")).await;
    assert_eq!(v["history"][0]["action"], "retire", "{v}");
    assert_eq!(v["history"][0]["reason"], "화면에서 보관", "{v}");
    let (status, v) = http(
        &app,
        "POST",
        &retire(&chore_id),
        &[("cookie", &mine)],
        Some(json!({})),
    )
    .await;
    assert_eq!(status, 409, "{v}");
    assert_eq!(v, json!({ "error": "conflict" }));
    let (_, v) = get(&app, &theirs, &format!("/api/pensieve/{other_id}")).await;
    assert_eq!(v["status"], "valid", "{v}");

    let _ = std::fs::remove_dir_all(&dir);
}
