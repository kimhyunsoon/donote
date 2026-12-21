use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::backup::push;
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::pensieve::{self, allowed, body, secret, store};
use donote_backend::{bootstrap, params, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const MODERN: &str = "2026-07-28";

#[test]
fn secret_shapes() {
    let caught = [
        "-----BEGIN OPENSSH PRIVATE KEY-----",
        "키는 sk-ant-api03-abcdefghijklmnopqrstuvwx 이다",
        "ghp_abcdefghijklmnopqrstuvwxyz0123456789",
        "xoxb-1234567890-abcdefghij",
        "AKIAABCDEFGHIJKLMNOP",
        concat!("AIza", "SyA1234567890abcdefghijklmnopqrstuv"),
        "dn_0123456789abcdefghijABCDEFGHIJ0123456789xyz",
        "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dozjgNryP4J3jVmNHl0w5N",
        "postgres://app:s3cretPw9@db.local:5432/main",
        "DB_PASSWORD=hunter22abc",
        "api_key: \"a8f9c0d1e2f3a4b5\"",
        "주민번호 900101-1234567",
        "ENCRYPTION_KEY=9f86d081884c7d659a2feaa0c55ad015",
    ];
    for c in caught {
        assert!(secret::find(c).is_some(), "{c}");
    }
    let passed = [
        "연락은 someone@example.org 나 010-1234-5678 로",
        "커밋 e7126613bc0d2e9a6f1a7c4b5d8e9f0a1b2c3d4e 에서 고침",
        "password=${DB_PASSWORD}",
        "token: <비밀값>",
        "TOKEN=MCP_KEY",
        "max_tokens: 4096",
        "https://user@github.com/x/y",
        "postgres://app:<비밀값>@db/main",
        "access_token 은 1시간 뒤 끝난다",
    ];
    for p in passed {
        assert_eq!(secret::find(p), None, "{p}");
    }
}

#[test]
fn link_rules() {
    let ok = [
        ("found_in", ("chore", ""), ("project", "")),
        ("affects", ("chore", ""), ("project", "")),
        ("follows", ("project", ""), ("rule", "must")),
        ("applies_to", ("case", "fix"), ("project", "")),
        ("applies_to", ("chore", ""), ("project", "")),
        ("proposes", ("chore", ""), ("rule", "default")),
        ("supersedes", ("rule", "must"), ("rule", "default")),
        ("related", ("chore", ""), ("case", "howto")),
    ];
    for (rel, a, b) in ok {
        assert!(allowed(rel, a, b).is_ok(), "{rel}");
    }
    let bad = [
        ("follows", ("rule", "must"), ("project", "")),
        ("applies_to", ("project", ""), ("rule", "must")),
        ("supersedes", ("rule", "must"), ("case", "fix")),
        ("related", ("project", ""), ("rule", "must")),
        ("uses", ("project", ""), ("case", "howto")),
        ("matches", ("chore", ""), ("case", "fix")),
    ];
    for (rel, a, b) in bad {
        assert!(allowed(rel, a, b).is_err(), "{rel}");
    }
}

#[test]
fn start_paths() {
    assert!(store::under("~/workspace/donote", "~/workspace/donote"));
    assert!(store::under(
        "~/workspace/donote/backend",
        "~/workspace/donote/"
    ));
    assert!(store::under("~/workspace/acme/widget", "~/workspace/acme"));
    assert!(!store::under(
        "~/workspace/acme/widget-cad",
        "~/workspace/acme/widget"
    ));
    assert!(!store::under("~/workspace/donoti", "~/workspace/donote"));
    assert!(!store::under("~/workspace", "~/workspace/donote"));
    assert!(!store::under("~/workspace", ""));
}

#[test]
fn start_text_cut() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
    let house = vec![json!({ "id": "m_h", "title": "읽기", "text": "세션 처음에 한 번" })];
    let mut global = vec![
        json!({ "id": "m_must", "kind": "rule", "subtype": "must", "title": "지킬 것", "basis": "user", "status": "valid", "line": "꼭" }),
    ];
    for i in 0..80 {
        global.push(json!({ "id": format!("m_d{i}"), "kind": "rule", "subtype": "default", "title": format!("기본 {i}"), "basis": "ai", "status": "valid", "line": "가".repeat(120) }));
    }
    let mut items = vec![
        json!({ "id": "m_pm", "kind": "rule", "subtype": "must", "title": "프로젝트 지킬 것", "basis": "user", "status": "overdue" }),
    ];
    for i in 0..60 {
        items.push(json!({ "id": format!("m_c{i}"), "kind": "case", "subtype": "fix", "title": format!("사례 {i} {}", "나".repeat(80)), "basis": "ai", "status": "valid" }));
    }
    let start = json!({ "global": global, "projects": [{ "id": "m_p", "title": "앱", "items": items }], "overdue": 5, "overdue_facts": 3, "expired": 1, "overdue_ask": 2 });
    let text = store::start_text(&house, &start, Some("~/workspace/app"), today);
    assert!(
        text.chars().count() <= store::START_MAX,
        "{}",
        text.chars().count()
    );
    assert!(text.contains("세션 처음에 한 번"));
    assert!(text.contains("[rule must] 지킬 것 (m_must): 꼭"));
    assert!(text.contains("[rule must, 기한 지남] 프로젝트 지킬 것 (m_pm)"));
    assert!(!text.contains("사례 59 "), "뒤쪽 사례부터 뺀다");
    assert!(text.contains("를 뺐다"));
    // 기한 지남 알림은 사실(확인)과 선호 규칙(묶어 묻기)을 나눈다
    assert!(
        text.contains("기한 지난 사실 3개(만료 1개는 묶음에서 빠짐)는 묻지 않고"),
        "{text}"
    );
    assert!(
        text.contains("고치고, 선호 규칙 2개는") && text.contains("질문 창 하나로 묶어 묻는다"),
        "{text}"
    );
    let small = json!({ "global": [], "projects": [], "overdue": 0 });
    let text = store::start_text(&house, &small, Some("~/x"), today);
    assert!(text.contains("맞는 프로젝트 기억이 없다") && !text.contains("뺐다"));
    // 쓰기 쪽 안의 규칙은 제목과 첫 줄만, 읽기 쪽은 전문
    let house = vec![
        json!({ "id": "m_r", "title": "읽기 규칙", "text": "첫 줄 읽기\n둘째 줄 읽기", "phase": "read" }),
        json!({ "id": "m_w", "title": "쓰기 규칙", "text": "첫 줄 쓰기\n둘째 줄 쓰기", "phase": "write" }),
    ];
    let text = store::start_text(&house, &small, None, today);
    assert!(text.contains("둘째 줄 읽기") && text.contains("첫 줄 쓰기"));
    assert!(!text.contains("둘째 줄 쓰기"));
}

#[test]
fn start_text_cut_keeps_front_defaults() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 11).unwrap();
    let house = vec![json!({ "id": "m_h", "title": "읽기", "text": "세션 처음에 한 번" })];
    let global: Vec<_> = (0..400)
        .map(|i| json!({ "id": format!("m_d{i}"), "kind": "rule", "subtype": "default", "title": format!("기본 규칙 {i}번"), "basis": "user", "status": "valid" }))
        .collect();
    let items = vec![
        json!({ "id": "m_pd", "kind": "rule", "subtype": "default", "title": "프로젝트 기본", "basis": "user", "status": "valid" }),
        json!({ "id": "m_pc", "kind": "case", "subtype": "fix", "title": "프로젝트 사례", "basis": "ai", "status": "valid" }),
    ];
    let start = json!({ "global": global, "projects": [{ "id": "m_p", "title": "앱", "items": items }], "overdue": 0 });
    let text = store::start_text(&house, &start, Some("~/workspace/app"), today);
    assert!(text.chars().count() <= store::START_HOOK_MAX);
    assert!(text.contains("(m_d0)"), "앞쪽 default 는 남는다");
    assert!(
        text.contains("(기본 규칙 "),
        "상한에 걸린 기본 규칙은 정리를 제안한다"
    );
    assert!(!text.contains("(m_d399)"), "뒤쪽 default 부터 뺀다");
    assert!(
        text.contains("프로젝트 기본 (m_pd)"),
        "프로젝트 default 는 전역 default 보다 오래 남는다"
    );
    assert!(!text.contains("프로젝트 사례"));
    let n: usize = text
        .split("길어서 기억 ")
        .nth(1)
        .and_then(|t| t.split('개').next())
        .and_then(|t| t.parse().ok())
        .unwrap();
    let kept = (0..400)
        .filter(|i| text.contains(&format!("(m_d{i})")))
        .count();
    assert_eq!(n, 400 - kept + 1, "뺀 기억 수가 맞다");
}

#[test]
fn body_subset() {
    let ok = json!([
        { "t": "heading", "level": 2, "c": ["제목"] },
        { "id": "b_old", "rev": 3, "t": "text", "c": ["글 ", { "s": "굵게", "b": true }, { "page": "p_abc" }, { "memory": "m_abc" }] },
        { "t": "code", "lang": "rust", "c": ["fn main() {}"] },
        { "t": "check", "on": false, "c": ["할 일"], "indent": 1 }
    ]);
    let b = body::parse(&ok).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(b.blocks.len(), 4);
    assert_eq!(b.memories, vec!["m_abc".to_string()]);
    assert_ne!(b.blocks[1]["id"], "b_old");
    assert!(b.blocks[1].get("rev").is_none());
    for (bad, word) in [
        (
            json!([{ "t": "remind", "at": "2026-12-01T10:00", "c": [] }]),
            "remind",
        ),
        (
            json!([{ "t": "table", "view": "table", "table": "t_x" }]),
            "table",
        ),
        (json!([{ "t": "text", "c": [{ "user": 1 }] }]), "user"),
        (json!([{ "t": "text", "c": [{ "file": "f_1" }] }]), "file"),
        (
            json!([{ "t": "text", "c": [{ "memory": "nope" }] }]),
            "memory",
        ),
        (json!([{ "t": "heading", "c": ["x"] }]), "level"),
        (json!("그냥 글"), "목록"),
    ] {
        let e = body::parse(&bad).err().unwrap().join(" ");
        assert!(e.contains(word), "{e}");
    }
    let long = json!([{ "t": "text", "c": ["가".repeat(30_000)] }]);
    assert!(body::parse(&long).err().unwrap()[0].contains("너무 길어요"));
}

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

fn err(v: Result<Value, Value>) -> String {
    match v {
        Ok(v) => panic!("성공하면 안 된다: {v}"),
        Err(e) => e["error"].as_str().unwrap().to_string(),
    }
}

fn conv() -> Value {
    json!([{ "kind": "conversation" }])
}

fn ks() -> Value {
    json!(["시험", "test", "기억"])
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

/// 처음 설정: 제안, 붙일 글 보기, 마치기, 거절. `mine_w` 는 안의 규칙이 없는 계정의 쓰기 키
async fn setup_flow(app: &Arc<App>, mine_w: &str) {
    for name in ["fresh", "nope"] {
        db::run(
            &db::conn(),
            "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
            params![name, password::hash_sync("secret-pw"), name],
        )
        .unwrap();
    }
    let fresh = login(app, "fresh").await;
    let nope = login(app, "nope").await;
    let fw = make_key(app, &fresh, "처음", json!(["pensieve:write"])).await;
    let fr = make_key(app, &fresh, "처음 읽기", json!(["pensieve:read"])).await;
    let nw = make_key(app, &nope, "안 함", json!(["pensieve:write"])).await;
    let (fw, fr, nw) = (fw.as_str(), fr.as_str(), nw.as_str());

    // 쓰기 키는 제안을 묶음 맨 위와 안내 둘 다에서 받는다
    let brief = tool(app, fw, "pensieve_guide", json!({ "brief": true }))
        .await
        .unwrap();
    let text = brief["text"].as_str().unwrap();
    let offer = text.find("## 처음 설정 (제안)").expect("제안이 있다");
    assert!(offer < text.find("## 안의 규칙").unwrap(), "맨 위에 둔다");
    let full = tool(app, fw, "pensieve_guide", json!({})).await.unwrap();
    assert_eq!(full["setup"], store::SETUP_OFFER);
    assert!(full.get("rules_note").is_none());
    let note = raw(app, fw, "server/discover", json!({})).await["result"]["instructions"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(note.contains("처음 설정 전"), "{note}");
    let note = raw(app, fr, "server/discover", json!({})).await["result"]["instructions"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!note.contains("처음 설정 전"), "읽기 키에는 안내 줄이 없다");
    let brief = tool(app, fr, "pensieve_guide", json!({ "brief": true }))
        .await
        .unwrap();
    assert!(
        brief["text"]
            .as_str()
            .unwrap()
            .contains(store::SETUP_READ_ONLY)
    );
    let v = raw(
        app,
        fr,
        "tools/call",
        json!({ "name": "pensieve_setup", "arguments": { "action": "preview" } }),
    )
    .await;
    assert_eq!(v["error"]["code"], -32602, "읽기 키에는 설정 도구가 없다");

    // preview 는 AI 도구에 붙일 글만 보이고 쓰지 않는다
    let pv = tool(app, fw, "pensieve_setup", json!({ "action": "preview" }))
        .await
        .unwrap();
    assert!(pv.get("rules").is_none(), "기본 규칙은 보이지 않는다: {pv}");
    assert!(pv.get("hand_made").is_none());
    assert!(pv["note"].as_str().unwrap().contains("회사 계층"));
    let allow = pv["claude_code"]["allow"].to_string();
    assert!(allow.contains("pensieve_write"));
    for no in ["pensieve_retire", "pensieve_forget", "pensieve_setup"] {
        assert!(!allow.contains(no), "{no} 는 허용 목록에 넣지 않는다");
    }
    assert!(pv["claude_code"]["claude_md"].is_string());
    assert!(pv["claude_ai"].is_string());
    let count = |user: &str| {
        db::all(
            &db::conn(),
            "SELECT e.id FROM pv_entries e JOIN users u ON u.id = e.user_id WHERE u.username = ?",
            params![user],
        )
        .unwrap()
        .len()
    };
    assert_eq!(count("fresh"), 0);

    // apply 는 규칙을 복사하지 않고 마친 것으로만 적는다. pick 은 쓰지 않는다
    let done = tool(
        app,
        fw,
        "pensieve_setup",
        json!({ "action": "apply", "pick": ["d1", "d7"] }),
    )
    .await
    .unwrap();
    assert_eq!(done["state"], "done");
    assert_eq!(done["changed"], json!([]));
    let note = done["note"].as_str().unwrap();
    assert!(
        note.starts_with(store::SETUP_APPLIED) && note.contains("pick"),
        "{note}"
    );
    assert_eq!(count("fresh"), 0);
    let again = tool(app, fw, "pensieve_setup", json!({ "action": "apply" }))
        .await
        .unwrap();
    assert_eq!(again["note"], store::SETUP_APPLIED);
    assert_eq!(count("fresh"), 0);

    // 설정을 마치면 제안도 안내 줄도 없다
    let full = tool(app, fw, "pensieve_guide", json!({})).await.unwrap();
    assert!(full.get("setup").is_none());
    let note = raw(app, fw, "server/discover", json!({})).await["result"]["instructions"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!note.contains("처음 설정 전"));
    let late = tool(app, fw, "pensieve_setup", json!({ "action": "decline" }))
        .await
        .unwrap();
    assert_eq!(late["state"], "done", "마친 설정은 거절로 바뀌지 않는다");

    // 거절하면 한 줄만 남고 쓰기는 없다. 그 뒤에도 원하면 설정된다
    let no = tool(app, nw, "pensieve_setup", json!({ "action": "decline" }))
        .await
        .unwrap();
    assert_eq!(no["state"], "declined");
    assert_eq!(count("nope"), 0);
    let brief = tool(app, nw, "pensieve_guide", json!({ "brief": true }))
        .await
        .unwrap();
    let text = brief["text"].as_str().unwrap();
    assert!(text.contains(store::SETUP_DECLINED_LINE) && !text.contains("(제안)"));
    let note = raw(app, nw, "server/discover", json!({})).await["result"]["instructions"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(!note.contains("처음 설정 전"));

    // 거절만 한 계정도 내보내기에 남는다
    let Ok(out) = store::export(&db::conn()) else {
        panic!("내보내기 실패")
    };
    assert!(
        out.iter()
            .any(|(k, v)| k.ends_with("/setup.jsonl") && v.contains("declined")),
        "{:?}",
        out.keys().collect::<Vec<_>>()
    );

    // 이 계정(시험의 주 계정)은 아직 묻지 않은 상태 그대로다
    let full = tool(app, mine_w, "pensieve_guide", json!({}))
        .await
        .unwrap();
    assert_eq!(full["setup"], store::SETUP_OFFER);
}

// DB 연결이 프로세스에 하나라 서버를 쓰는 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pensieve_tools() {
    let dir = std::env::temp_dir().join(format!("donote-pensieve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 서버 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "tester");
        // 빈 Pensieve 에서 시작한다. 기본 규칙 채우기는 pensieve_seed 시험이 본다
        std::env::set_var("PENSIEVE_SEED", "0");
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
    let w = make_key(&app, &mine, "노트북", json!(["pensieve:write"])).await;
    let r = make_key(&app, &mine, "읽기만", json!(["pensieve:read"])).await;
    let pages_only = make_key(&app, &mine, "페이지", json!(["pages:read"])).await;
    let tw = make_key(&app, &theirs, "남", json!(["pensieve:write"])).await;
    let (w, r, pages_only, tw) = (w.as_str(), r.as_str(), pages_only.as_str(), tw.as_str());

    // 오너가 아닌 계정의 전체 기억 쓰기는 도구를 거쳐도 제안으로만 쌓인다
    let v = tool(
        &app,
        tw,
        "pensieve_write",
        json!({
            "kind": "rule", "subtype": "default", "title": "모두에게 제안하는 규칙",
            "body": [{ "t": "text", "c": ["제안 본문"] }], "areas": ["tools"], "keys": ks(),
            "sources": conv(), "basis": "user", "props": { "layer": "all" }
        }),
    )
    .await
    .unwrap();
    assert!(v["proposal"].as_str().unwrap().starts_with("p_"), "{v}");
    assert_eq!(v["status"], "pending");
    assert!(v.get("id").is_none(), "{v}");
    let n = db::get(
        &db::conn(),
        "SELECT COUNT(*) AS n FROM pv_entries WHERE title = '모두에게 제안하는 규칙'",
        params![],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "n"));
    assert_eq!(n, Some(0));

    // 읽기 키는 읽는 도구만 보고, 쓰는 도구는 불러도 없는 도구다
    let v = raw(&app, r, "tools/list", json!({})).await;
    let names: Vec<&str> = v["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "pensieve_guide",
            "pensieve_search",
            "pensieve_get",
            "pensieve_projects",
            "pensieve_due",
            "pensieve_usage",
            "pensieve_cursor"
        ]
    );
    let v = raw(
        &app,
        r,
        "tools/call",
        json!({ "name": "pensieve_write", "arguments": {} }),
    )
    .await;
    assert_eq!(v["error"]["code"], -32602);
    let v = raw(
        &app,
        r,
        "tools/call",
        json!({ "name": "pensieve_cursor_set", "arguments": { "source": "a", "at": "1" } }),
    )
    .await;
    assert_eq!(v["error"]["code"], -32602);

    // 안내 문장은 키 범위에 맞다
    let v = raw(&app, r, "server/discover", json!({})).await;
    let note = v["result"]["instructions"].as_str().unwrap();
    assert!(
        note.contains("pensieve_guide") && !note.contains("pages_guide"),
        "{note}"
    );
    let v = raw(&app, pages_only, "server/discover", json!({})).await;
    let note = v["result"]["instructions"].as_str().unwrap();
    assert!(
        !note.contains("pensieve") && note.contains("pages_guide"),
        "{note}"
    );

    // memory 조각은 페이지에 쓸 수 없다
    let pw = make_key(&app, &mine, "페이지 쓰기", json!(["pages:write"])).await;
    let e = err(
        tool(
            &app,
            &pw,
            "pages_create",
            json!({ "title": "기억 가리키기", "blocks": [{ "t": "text", "c": [{ "memory": "m_abc" }] }] }),
        )
        .await,
    );
    assert!(e.contains("Pensieve 에만"), "{e}");

    let guide = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    assert!(guide["guide"].as_str().unwrap().contains("topic"));
    assert_eq!(guide["rules"], json!([]));
    assert_eq!(
        guide["setup"],
        store::SETUP_READ_ONLY,
        "읽기 키는 설정할 수 없다"
    );
    setup_flow(&app, w).await;

    // 페이지를 가리키는 기억: 본문 참조와 출처를 보고, 남의 것과 보관한 것은 빠진다
    let made = tool(
        &app,
        &pw,
        "pages_create",
        json!({ "title": "가리켜지는 페이지" }),
    )
    .await
    .unwrap();
    let pid = made["page"].as_str().unwrap().to_string();
    let by_body = tool(&app, w, "pensieve_write", json!({ "kind": "rule", "subtype": "default", "title": "본문이 가리키는 규칙", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user", "body": [{ "t": "pageref", "page": pid }] })).await.unwrap();
    let by_source = tool(&app, w, "pensieve_write", json!({ "kind": "case", "subtype": "fix", "title": "페이지에서 나온 사례", "areas": ["dev"], "keys": ks(), "sources": [{ "kind": "page", "ref": pid }], "basis": "user", "body": [{ "t": "text", "c": ["글 속 ", { "page": pid }] }] })).await.unwrap();
    let gone = tool(&app, w, "pensieve_write", json!({ "kind": "case", "subtype": "fix", "title": "보관할 사례", "areas": ["dev"], "keys": ks(), "sources": [{ "kind": "page", "ref": pid }], "basis": "user", "body": body::of_text("x") })).await.unwrap();
    tool(
        &app,
        w,
        "pensieve_retire",
        json!({ "id": gone["id"], "reason": "시험" }),
    )
    .await
    .unwrap();
    let theirs_case = tool(&app, tw, "pensieve_write", json!({ "kind": "case", "subtype": "fix", "title": "남의 사례", "areas": ["dev"], "keys": ks(), "sources": [{ "kind": "page", "ref": pid }], "basis": "user", "body": body::of_text("x") })).await.unwrap();
    let (status, v) = http(
        &app,
        "GET",
        &format!("/api/pensieve/pages/{pid}"),
        &[("cookie", &mine)],
        None,
    )
    .await;
    assert_eq!(status, 200, "{v}");
    let got: Vec<(&str, Value)> = v["memories"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| (m["id"].as_str().unwrap(), m["via"].clone()))
        .collect();
    assert_eq!(
        got,
        [
            (by_body["id"].as_str().unwrap(), json!(["body"])),
            (by_source["id"].as_str().unwrap(), json!(["body", "source"])),
        ],
        "{v}"
    );
    let (_, v) = http(
        &app,
        "GET",
        &format!("/api/pensieve/pages/{pid}"),
        &[("cookie", &theirs)],
        None,
    )
    .await;
    assert_eq!(
        v["memories"].as_array().unwrap().len(),
        1,
        "남에게는 자기 기억만: {v}"
    );
    // 뒤의 시험이 다른 계정의 기억을 비어 있다고 보므로 걷어 낸다
    for sql in [
        "DELETE FROM pv_history WHERE entry_id = ?",
        "DELETE FROM pv_entries WHERE id = ?",
    ] {
        db::run(
            &db::conn(),
            sql,
            params![theirs_case["id"].as_str().unwrap()],
        )
        .unwrap();
    }
    let (status, _) = http(
        &app,
        "GET",
        &format!("/api/pensieve/pages/{pid}"),
        &[],
        None,
    )
    .await;
    assert_eq!(status, 401);
    // MCP 의 pages_read 는 Pensieve 를 읽을 수 있는 키에만 기억을 싣는다
    let both = make_key(&app, &mine, "둘 다", json!(["pages:read", "pensieve:read"])).await;
    let v = tool(&app, &both, "pages_read", json!({ "page": pid }))
        .await
        .unwrap();
    assert_eq!(v["memories"].as_array().unwrap().len(), 2, "{v}");
    let v = tool(&app, pages_only, "pages_read", json!({ "page": pid }))
        .await
        .unwrap();
    assert!(v.get("memories").is_none(), "{v}");

    // 필수 칸과 종류별 검사
    let e = err(tool(&app, w, "pensieve_write", json!({ "title": "x" })).await);
    assert!(e.contains("kind, areas, sources, basis"), "{e}");
    let e = err(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({ "kind": "rule", "title": "x", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user", "body": body::of_text("x") }),
        )
        .await,
    );
    assert!(e.contains("subtype") && e.contains("must, default"), "{e}");
    let e = err(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({ "kind": "case", "subtype": "fix", "title": "x", "areas": ["개발"], "keys": ks(), "sources": conv(), "basis": "user" }),
        )
        .await,
    );
    assert!(e.contains("areas 의 개발") && e.contains("dev, ops"), "{e}");
    let e = err(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({ "kind": "case", "subtype": "fix", "title": "x", "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user" }),
        )
        .await,
    );
    assert!(e.contains("body 가 필요"), "{e}");
    let e = err(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({ "kind": "case", "subtype": "fix", "title": "x", "areas": ["dev"], "sources": [{ "kind": "slack" }], "basis": "user", "body": body::of_text("x") }),
        )
        .await,
    );
    assert!(e.contains("sources 1번째(slack)"), "{e}");

    let project = |title: &str, props: Value| json!({ "kind": "project", "title": title, "areas": ["dev", "ops"], "keys": ks(), "sources": conv(), "basis": "user", "props": props });
    let donote = tool(
        &app,
        w,
        "pensieve_write",
        project("donote", json!({ "repo": "kimhyunsoon/donote" })),
    )
    .await
    .unwrap();
    assert_eq!(donote["rev"], 1);
    assert_eq!(donote["status"], "valid");
    let donote = donote["id"].as_str().unwrap().to_string();
    assert!(donote.starts_with("m_"));
    let id_of = |v: Result<Value, Value>| v.unwrap()["id"].as_str().unwrap().to_string();
    let dogroo = id_of(tool(&app, w, "pensieve_write", project("dogroo", json!({}))).await);
    let docook = id_of(tool(&app, w, "pensieve_write", project("docook", json!({}))).await);
    let follow = |title: &str| json!({ "kind": "rule", "subtype": "default", "title": title, "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "ai", "body": body::of_text("프로젝트가 따르는 규칙") });
    let axum = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            follow("처리기는 Routes 층에 둔다"),
        )
        .await,
    );
    let svelte = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            follow("화면에 인라인 style 을 쓰지 않는다"),
        )
        .await,
    );

    // 관계는 허용 조합만, 쓰는 기억이 빈 쪽이다
    let made = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": donote, "rev": 1, "links": [
            { "rel": "follows", "to": axum },
            { "rel": "follows", "to": svelte }
        ] }),
    )
    .await
    .unwrap();
    assert_eq!(made["links_added"], 2);
    assert_eq!(made["rev"], 1, "관계만 더하면 rev 는 그대로다");
    let e = err(
        tool(
            &app,
            w,
            "pensieve_link",
            json!({ "add": [{ "rel": "follows", "from": dogroo, "to": axum }, { "rel": "applies_to", "from": dogroo, "to": axum }] }),
        )
        .await,
    );
    assert!(
        e.starts_with("add 2번째") && e.contains("허용되지 않아요"),
        "{e}"
    );
    let got = tool(&app, w, "pensieve_get", json!({ "id": dogroo }))
        .await
        .unwrap();
    assert_eq!(got["links"], json!([]), "모두 안 된다");
    tool(
        &app,
        w,
        "pensieve_link",
        json!({ "add": [{ "rel": "follows", "from": dogroo, "to": axum }] }),
    )
    .await
    .unwrap();
    let e = err(tool(
        &app,
        w,
        "pensieve_link",
        json!({ "add": [{ "rel": "supersedes", "from": dogroo, "to": docook }] }),
    )
    .await);
    assert!(e.contains("pensieve_retire"), "{e}");

    // 본문: 다른 기억과 페이지를 가리키고, 알림이 나가는 조각은 받지 않는다
    let rule = json!({
        "kind": "rule", "subtype": "must", "title": "커밋 메시지 접두어",
        "areas": ["dev"], "keys": ["git", "커밋", "pensieve"],
        "sources": [{ "kind": "repo", "ref": "donote@e7126613bc0d2e9a6f1a7c4b5d8e9f0a1b2c3d4e", "note": "someone@example.org 가 정함" }],
        "basis": "user",
        "body": [
            { "t": "text", "c": ["접두어는 fix, feat, misc 만 쓴다. ", { "memory": donote }, " 에 적용"] },
            { "t": "pageref", "page": "p_guide" }
        ],
        "links": [{ "rel": "applies_to", "to": donote }],
        "reason": "사용자가 정함"
    });
    let made = tool(&app, w, "pensieve_write", rule).await.unwrap();
    assert!(made["house_note"].is_string(), "{made}");
    let rule = made["id"].as_str().unwrap().to_string();
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 1, "body": [{ "t": "text", "c": [{ "user": 2 }] }] }),
    )
    .await);
    assert!(e.contains("user 조각"), "{e}");

    // 비밀값은 어느 칸이든 거절하고 그 칸을 알려 준다
    for (field, value) in [
        (
            "title",
            json!("토큰 ghp_abcdefghijklmnopqrstuvwxyz0123456789"),
        ),
        (
            "body",
            json!([{ "t": "code", "c": ["DB_PASSWORD=hunter22abc"] }]),
        ),
        ("keys", json!(["AKIAABCDEFGHIJKLMNOP", "비밀", "key"])),
        (
            "sources",
            json!([{ "kind": "conversation", "note": "sk-proj-abcdefghijklmnopqrstuv" }]),
        ),
        ("props", json!({ "db": "postgres://app:s3cretPw9@db/main" })),
        ("props", json!({ "db_password": "hunter22abc" })),
        (
            "body",
            json!([{ "t": "text", "c": ["DB_PASSWORD=", { "s": "hunter22abc", "code": true }] }]),
        ),
    ] {
        let mut args = json!({ "id": rule, "rev": 1 });
        args[field] = value;
        let e = err(tool(&app, w, "pensieve_write", args).await);
        assert!(e.contains(&format!("{field} 에 비밀값")), "{field}: {e}");
    }
    let e = err(
        tool(
            &app,
            w,
            "pensieve_link",
            json!({ "add": [{ "rel": "related", "from": rule, "to": rule }], "reason": "xoxb-1234567890-abcdefghij" }),
        )
        .await,
    );
    assert!(e.contains("reason 에 비밀값"), "{e}");

    // rev 가 다르면 지금 것을 돌려주고, 맞으면 적은 칸만 바뀐다
    let e = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 7, "title": "새 제목" }),
    )
    .await
    .unwrap_err();
    assert!(e["error"].as_str().unwrap().contains("그사이 바뀌었어요"));
    assert_eq!(e["now"]["rev"], 1);
    assert_eq!(e["now"]["title"], "커밋 메시지 접두어");
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 1, "kind": "case" }),
    )
    .await);
    assert!(e.contains("kind 는 바꿀 수 없어요"), "{e}");
    let same = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 1, "title": "커밋 메시지 접두어" }),
    )
    .await
    .unwrap();
    assert_eq!(same["rev"], 1, "바뀐 것이 없으면 rev 도 그대로다");
    let up = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 1, "title": "커밋 메시지 접두어는 fix feat misc", "reason": "제목에 값을 넣음" }),
    )
    .await
    .unwrap();
    assert_eq!(up["rev"], 2);
    let got = tool(&app, r, "pensieve_get", json!({ "id": rule }))
        .await
        .unwrap();
    assert_eq!(got["rev"], 2);
    assert_eq!(got["keys"], json!(["git", "커밋", "pensieve"]));
    assert_eq!(got["sources"][0]["at"].as_str().unwrap().len(), 10);
    assert!(got["body"][0].get("id").is_none());
    assert_eq!(got["body"][0]["c"][1], json!({ "memory": donote }));
    assert_eq!(got["links"][0]["rel"], "applies_to");
    assert_eq!(got["links"][0]["dir"], "out");
    assert_eq!(got["links"][0]["id"], donote);
    assert_eq!(got["history"][0]["action"], "update");
    assert_eq!(got["history"][0]["key"], "노트북");
    assert_eq!(got["history"][0]["reason"], "제목에 값을 넣음");
    assert_eq!(got["history"][1]["action"], "link");
    assert_eq!(got["history"][2]["action"], "create");

    // 개인 규칙도 key pensieve 만으로는 안의 규칙이 아니고, props.house 표시가 있어야 한다
    let guide = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    assert!(
        guide["rules"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["id"] != json!(rule)),
        "{guide}"
    );
    let up = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": 2, "props": { "house": true }, "reason": "사용자가 안의 규칙으로 하라고 함" }),
    )
    .await
    .unwrap();
    assert!(up.get("house_note").is_none(), "{up}");
    let guide = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    assert_eq!(guide["rules"][0]["id"], rule);
    assert!(guide["rules"][0]["text"].as_str().unwrap().contains("misc"));
    assert!(
        guide.get("setup").is_none(),
        "안의 규칙이 있으면 묻지 않는다"
    );

    // 할 일: 발견된 곳과 영향 받는 곳
    let risk = json!({
        "kind": "chore", "title": "미들웨어 예외 뒤 처리기 확인 빠짐",
        "areas": ["dev", "ops"], "keys": ks(), "sources": conv(), "basis": "user", "security": true,
        "body": body::of_text("donote 에서 찾음"),
        "links": [
            { "rel": "found_in", "to": donote },
            { "rel": "affects", "to": dogroo, "props": { "fixed": true } }
        ]
    });
    let risk = id_of(tool(&app, w, "pensieve_write", risk).await);
    let got = tool(&app, r, "pensieve_get", json!({ "id": risk }))
        .await
        .unwrap();
    let affects = got["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["rel"] == "affects")
        .unwrap();
    assert_eq!(affects["props"], json!({ "fixed": true }));
    let got = tool(&app, r, "pensieve_get", json!({ "id": rule }))
        .await
        .unwrap();
    let props: Vec<&Value> = got["links"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|l| l.get("props"))
        .collect();
    assert!(
        props.is_empty(),
        "기억의 props 가 관계 props 로 보이면 안 된다: {props:?}"
    );
    let list = tool(&app, r, "pensieve_projects", json!({})).await.unwrap();
    let p = &list["projects"][2];
    assert_eq!(p["id"], donote);
    assert!(p.get("techs").is_none());
    let applied = p["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == rule)
        .unwrap();
    assert_eq!(applied["rels"], json!(["applies_to"]));
    assert_eq!(p["rules"].as_array().unwrap().len(), 3);
    assert_eq!(p["chores"][0]["id"], risk);
    assert_eq!(list["projects"][1]["id"], dogroo);
    assert_eq!(list["projects"][1]["chores"][0]["fixed"], true);

    // 닫은 관계는 다시 열 수 있다
    tool(
        &app,
        w,
        "pensieve_link",
        json!({ "close": [{ "rel": "follows", "from": donote, "to": svelte }] }),
    )
    .await
    .unwrap();
    let e = err(tool(
        &app,
        w,
        "pensieve_link",
        json!({ "close": [{ "rel": "follows", "from": donote, "to": svelte }] }),
    )
    .await);
    assert!(e.contains("열린 관계가 아니에요"), "{e}");
    let again = tool(
        &app,
        w,
        "pensieve_link",
        json!({ "add": [{ "rel": "follows", "from": donote, "to": svelte }] }),
    )
    .await
    .unwrap();
    assert_eq!(again["added"], 1);

    // 찾기: 제목이 먼저, 할 일 후보는 따로, 거르기
    let chore = json!({
        "kind": "chore", "title": "매달 커밋 보고를 손으로 만든다", "areas": ["work"],
        "keys": ks(), "sources": conv(), "basis": "ai", "body": body::of_text("자동화 후보")
    });
    let chore = id_of(tool(&app, w, "pensieve_write", chore).await);
    let case = json!({
        "kind": "case", "subtype": "howto", "title": "헤드리스 크롬 시험",
        "areas": ["tools"], "keys": ks(), "sources": conv(), "basis": "user",
        "body": body::of_text("vite 개발 서버에서 새로 고침하면 빈 화면이라 빌드본으로 커밋 전에 본다"),
        "links": [{ "rel": "applies_to", "to": donote }]
    });
    let case = id_of(tool(&app, w, "pensieve_write", case).await);
    let found = tool(&app, r, "pensieve_search", json!({ "query": "커밋" }))
        .await
        .unwrap();
    let ids: Vec<&str> = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [rule.as_str(), case.as_str()], "{found}");
    assert_eq!(found["results"][0]["layer"], "personal");
    assert!(
        found["results"][1]["snippet"]
            .as_str()
            .unwrap()
            .contains("커밋")
    );
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "커밋", "kind": "chore" }),
    )
    .await
    .unwrap();
    assert_eq!(found["results"][0]["id"], chore);
    let found = tool(&app, r, "pensieve_search", json!({ "area": "tools" }))
        .await
        .unwrap();
    assert_eq!(found["total"], 1);
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "project": donote, "kind": "case" }),
    )
    .await
    .unwrap();
    assert_eq!(found["results"][0]["id"], case);
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "KIMHYUNSOON/DONOTE" }),
    )
    .await
    .unwrap();
    assert_eq!(found["results"][0]["id"], donote, "props 에서도 찾는다");
    let found = tool(&app, r, "pensieve_search", json!({ "key": "GIT" }))
        .await
        .unwrap();
    assert_eq!(found["results"][0]["id"], rule);

    // keys: 띄어쓰기를 빼고 소문자로, 한글과 영어가 함께 있어야 한다
    let roll = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({
                "kind": "case", "subtype": "howto", "title": "Cloud Build 배포: 롤백은 revert 커밋",
                "areas": ["ops"], "keys": ["배포", "Deploy", "롤백", "rollback", "운영 서버"],
                "sources": conv(), "basis": "ai", "body": body::of_text("예전 빌드를 다시 돌리면 건너뛴다")
            }),
        )
        .await,
    );
    let got = tool(&app, r, "pensieve_get", json!({ "id": roll }))
        .await
        .unwrap();
    assert_eq!(
        got["keys"],
        json!(["배포", "deploy", "롤백", "rollback", "운영서버"])
    );
    let noise = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({
                "kind": "project", "title": "소음 앱", "areas": ["dev"], "keys": ks(),
                "sources": [{ "kind": "repo", "ref": "~/.claude/projects/x/memory/a.md", "note": "옮김" }],
                "basis": "user", "props": { "deploy": "집 서버" }
            }),
        )
        .await,
    );
    let ids = |v: &Value| -> Vec<String> {
        v["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["id"].as_str().unwrap().to_string())
            .collect()
    };
    for q in ["rollback", "운영서버", "운영 서버", "DEPLOY"] {
        let found = tool(&app, r, "pensieve_search", json!({ "query": q }))
            .await
            .unwrap();
        assert_eq!(found["results"][0]["id"], roll, "{q}: {found}");
        assert!(found["results"][0]["rev"].is_number());
    }
    let found = tool(&app, r, "pensieve_search", json!({ "query": "deploy" }))
        .await
        .unwrap();
    assert!(
        !ids(&found).contains(&noise),
        "props 의 키 이름은 찾지 않는다: {found}"
    );
    let found = tool(&app, r, "pensieve_search", json!({ "query": "집 서버" }))
        .await
        .unwrap();
    assert!(
        ids(&found).contains(&noise),
        "props 의 값은 찾는다: {found}"
    );
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "claude/projects" }),
    )
    .await
    .unwrap();
    assert!(
        !ids(&found).contains(&noise),
        "출처 주소는 찾지 않는다: {found}"
    );
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "rollback 없는낱말" }),
    )
    .await
    .unwrap();
    assert_eq!(found["results"][0]["id"], roll);
    assert_eq!(found["results"][0]["matched"], "1/2");
    assert_eq!(found["all_words"], 0);
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "롤백 revert" }),
    )
    .await
    .unwrap();
    assert_eq!(found["results"][0]["id"], roll);
    assert!(found["results"][0].get("matched").is_none(), "{found}");
    let case_of = |title: &str, keys: Value| json!({ "kind": "case", "subtype": "fix", "title": title, "areas": ["ops"], "keys": keys, "sources": conv(), "basis": "ai", "body": body::of_text("x") });
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        case_of("한글만", json!(["배포", "롤백", "운영"])),
    )
    .await);
    assert!(e.contains("한글 낱말과 영어 낱말"), "{e}");
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        case_of("둘만", json!(["배포", "deploy"])),
    )
    .await);
    assert!(e.contains("3~10"), "{e}");
    let e = err(tool(&app, w, "pensieve_write", case_of(&"가".repeat(81), ks())).await);
    assert!(e.contains("80자"), "{e}");
    let twin = tool(
        &app,
        w,
        "pensieve_write",
        case_of(
            "빌드 되돌리기",
            json!(["배포", "deploy", "rollback", "빌드"]),
        ),
    )
    .await
    .unwrap();
    assert_eq!(
        twin["similar"][0]["id"], roll,
        "keys 가 셋 겹치면 같은 주제일 수 있다: {twin}"
    );
    let gone = vec![noise, roll, twin["id"].as_str().unwrap().to_string()];
    for id in gone {
        tool(
            &app,
            w,
            "pensieve_retire",
            json!({ "id": id, "reason": "시험" }),
        )
        .await
        .unwrap();
    }

    // 기한이 지나면 overdue, 사실(사례)이 30일 더 지나면 expired 로 보이고, 늘리면 다시 valid
    let ago = |d: u64| {
        pensieve::today()
            .checked_sub_days(chrono::Days::new(d))
            .unwrap()
            .format("%Y-%m-%d")
            .to_string()
    };
    let set_due = |d: &str| {
        db::run(
            &db::conn(),
            "UPDATE pv_entries SET review_due = ? WHERE id = ?",
            params![d, &case],
        )
        .unwrap();
    };
    set_due(&ago(30));
    let got = tool(&app, r, "pensieve_get", json!({ "id": case }))
        .await
        .unwrap();
    assert_eq!(got["status"], "overdue", "기한 뒤 30일까지는 만료가 아니다");
    let due = tool(&app, r, "pensieve_due", json!({})).await.unwrap();
    assert_eq!(due["results"].as_array().unwrap().len(), 1);
    assert_eq!(due["results"][0]["id"], case);
    assert_eq!(due["results"][0]["confirm"], "ai");
    assert!(due["note"].as_str().unwrap().contains("묻지 않고"), "{due}");
    set_due(&ago(31));
    let got = tool(&app, r, "pensieve_get", json!({ "id": case }))
        .await
        .unwrap();
    assert_eq!(got["status"], "expired");
    set_due("2020-01-01");
    let soon = tool(&app, r, "pensieve_due", json!({ "within_days": 100 }))
        .await
        .unwrap();
    assert!(soon["results"].as_array().unwrap().len() >= 3, "{soon}");
    let found = tool(&app, r, "pensieve_search", json!({ "query": "커밋" }))
        .await
        .unwrap();
    assert_eq!(found["results"][1]["status"], "expired");
    let found = tool(&app, r, "pensieve_search", json!({ "status": "overdue" }))
        .await
        .unwrap();
    assert_eq!(found["total"], 1);
    let e = err(tool(&app, w, "pensieve_extend", json!({ "id": case })).await);
    assert!(e.contains("reason"), "{e}");
    let e = err(tool(
        &app,
        w,
        "pensieve_extend",
        json!({ "id": case, "reason": "아직 맞음", "review_due": "2020-02-02" }),
    )
    .await);
    assert!(e.contains("review_due 는 오늘"), "{e}");
    let ext = tool(
        &app,
        w,
        "pensieve_extend",
        json!({ "id": case, "reason": "사용자가 아직 맞다고 함" }),
    )
    .await
    .unwrap();
    assert_eq!(ext["status"], "valid");
    let got = tool(&app, r, "pensieve_get", json!({ "id": case }))
        .await
        .unwrap();
    assert_eq!(got["status"], "valid");
    assert_eq!(got["history"][0]["action"], "extend");

    // 대체와 내림
    let e = err(tool(
        &app,
        w,
        "pensieve_retire",
        json!({ "id": rule, "superseded_by": case, "reason": "x" }),
    )
    .await);
    assert!(e.contains("같은 종류끼리"), "{e}");
    let newer = json!({
        "kind": "rule", "subtype": "must", "title": "커밋 메시지는 한 줄",
        "areas": ["dev"], "keys": ks(), "sources": conv(), "basis": "user", "body": body::of_text("접두어 fix, feat, misc")
    });
    let newer = id_of(tool(&app, w, "pensieve_write", newer).await);
    let e = err(tool(
        &app,
        w,
        "pensieve_forget",
        json!({ "id": rule, "reason": "x" }),
    )
    .await);
    assert!(e.contains("아직 내리지 않은"), "{e}");
    let done = tool(
        &app,
        w,
        "pensieve_retire",
        json!({ "id": rule, "superseded_by": newer, "reason": "규칙을 합침" }),
    )
    .await
    .unwrap();
    assert_eq!(done["status"], "superseded");
    let got = tool(&app, r, "pensieve_get", json!({ "id": rule }))
        .await
        .unwrap();
    assert_eq!(got["superseded_by"], newer);
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": rule, "rev": got["rev"], "title": "x" }),
    )
    .await);
    assert!(e.contains("내린 기억"), "{e}");
    let found = tool(&app, r, "pensieve_search", json!({ "query": "접두어" }))
        .await
        .unwrap();
    let ids: Vec<&str> = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, [newer.as_str()]);
    let found = tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "접두어", "status": "all" }),
    )
    .await
    .unwrap();
    assert_eq!(found["total"], 2);
    let guide = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    assert_eq!(guide["rules"], json!([]), "내린 규칙은 안내에서 빠진다");

    // 지킬 규칙(must)은 사용자가 확인한 것만
    let rule_of = |title: &str, sub: &str, basis: &str| json!({ "kind": "rule", "subtype": sub, "title": title, "areas": ["dev"], "keys": ["규칙", "rule", title], "sources": conv(), "basis": basis, "body": body::of_text(&format!("{title} 첫 줄\n둘째 줄")) });
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        rule_of("추론한 규칙", "must", "ai"),
    )
    .await);
    assert!(e.contains("basis user"), "{e}");
    let loose = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            rule_of("커밋은 작업 단위로 나눈다", "default", "ai"),
        )
        .await,
    );
    let e = err(tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": loose, "rev": 1, "subtype": "must" }),
    )
    .await);
    assert!(e.contains("basis user"), "{e}");

    // 새로 쓰면 같은 주제일 수 있는 것을 알려 주고, 알림 대상에는 넣지 않는다
    let near = tool(
        &app,
        w,
        "pensieve_write",
        rule_of("커밋은 작업 단위로 끝난 뒤에", "default", "user"),
    )
    .await
    .unwrap();
    assert_eq!(near["similar"][0]["id"], loose, "{near}");
    assert_eq!(near["changed"], json!([near["id"]]));
    assert!(near["similar_note"].is_string());
    let alone = tool(
        &app,
        w,
        "pensieve_write",
        rule_of("답변은 한국어로", "must", "user"),
    )
    .await
    .unwrap();
    assert!(alone.get("similar").is_none(), "{alone}");
    let korean = alone["id"].as_str().unwrap().to_string();

    // 시작 묶음: 안의 규칙, 전역 규칙, 작업 폴더에 맞는 프로젝트
    let series = id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            project(
                "do 시리즈",
                json!({ "paths": ["~/workspace/donote", "~/workspace/dogroo"] }),
            ),
        )
        .await,
    );
    id_of(
        tool(
            &app,
            w,
            "pensieve_write",
            project("widget", json!({ "paths": ["~/workspace/acme/widget/"] })),
        )
        .await,
    );
    let mut house = rule_of("Pensieve 읽기는 세션 처음에", "must", "user");
    house["keys"] = json!(["pensieve", "펜시브", "읽기"]);
    house["props"] = json!({ "house": true });
    let house = id_of(tool(&app, w, "pensieve_write", house).await);
    let mut scoped = rule_of("서버는 명령을 보이고 승인받는다", "must", "user");
    scoped["links"] = json!([{ "rel": "applies_to", "to": series }]);
    let scoped = id_of(tool(&app, w, "pensieve_write", scoped).await);
    let chore = json!({
        "kind": "chore", "title": "do 시리즈 커널 업데이트 뒤 재부팅", "areas": ["ops"],
        "keys": ks(), "sources": conv(), "basis": "ai", "body": body::of_text("손으로"),
        "links": [{ "rel": "applies_to", "to": series }]
    });
    let chore = id_of(tool(&app, w, "pensieve_write", chore).await);
    let found = tool(&app, r, "pensieve_search", json!({ "project": series }))
        .await
        .unwrap();
    let ids: Vec<&str> = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert!(
        ids.contains(&chore.as_str()) && ids.contains(&scoped.as_str()),
        "{found}"
    );
    let list = tool(&app, r, "pensieve_projects", json!({})).await.unwrap();
    let p = list["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == series)
        .unwrap();
    assert_eq!(p["chores"][0]["id"], chore);
    assert_eq!(p["rules"].as_array().unwrap().len(), 1);

    let guide = tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/workspace/donote/backend" }),
    )
    .await
    .unwrap();
    assert!(guide["guide"].is_string());
    assert_eq!(guide["rules"][0]["id"], house);
    let global: Vec<&str> = guide["global"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert!(global.contains(&korean.as_str()) && global.contains(&loose.as_str()));
    assert!(!global.contains(&house.as_str()) && !global.contains(&scoped.as_str()));
    assert_eq!(guide["global"][0]["subtype"], "must", "must 가 먼저");
    assert_eq!(
        guide["global"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["id"] == korean)
            .unwrap()["line"],
        "답변은 한국어로 첫 줄"
    );
    assert_eq!(guide["projects"].as_array().unwrap().len(), 1);
    assert_eq!(guide["projects"][0]["id"], series);
    assert_eq!(guide["projects"][0]["items"][0]["id"], scoped);
    assert_eq!(guide["projects"][0]["items"][1]["id"], chore);
    assert!(guide["overdue"].is_u64());
    let plain = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    assert!(plain.get("projects").is_none() && plain["global"].is_array());
    let other = tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/workspace/acme/widget-cad" }),
    )
    .await
    .unwrap();
    assert_eq!(other["projects"], json!([]));
    let brief = tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/workspace/dogroo", "brief": true }),
    )
    .await
    .unwrap();
    assert!(brief.get("guide").is_none());
    let text = brief["text"].as_str().unwrap();
    assert!(
        text.contains("## 안의 규칙") && text.contains("Pensieve 읽기는 세션 처음에 첫 줄"),
        "{text}"
    );
    assert!(text.contains("[rule must] 답변은 한국어로"), "{text}");
    assert!(
        text.contains("## 쓰기") && text.contains("topic write"),
        "{text}"
    );

    // 쓰기 쪽 안의 규칙은 시작 때 제목과 첫 줄이 보이고, topic write 로 전문을 다시 받는다
    let mut later = rule_of("Pensieve 쓰기 전에 같은 주제를 찾기", "must", "user");
    later["keys"] = json!(["pensieve", "펜시브", "쓰기", "write"]);
    later["props"] = json!({ "phase": "write", "house": true });
    later["body"] = body::of_text("쓰기 쪽 전문 문장\n쓰기 쪽 둘째 문장");
    let later = id_of(tool(&app, w, "pensieve_write", later).await);
    let brief = tool(&app, r, "pensieve_guide", json!({ "brief": true }))
        .await
        .unwrap();
    let bt = brief["text"].as_str().unwrap();
    assert!(
        bt.contains("Pensieve 쓰기 전에 같은 주제를 찾기") && bt.contains("쓰기 쪽 전문 문장"),
        "{bt}"
    );
    assert!(!bt.contains("쓰기 쪽 둘째 문장"), "{bt}");
    let full = tool(&app, r, "pensieve_guide", json!({})).await.unwrap();
    let seen = full["rules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == later)
        .unwrap();
    assert!(
        seen["text"] == "쓰기 쪽 전문 문장\n쓰기 쪽 둘째 문장" && seen["phase"] == "write",
        "{seen}"
    );
    assert!(!full["guide"].as_str().unwrap().contains("## 관계"));
    let wg = tool(&app, r, "pensieve_guide", json!({ "topic": "write" }))
        .await
        .unwrap();
    assert!(wg["guide"].as_str().unwrap().contains("## 관계"));
    let rules = wg["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0]["text"], "쓰기 쪽 전문 문장\n쓰기 쪽 둘째 문장");
    assert!(wg.get("global").is_none());
    let bad = err(tool(&app, r, "pensieve_guide", json!({ "topic": "read" })).await);
    assert!(bad.contains("topic"), "{bad}");

    // add_keys, add_sources 는 읽지 않고 지금 목록 뒤에 붙인다
    let got = tool(&app, r, "pensieve_get", json!({ "id": later }))
        .await
        .unwrap();
    let rev = got["rev"].as_i64().unwrap();
    tool(
        &app,
        w,
        "pensieve_write",
        json!({
            "id": later, "rev": rev, "reason": "덧붙이기",
            "add_keys": ["중복", "write"],
            "add_sources": [{ "kind": "user", "at": "2026-12-12", "note": "더함" }]
        }),
    )
    .await
    .unwrap();
    let got = tool(&app, r, "pensieve_get", json!({ "id": later }))
        .await
        .unwrap();
    assert_eq!(
        got["keys"],
        json!(["pensieve", "펜시브", "쓰기", "write", "중복"])
    );
    let n = got["sources"].as_array().unwrap().len();
    assert_eq!(got["sources"][n - 1]["note"], "더함");
    assert!(n >= 2);
    let rev = got["rev"].as_i64().unwrap();
    let both = err(
        tool(
            &app,
            w,
            "pensieve_write",
            json!({ "id": later, "rev": rev, "reason": "둘 다", "keys": ["가", "a", "나"], "add_keys": ["다"] }),
        )
        .await,
    );
    assert!(both.contains("함께"), "{both}");
    // 목록 칸을 JSON 글로 보내도 같은 검사로 받는다
    let got = tool(&app, r, "pensieve_get", json!({ "id": later }))
        .await
        .unwrap();
    let rev = got["rev"].as_i64().unwrap();
    tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": later, "rev": rev, "reason": "글로 감싼 목록", "add_keys": "[\"글목록\"]" }),
    )
    .await
    .unwrap();
    let got = tool(&app, r, "pensieve_get", json!({ "id": later }))
        .await
        .unwrap();
    assert!(got["keys"].as_array().unwrap().contains(&json!("글목록")));
    let rev = got["rev"].as_i64().unwrap();
    let still = err(tool(
        &app,
        w,
        "pensieve_write",
        json!({ "id": later, "rev": rev, "reason": "글", "keys": "배포, deploy, 롤백" }),
    )
    .await);
    assert!(still.contains("글자의 목록"), "{still}");
    let mut fresh = rule_of("덧붙이기만으로 새로 쓰기", "default", "ai");
    fresh["add_keys"] = json!(["x"]);
    let fresh = err(tool(&app, w, "pensieve_write", fresh).await);
    assert!(fresh.contains("고칠 때"), "{fresh}");
    assert!(!text.contains("개선 후보"), "{text}");
    let mut idea = json!({
        "kind": "case", "subtype": "decision", "title": "시작 묶음에 쓰기 형식이 없어 거절됨",
        "areas": ["tools"], "keys": ks(), "sources": conv(), "basis": "ai",
        "body": body::of_text("본문 블럭 꼴을 몰라 두 번 거절")
    });
    idea["keys"] = json!(["pensieve-개선", "개선", "improve"]);
    id_of(tool(&app, w, "pensieve_write", idea).await);
    for _ in 0..3 {
        let mut odd = rule_of("출처 종류가 틀린 규칙", "default", "ai");
        odd["sources"] = json!([{ "kind": "session", "at": "2026-12-01" }]);
        assert!(tool(&app, w, "pensieve_write", odd).await.is_err());
    }
    let again = tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/workspace/dogroo", "brief": true }),
    )
    .await
    .unwrap();
    assert!(
        again["text"]
            .as_str()
            .unwrap()
            .contains("Pensieve 개선 후보 1개"),
        "{again}"
    );
    let again = again["text"].as_str().unwrap();
    assert!(!again.contains("정리'를 한 번 제안"), "{again}");
    assert!(
        again.contains("Pensieve 쓰기 거절")
            && again.contains("가장 잦은 사유(3번): sources 1번째 kind")
            && !again.contains("검사를 통과하지 못해"),
        "거절된 쓰기는 앞 문장 없이 사유와 함께 센다: {again}"
    );
    assert!(
        again.contains("pensieve_guide 를 topic write 로"),
        "쓰기 형식은 쓰기 안내로 넘긴다: {again}"
    );
    assert!(
        !again.contains("커밋은 작업 단위로 나눈다 첫 줄"),
        "default 규칙은 제목만: {again}"
    );
    let why = db::all(
        &db::conn(),
        "SELECT why FROM mcp_log WHERE ok = 0 AND tool = 'pensieve_write'",
        params![],
    )
    .unwrap();
    assert!(
        why.iter()
            .all(|l| l["why"].as_str().is_some_and(|w| !w.is_empty()))
    );
    // 겪은 날이 사흘 이상인 후보만 제목까지 싣는다. 한 날에 몰린 출처는 하루로 센다
    let day = |at: &str| json!({ "kind": "conversation", "at": at, "note": "겪음" });
    let mut ripe = json!({
        "kind": "case", "subtype": "decision", "title": "표 블럭이 없어 코드 블럭으로 우회",
        "areas": ["tools"], "basis": "ai", "keys": ["pensieve-개선", "개선", "improve"],
        "sources": [day("2026-12-01"), day("2026-12-01"), day("2026-12-05"), day("2026-12-09")],
        "body": body::of_text("겪은 일")
    });
    let ripe_id = id_of(tool(&app, w, "pensieve_write", ripe.clone()).await);
    ripe["title"] = json!("한 날에 몰린 후보");
    ripe["sources"] = json!([day("2026-12-01"), day("2026-12-01"), day("2026-12-01")]);
    id_of(tool(&app, w, "pensieve_write", ripe).await);
    let third = tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/workspace/dogroo", "brief": true }),
    )
    .await
    .unwrap();
    let third = third["text"].as_str().unwrap();
    assert!(third.contains("정리'를 한 번 제안"), "{third}");
    assert!(third.contains(&format!("({ripe_id}): 3일")), "{third}");
    assert!(!third.contains("한 날에 몰린 후보"), "{third}");
    // 범위가 다른 사용자 규칙과 비슷하면 알린다
    let wide = tool(
        &app,
        w,
        "pensieve_write",
        rule_of(
            "서버는 명령을 보이고 승인받는다, 모든 저장소",
            "default",
            "user",
        ),
    )
    .await
    .unwrap();
    assert!(wide["scope_note"].is_string(), "{wide}");
    assert!(near.get("scope_note").is_none(), "{near}");
    assert!(
        text.contains("[rule default, ai 추론] 커밋은 작업 단위로 나눈다"),
        "{text}"
    );
    assert!(
        text.contains("## 프로젝트: do 시리즈") && text.contains("[chore, ai 추론] do 시리즈 커널"),
        "{text}"
    );
    for id in [
        &house,
        &scoped,
        &chore,
        &loose,
        &korean,
        &near["id"].as_str().unwrap().to_string(),
    ] {
        tool(
            &app,
            w,
            "pensieve_retire",
            json!({ "id": id, "reason": "시험 끝" }),
        )
        .await
        .unwrap();
    }

    // 읽은 지점
    let set = tool(
        &app,
        w,
        "pensieve_cursor_set",
        json!({ "source": "slack:hc/dev", "at": "1733900000.000100" }),
    )
    .await
    .unwrap();
    assert!(set["before"].is_null());
    let set = tool(
        &app,
        w,
        "pensieve_cursor_set",
        json!({ "source": "slack:hc/dev", "at": "1733900500.000200" }),
    )
    .await
    .unwrap();
    assert_eq!(set["before"], "1733900000.000100");
    let cur = tool(&app, r, "pensieve_cursor", json!({})).await.unwrap();
    assert_eq!(cur["cursors"][0]["at"], "1733900500.000200");

    // 다른 계정의 키로는 내 기억이 없는 것과 같다
    let none = err(tool(&app, tw, "pensieve_get", json!({ "id": "m_nothere" })).await);
    let e = err(tool(&app, tw, "pensieve_get", json!({ "id": donote })).await);
    assert_eq!(e.replace(&donote, "m_nothere"), none);
    let found = tool(&app, tw, "pensieve_search", json!({ "status": "all" }))
        .await
        .unwrap();
    assert_eq!(found["total"], 0);
    let list = tool(&app, tw, "pensieve_projects", json!({}))
        .await
        .unwrap();
    assert_eq!(list["projects"], json!([]));
    let cur = tool(&app, tw, "pensieve_cursor", json!({})).await.unwrap();
    assert_eq!(cur["cursors"], json!([]));
    let due = tool(&app, tw, "pensieve_due", json!({ "within_days": 365 }))
        .await
        .unwrap();
    assert_eq!(due["results"], json!([]));
    for (name, args) in [
        (
            "pensieve_write",
            json!({ "id": donote, "rev": 1, "title": "남이 고침" }),
        ),
        (
            "pensieve_retire",
            json!({ "id": case, "reason": "남이 내림" }),
        ),
        (
            "pensieve_extend",
            json!({ "id": case, "reason": "남이 늘림" }),
        ),
        (
            "pensieve_forget",
            json!({ "id": rule, "reason": "남이 지움" }),
        ),
        (
            "pensieve_link",
            json!({ "close": [{ "rel": "follows", "from": donote, "to": axum }] }),
        ),
    ] {
        let e = err(tool(&app, tw, name, args).await);
        assert!(e.contains("기억이 없어요"), "{name}: {e}");
    }
    let their_project =
        id_of(tool(&app, tw, "pensieve_write", project("남의 것", json!({}))).await);
    let their_chore = json!({
        "kind": "chore", "title": "남의 할 일", "areas": ["dev"],
        "keys": ks(), "sources": conv(), "basis": "user", "body": [{ "t": "text", "c": [{ "memory": donote }] }]
    });
    let e = err(tool(&app, tw, "pensieve_write", their_chore.clone()).await);
    assert!(
        e.contains(&format!("memory 조각 {donote} 은 없는 기억")),
        "{e}"
    );
    let mut their_chore = their_chore;
    their_chore["body"] = body::of_text("x");
    their_chore["links"] = json!([{ "rel": "found_in", "to": donote }]);
    let e = err(tool(&app, tw, "pensieve_write", their_chore).await);
    assert!(e.contains("기억이 없어요"), "{e}");
    let e = err(tool(
        &app,
        tw,
        "pensieve_link",
        json!({ "add": [{ "rel": "follows", "from": their_project, "to": axum }] }),
    )
    .await);
    assert!(e.contains("기억이 없어요"), "{e}");
    let e = err(tool(
        &app,
        w,
        "pensieve_retire",
        json!({ "id": case, "superseded_by": their_project, "reason": "x" }),
    )
    .await);
    assert!(e.contains("기억이 없어요"), "{e}");
    tool(
        &app,
        tw,
        "pensieve_cursor_set",
        json!({ "source": "slack:hc/dev", "at": "1" }),
    )
    .await
    .unwrap();
    let cur = tool(
        &app,
        r,
        "pensieve_cursor",
        json!({ "source": "slack:hc/dev" }),
    )
    .await
    .unwrap();
    assert_eq!(cur["cursors"][0]["at"], "1733900500.000200");
    let got = tool(&app, r, "pensieve_get", json!({ "id": donote }))
        .await
        .unwrap();
    assert_eq!(got["title"], "donote");

    // 백업: 계정마다 폴더 하나와 계층 폴더, pensieve 브랜치에 이력이 쌓인다
    let remote = dir.join("remote.git");
    let made = Command::new("git")
        .args(["init", "-q", "--bare", "-b", "main"])
        .arg(&remote)
        .status()
        .unwrap();
    assert!(made.success());
    let url = remote.to_str().unwrap();
    assert!(push(url).await.unwrap());
    let first = git(&remote, &["rev-parse", "pensieve"]);
    let files = git(&remote, &["ls-tree", "-r", "--name-only", "pensieve"]);
    assert_eq!(
        files.lines().collect::<Vec<_>>(),
        [
            "all/members.jsonl",
            "u1/cursors.jsonl",
            "u1/entries.jsonl",
            "u1/history.jsonl",
            "u1/links.jsonl",
            "u2/cursors.jsonl",
            "u2/entries.jsonl",
            "u2/history.jsonl",
            "u2/proposals.jsonl",
            "u3/setup.jsonl",
            "u4/setup.jsonl"
        ]
    );
    let entries = git(&remote, &["show", "pensieve:u1/entries.jsonl"]);
    assert!(entries.contains("커밋 메시지 접두어는 fix feat misc"));
    assert!(!entries.contains("남의 것"));
    let other = git(&remote, &["show", "pensieve:u2/entries.jsonl"]);
    assert!(other.contains("남의 것") && !other.contains("donote"));
    assert!(push(url).await.unwrap());
    assert_eq!(
        git(&remote, &["rev-parse", "pensieve"]),
        first,
        "바뀐 것이 없으면 커밋하지 않는다"
    );

    // 지우기: 이력의 옛 내용까지 지우고 지웠다는 줄과 이유만 남는다
    let gone = tool(
        &app,
        w,
        "pensieve_forget",
        json!({ "id": rule, "reason": "사용자가 지우라고 함" }),
    )
    .await
    .unwrap();
    assert_eq!(gone["forgotten"], true);
    let e = err(tool(&app, r, "pensieve_get", json!({ "id": rule })).await);
    assert!(e.contains("기억이 없어요"), "{e}");
    let rows = db::all(
        &db::conn(),
        "SELECT action, before, reason FROM pv_history WHERE entry_id = ?",
        params![&rule],
    )
    .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["action"], "forget");
    assert!(rows[0]["before"].is_null());
    assert_eq!(rows[0]["reason"], "사용자가 지우라고 함");
    let links = db::all(
        &db::conn(),
        "SELECT * FROM pv_links WHERE src = ?1 OR dst = ?1",
        params![&rule],
    )
    .unwrap();
    assert!(links.is_empty());
    let dump = db::all(&db::conn(), "SELECT before FROM pv_history", params![]).unwrap();
    assert!(
        !serde_json::to_string(&dump)
            .unwrap()
            .contains("커밋 메시지 접두어")
    );

    // 쓰기 호출은 mcp_log 에 기억 id 로 남는다
    let log = db::all(
        &db::conn(),
        "SELECT tool, pages, ok FROM mcp_log WHERE tool = 'pensieve_forget'",
        params![],
    )
    .unwrap();
    assert_eq!(log.len(), 3, "실패한 호출과 다른 계정의 호출도 남는다");
    assert!(
        log.iter()
            .any(|l| l["ok"] == 1 && l["pages"].as_str().unwrap().contains(&rule))
    );

    // 읽기 도구는 읽기 기록에 남고 pensieve_usage 가 쓰임 신호로 모은다
    db::run(&db::conn(), "DELETE FROM pv_reads", params![]).unwrap();
    let made = tool(
        &app,
        w,
        "pensieve_write",
        json!({ "kind": "rule", "subtype": "default", "title": "쓰임 신호 시험 규칙", "areas": ["dev"], "keys": ["쓰임신호", "usage", "시험"], "sources": conv(), "basis": "ai", "body": body::of_text("쓰임 신호 시험") }),
    )
    .await
    .unwrap();
    let used = made["id"].as_str().unwrap().to_string();
    tool(&app, w, "pensieve_write", json!({ "kind": "case", "subtype": "decision", "title": "바로잡기 시험 후보", "areas": ["tools"], "keys": ["pensieve-개선", "바로잡기", "따르기", "correction"], "sources": conv(), "basis": "ai", "body": body::of_text(&format!("{used} 를 보고도 어김")) }))
        .await
        .unwrap();
    // 같은 일을 다른 날 다시 겪으면 출처 날짜마다 센다. 기억 조각으로 적은 id 도 센다
    let yesterday = (pensieve::today() - chrono::Days::new(1))
        .format("%Y-%m-%d")
        .to_string();
    tool(&app, w, "pensieve_write", json!({ "kind": "case", "subtype": "decision", "title": "떠올리기 시험 후보", "areas": ["tools"], "keys": ["pensieve-개선", "바로잡기", "떠올리기", "recall"], "sources": [{ "kind": "conversation", "at": yesterday }, { "kind": "conversation", "at": "2020-01-01" }, { "kind": "conversation" }], "basis": "ai", "body": [{ "t": "text", "c": [{ "memory": used }, " 가 맥락에 없었음"] }] }))
        .await
        .unwrap();
    // 후보가 아닌 규칙은 같은 낱말이 있어도 세지 않는다
    tool(&app, w, "pensieve_write", json!({ "kind": "rule", "subtype": "default", "title": "바로잡기 낱말이 든 규칙", "areas": ["tools"], "keys": ["pensieve-개선", "바로잡기", "correction"], "sources": conv(), "basis": "ai", "body": body::of_text(&format!("{used} 와 무관")) }))
        .await
        .unwrap();
    tool(
        &app,
        r,
        "pensieve_guide",
        json!({ "cwd": "~/nowhere", "brief": true }),
    )
    .await
    .unwrap();
    tool(&app, r, "pensieve_search", json!({ "query": "쓰임신호" }))
        .await
        .unwrap();
    tool(
        &app,
        r,
        "pensieve_search",
        json!({ "query": "없는낱말가나다 zzqq" }),
    )
    .await
    .unwrap();
    tool(&app, r, "pensieve_search", json!({ "key": "쓰임신호" }))
        .await
        .unwrap();
    tool(&app, r, "pensieve_get", json!({ "id": used }))
        .await
        .unwrap();
    assert!(!err(tool(&app, r, "pensieve_get", json!({ "id": "m_zzzzzzzz" })).await).is_empty());
    let u = tool(&app, r, "pensieve_usage", json!({})).await.unwrap();
    assert_eq!(u["days"], 7);
    assert_eq!(u["calls"]["pensieve_search"], 3);
    assert_eq!(u["calls"]["pensieve_get"], 1, "실패한 호출은 남기지 않는다");
    assert!(u["calls"].get("pensieve_usage").is_none(), "{u}");
    assert_eq!(u["sessions"]["n"], 1);
    assert_eq!(u["sessions"]["by_cwd"]["~/nowhere"], 1);
    assert_eq!(u["sessions"]["searches_per_session"], 2);
    assert_eq!(u["searches"]["n"], 2);
    assert_eq!(u["searches"]["filter_only"], 1);
    assert_eq!(u["searches"]["zero"], 1);
    assert_eq!(u["searches"]["no_full_match"], 1);
    assert_eq!(
        u["searches"]["missed"][0]["args"]["query"],
        "없는낱말가나다 zzqq"
    );
    assert_eq!(u["opened"][0], json!({ "id": used, "n": 1 }));
    assert!(
        u["found"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["id"] == used)
    );
    let untouched = u["unread"]["untouched_list"].as_array().unwrap();
    assert!(!untouched.iter().any(|x| x["id"] == used), "{u}");
    assert!(
        u["unread"]["start_only"]["rule"].as_i64().unwrap() > 0,
        "{u}"
    );
    assert_eq!(u["corrections"]["n"], 3, "{u}");
    assert_eq!(u["corrections"]["by_stage"]["따르기"], 1);
    assert_eq!(u["corrections"]["by_stage"]["떠올리기"], 2);
    assert_eq!(
        u["corrections"]["by_memory"][0],
        json!({ "id": used, "n": 3 })
    );
    // 다른 계정의 기록은 보이지 않는다
    let theirs_u = tool(&app, tw, "pensieve_usage", json!({})).await.unwrap();
    assert_eq!(theirs_u["sessions"]["n"], 0);
    assert_eq!(theirs_u["corrections"]["n"], 0);

    // 내보내기 저장소를 잃어도 원격의 끝을 부모로 이어 쌓는다
    std::fs::remove_dir_all(dir.join("data/pensieve-backup")).unwrap();
    assert!(push(url).await.unwrap());
    let second = git(&remote, &["rev-parse", "pensieve"]);
    assert_ne!(second, first);
    assert_eq!(git(&remote, &["rev-parse", "pensieve^"]), first);
    let entries = git(&remote, &["show", "pensieve:u1/entries.jsonl"]);
    assert!(!entries.contains("커밋 메시지 접두어는"));
    let ok: Value = http(&app, "GET", "/api/backup", &[("cookie", &mine)], None)
        .await
        .1;
    assert!(ok["at"].is_string());
}
