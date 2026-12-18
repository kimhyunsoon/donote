//! Pensieve 뜻 찾기: 실제 모델로 벡터를 채우고, 앞 5개는 낱말 순서 그대로, 낱말이 안 맞은 것은 meaning 을 달고
//! total 에 세지 않는지, 새로 쓸 때 similar 에 뜻이 가까운 기억이 오는지 본다.
//! 모델 폴더(PENSIEVE_TEST_MODEL_DIR)가 없으면 건너뛴다
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::core::db;
use donote_backend::pensieve::store::{self, Error, Who};
use donote_backend::pensieve::{embed, today};
use donote_backend::{bootstrap, params, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const MODERN: &str = "2026-07-28";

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

async fn make_key(app: &Arc<App>, cookie: &str, name: &str, scopes: Value) -> String {
    let (status, v) = http(
        app,
        "POST",
        "/api/mcp/keys",
        &[("cookie", cookie)],
        Some(json!({ "name": name, "scopes": scopes })),
    )
    .await;
    assert_eq!(status, 200);
    format!("Bearer {}", v["secret"].as_str().unwrap())
}

fn modern(method: &str, params: Value) -> Value {
    let mut params = params;
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": MODERN,
        "io.modelcontextprotocol/clientCapabilities": {}
    });
    json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
}

/// JSON-RPC 응답 전체
async fn raw(app: &Arc<App>, key: &str, method: &str, params: Value) -> Value {
    let (status, v) = http(
        app,
        "POST",
        "/api/mcp",
        &[("authorization", key)],
        Some(modern(method, params)),
    )
    .await;
    assert!(status == 200, "{status} {v}");
    v
}

/// 도구 결과. 실패면 Err(문장과 내용)
async fn tool(app: &Arc<App>, key: &str, name: &str, args: Value) -> Result<Value, Value> {
    let v = raw(
        app,
        key,
        "tools/call",
        json!({ "name": name, "arguments": args }),
    )
    .await;
    let r = &v["result"];
    assert!(r.is_object(), "{v}");
    let text: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    if r["isError"] == true {
        Err(text)
    } else {
        assert_eq!(text, r["structuredContent"]);
        Ok(text)
    }
}

fn ok(r: store::Result<Value>) -> Value {
    match r {
        Ok(v) => v,
        Err(Error::Bad(m)) => panic!("{m}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

fn who(user: i64) -> Who {
    Who { user, key: None }
}

fn memo(title: &str, keys: &[&str], body: &str) -> Value {
    json!({
        "kind": "rule", "subtype": "default", "title": title,
        "body": [{ "t": "text", "c": [body] }],
        "areas": ["dev"], "keys": keys,
        "sources": [{ "kind": "conversation" }], "basis": "user",
    })
}

fn search(user: i64, q: &str) -> Value {
    let qv = embed::query(q);
    assert!(qv.is_some(), "질의 벡터");
    ok(store::search_with(
        &db::conn(),
        who(user),
        &json!({ "query": q }),
        today(),
        qv.as_deref(),
    ))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_embed() {
    let Ok(model) = std::env::var("PENSIEVE_TEST_MODEL_DIR") else {
        eprintln!("PENSIEVE_TEST_MODEL_DIR 가 없어 건너뜀");
        return;
    };
    let dir = std::env::temp_dir().join(format!("donote-pv-embed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        std::env::set_var("PENSIEVE_SEED", "0");
        // 뒤에서 채우는 스레드 없이 이 시험이 직접 띄우고 채운다
        std::env::set_var("PENSIEVE_EMBED", "off");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let boss = db::get(
        &db::conn(),
        "SELECT id FROM users WHERE username = ?",
        params!["boss"],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "id"))
    .unwrap();

    let target = ok(store::write(
        &db::conn(),
        who(boss),
        &memo(
            "운영 서버를 바꾸기 직전마다 명령을 보이고 승인받는다",
            &["운영서버", "server", "승인", "approve"],
            "NUC 같은 운영 서버에 명령을 실행하기 전에 무엇을 할지 보이고 허락을 받는다.",
        ),
        today(),
    ))["id"]
        .as_str()
        .unwrap()
        .to_string();
    // 배포라는 낱말이 든 기억 7개: 앞 5개를 채운다
    for i in 0..7 {
        ok(store::write(
            &db::conn(),
            who(boss),
            &memo(
                &format!("배포 규칙 {i}: 커밋 메시지 접두어"),
                &["배포", "deploy", &format!("규칙{i}")],
                "배포 전에 커밋 메시지를 확인한다.",
            ),
            today(),
        ));
    }
    let mut period = String::new();
    for (t, k) in [
        ("화면 문구는 마침표로 끝낸다", ["문구", "copy", "마침표"]),
        (
            "안드로이드 시험은 새 탭으로",
            ["안드로이드", "android", "탭"],
        ),
        (
            "README 에 변경 이력을 넣지 않는다",
            ["readme", "변경이력", "문서"],
        ),
    ] {
        let id = ok(store::write(
            &db::conn(),
            who(boss),
            &memo(t, &k, t),
            today(),
        ))["id"]
            .as_str()
            .unwrap()
            .to_string();
        if t.contains("마침표") {
            period = id;
        }
    }

    // 모델이 떠도 벡터가 다 차기 전에는 쓰지 않는다
    embed::load(&model).unwrap();
    assert!(embed::query("아무 질의").is_none());
    embed::fill_all().unwrap();
    assert!(embed::ready().is_some());
    let filled: i64 = db::get(&db::conn(), "SELECT COUNT(*) AS n FROM pv_vecs", params![])
        .unwrap()
        .and_then(|r| db::int(&r, "n"))
        .unwrap();
    assert_eq!(filled, 11);

    // 낱말은 하나도 안 맞고 뜻만 가깝다
    let v = search(boss, "UI 텍스트 문장 마무리 피리어드");
    assert_eq!(v["total"], 0, "{v}");
    let list = v["results"].as_array().unwrap();
    assert!(list.iter().any(|x| x["id"] == period.as_str()), "{v}");
    assert!(list.iter().all(|x| x["meaning"] == true), "{v}");

    // 뜻이 충분히 가깝지 않으면 넣지 않는다(이 모델은 무관한 글도 0.8 대)
    let v = search(boss, "이폼싸인 템플릿 회사 도장 자리");
    assert_eq!(v["results"], json!([]), "{v}");

    // 낱말로 맞은 앞 5개는 그대로이고 뜻으로만 맞은 것은 그 뒤에 온다(커밋은 채움 기억 7개에 든 낱말)
    let plain = ok(store::search(
        &db::conn(),
        who(boss),
        &json!({ "query": "커밋 UI 텍스트 문장 마무리 피리어드" }),
        today(),
    ));
    let v = search(boss, "커밋 UI 텍스트 문장 마무리 피리어드");
    let first = |v: &Value| -> Vec<Value> {
        v["results"].as_array().unwrap()[..5]
            .iter()
            .map(|x| x["id"].clone())
            .collect()
    };
    assert_eq!(first(&plain), first(&v));
    assert_eq!(v["total"], plain["total"]);
    let pos = v["results"]
        .as_array()
        .unwrap()
        .iter()
        .position(|x| x["id"] == period.as_str());
    assert!(pos.is_some_and(|p| p >= 5), "{v}");

    // 글이 그대로면 기한만 바뀌어도 다시 만들지 않는다
    let before: Vec<u8> = db::conn()
        .query_row(
            "SELECT vec FROM pv_vecs WHERE entry_id = ?1",
            [&target],
            |r| r.get(0),
        )
        .unwrap();
    db::conn()
        .execute(
            "UPDATE pv_entries SET rev = rev + 1 WHERE id = ?1",
            [&target],
        )
        .unwrap();
    assert_eq!(embed::fill(16).unwrap(), 1);
    let (after, rev): (Vec<u8>, i64) = db::conn()
        .query_row("SELECT v.vec, v.rev - e.rev FROM pv_vecs v JOIN pv_entries e ON e.id = v.entry_id WHERE v.entry_id = ?1", [&target], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap();
    assert_eq!(before, after);
    assert_eq!(rev, 0);

    // 새로 쓸 때 낱말은 달라도 뜻이 가까운 기억은 similar 에 meaning 으로 온다
    let args = memo(
        "운영 서버 명령은 실행 전에 보여 주고 승인을 받는다",
        &["nuc", "명령실행", "허락"],
        "운영 서버에서 명령을 실행하기 전에 무엇을 할지 보이고 사용자 승인을 받는다.",
    );
    let pv = embed::passage_of(&args);
    let out = ok(store::write_with(
        &db::conn(),
        who(boss),
        &args,
        today(),
        pv.as_deref(),
    ));
    let near = out["similar"].as_array().cloned().unwrap_or_default();
    assert!(near.iter().any(|x| x["id"] == target.as_str()), "{out}");

    // MCP 도구 길: 질의 벡터를 연결 전에 만들어 같은 결과를 내고, 새로 쓸 때 similar 가 온다
    let cookie = login(&app, "boss").await;
    let key = make_key(&app, &cookie, "뜻", json!(["pensieve:write"])).await;
    let v = tool(
        &app,
        &key,
        "pensieve_search",
        json!({ "query": "UI 텍스트 문장 마무리 피리어드" }),
    )
    .await
    .unwrap();
    assert_eq!(v["total"], 0, "{v}");
    assert!(
        v["results"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == period.as_str() && x["meaning"] == true),
        "{v}"
    );
    let v = tool(
        &app,
        &key,
        "pensieve_write",
        memo(
            "운영 서버에 명령을 내기 전에는 보여 주고 승인받기",
            &["nuc", "명령", "허락"],
            "운영 서버에 명령을 내기 전에 무엇을 할지 보이고 사용자 승인을 받는다.",
        ),
    )
    .await
    .unwrap();
    assert!(
        v["similar"]
            .as_array()
            .is_some_and(|l| l.iter().any(|x| x["id"] == target.as_str())),
        "{v}"
    );

    // 만료된 기억(기한 지난 사실)은 뜻으로만 가까워도 넣지 않는다
    db::conn()
        .execute(
            "UPDATE pv_entries SET basis = 'ai', review_due = '2026-01-01' WHERE id = ?1",
            [&period],
        )
        .unwrap();
    let v = search(boss, "UI 텍스트 문장 마무리 피리어드");
    assert!(
        v["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["id"] != period.as_str()),
        "{v}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
