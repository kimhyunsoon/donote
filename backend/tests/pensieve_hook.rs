//! Claude Code 훅 경로: 키 범위, 넣는 것과 넣지 않는 것, 세션마다 한 번, 압축 뒤 시작 묶음, 읽기 기록
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::{bootstrap, params, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const MODERN: &str = "2026-07-28";

async fn http(app: &Arc<App>, path: &str, headers: &[(&str, &str)], body: Value) -> (u16, Value) {
    let mut b = Request::builder()
        .method("POST")
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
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

async fn make_key(app: &Arc<App>, cookie: &str, scopes: Value) -> (String, Value) {
    let (status, v) = http(
        app,
        "/api/mcp/keys",
        &[("cookie", cookie)],
        json!({ "name": "훅", "scopes": scopes }),
    )
    .await;
    assert_eq!(status, 200);
    (
        format!("Bearer {}", v["secret"].as_str().unwrap()),
        v["key"]["scopes"].clone(),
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
        "/api/mcp",
        &[("authorization", key)],
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
    )
    .await;
    v
}

async fn write(app: &Arc<App>, key: &str, title: &str, keys: Value, text: &str) -> String {
    let v = rpc(
        app,
        key,
        "tools/call",
        json!({ "name": "pensieve_write", "arguments": {
            "kind": "case", "subtype": "fix", "title": title, "areas": ["dev"], "keys": keys,
            "sources": [{ "kind": "conversation" }], "basis": "user",
            "body": [{ "t": "text", "c": [text] }]
        }}),
    )
    .await;
    v["result"]["structuredContent"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{v}"))
        .to_string()
}

fn failure(session: &str, command: &str, error: &str) -> Value {
    json!({
        "session_id": session, "hook_event_name": "PostToolUseFailure", "tool_name": "Bash",
        "tool_input": { "command": command }, "error": error
    })
}

fn context(v: &Value) -> &str {
    v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or("")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hook_recall() {
    let dir = std::env::temp_dir().join(format!("donote-hook-{}", std::process::id()));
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
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES ('other', ?, 'other')",
        params![password::hash_sync("secret-pw")],
    )
    .unwrap();
    let mine = login(&app).await;
    let (w, _) = make_key(&app, &mine, json!(["pensieve:write"])).await;
    let (recall, scopes) = make_key(&app, &mine, json!(["pensieve:recall"])).await;
    let (pages, _) = make_key(&app, &mine, json!(["pages:read"])).await;
    assert_eq!(scopes, json!(["pensieve:recall"]));

    let pk = write(
        &app,
        &w,
        "pkill -f: 패턴이 자기 셸 명령줄에도 있어 셸이 죽음(exit 144)",
        json!(["pkill", "exit144", "셸"]),
        "pkill -f 를 한 줄에 쓰면 셸 자신이 죽고 exit 144 로 끝난다",
    )
    .await;
    let gh = write(
        &app,
        &w,
        "개인 저장소의 gh 는 GH_CONFIG_DIR 로",
        json!(["gh", "github", "push", "계정"]),
        "기본 계정은 개인 저장소를 404 로 본다",
    )
    .await;
    write(
        &app,
        &w,
        "GitHub 이력 지우기: force push",
        json!(["git", "github", "push", "이력"]),
        "git push origin 으로 force push 해도 옛 커밋은 남는다",
    )
    .await;

    // 떠올리기 키는 MCP 도구를 쓰지 못한다
    let v = rpc(&app, &recall, "tools/list", json!({})).await;
    assert_eq!(v["result"]["tools"], json!([]));

    // 키가 없거나 틀리면 401, 범위가 없으면 403
    let hook = "/api/mcp/hook";
    let pk_fail = failure("s1", "pkill -f x; ss -ltn", "Exit code 144");
    let (status, _) = http(&app, hook, &[], pk_fail.clone()).await;
    assert_eq!(status, 401);
    let (status, _) = http(&app, hook, &[("authorization", &pages)], pk_fail.clone()).await;
    assert_eq!(status, 403);

    // 맞는 기억만 제목으로 넣고, 같은 세션에서는 한 번만
    let auth = [("authorization", recall.as_str())];
    let (status, v) = http(&app, hook, &auth, pk_fail.clone()).await;
    assert_eq!(status, 200);
    assert_eq!(
        v["hookSpecificOutput"]["hookEventName"],
        "PostToolUseFailure"
    );
    assert!(
        context(&v).contains(&pk) && !context(&v).contains(&gh),
        "{v}"
    );
    let (_, v) = http(&app, hook, &auth, pk_fail.clone()).await;
    assert_eq!(v, json!({}));

    // 파이프로 성공한 명령도 출력에 오류 모양이 있으면 본다. 쓰기 키도 받는다
    let piped = json!({
        "session_id": "s2", "hook_event_name": "PostToolUse", "tool_name": "Bash",
        "tool_input": { "command": "gh api repos/a/b 2>&1 | head -3" },
        "tool_response": { "stdout": "gh: Not Found (HTTP 404)", "stderr": "" }
    });
    let (_, v) = http(&app, hook, &[("authorization", &w)], piped).await;
    assert!(context(&v).contains(&gh), "{v}");

    // 평범한 실패와 오류 모양이 없는 출력, 다른 도구는 조용하다
    let quiet = [
        failure(
            "s3",
            "git push origin feat",
            "Exit code 1\n ! [rejected] feat -> feat (fetch first)\nerror: failed to push some refs",
        ),
        failure(
            "s3",
            "cat a/b.ts",
            "Exit code 1\ncat: a/b.ts: No such file or directory",
        ),
        json!({ "session_id": "s3", "hook_event_name": "PostToolUse", "tool_name": "Bash",
            "tool_input": { "command": "grep -rn error src" }, "tool_response": { "stdout": "src/a.rs: // error handling", "stderr": "" } }),
        json!({ "session_id": "s3", "hook_event_name": "PostToolUseFailure", "tool_name": "Edit",
            "tool_input": {}, "error": "Exit code 144" }),
        json!({ "session_id": "s3", "hook_event_name": "SessionStart", "source": "startup", "cwd": "~" }),
        json!({ "session_id": "s4", "hook_event_name": "SessionStart", "source": "startup", "cwd": "~/w/app/src",
            "dir": "~/w/app", "repo": "Acme/App" }),
        json!({ "session_id": "s4", "hook_event_name": "SessionStart", "source": "clear", "cwd": "~/w/lib",
            "dir": "~/w/lib", "repo": "acme/lib" }),
        json!({ "session_id": "s4", "hook_event_name": "SessionStart", "source": "resume", "cwd": "~/w/lib",
            "dir": "~/w/lib", "repo": "", "entry": "cli", "attended": "1" }),
        json!({ "session_id": "s5", "hook_event_name": "SessionStart", "source": "startup", "cwd": "~/w/app",
            "entry": "sdk-cli", "attended": "0" }),
        json!("not an object"),
    ];
    for q in quiet {
        let (status, v) = http(&app, hook, &auth, q.clone()).await;
        assert_eq!((status, &v), (200, &json!({})), "{q}");
    }
    // 묶음을 싣지 않는 세션 시작은 작업 폴더의 원격 저장소만 남기고 읽기 기록은 남기지 않는다. 원격이 없어진 폴더는 지운다
    let dirs = db::all(
        &db::conn(),
        "SELECT dir, repo FROM pv_dirs ORDER BY dir",
        params![],
    )
    .unwrap();
    let dirs: Vec<(String, String)> = dirs
        .iter()
        .map(|r| {
            (
                db::text(r, "dir").unwrap().to_string(),
                db::text(r, "repo").unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(dirs, vec![("~/w/app".to_string(), "acme/app".to_string())]);

    // 사람이 새로 연 세션에는 시작 묶음을 싣고, 훅을 깔라는 절은 뺀다
    let (_, v) = http(
        &app,
        hook,
        &auth,
        json!({ "session_id": "s6", "hook_event_name": "SessionStart", "source": "startup", "cwd": "~/x",
            "entry": "cli", "attended": "1" }),
    )
    .await;
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert!(context(&v).contains("Pensieve 시작 묶음"), "{v}");
    assert!(!context(&v).contains("## 이 기기"), "{v}");
    assert!(context(&v).chars().count() <= 10_000);

    // 압축 뒤에는 시작 묶음을 싣고, 그 세션에 넣은 기억을 다시 넣을 수 있다
    let (_, v) = http(
        &app,
        hook,
        &auth,
        json!({ "session_id": "s1", "hook_event_name": "SessionStart", "source": "compact", "cwd": "~/x" }),
    )
    .await;
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
    assert!(context(&v).contains("Pensieve 시작 묶음"), "{v}");
    assert!(context(&v).chars().count() <= 10_000);
    let (_, v) = http(&app, hook, &auth, pk_fail).await;
    assert!(context(&v).contains(&pk));

    // 읽기 기록에는 명령과 오류 글이 없고, 쓰임 통계는 훅을 찾기와 세션에 섞지 않는다
    let rows = db::all(
        &db::conn(),
        "SELECT tool, args FROM pv_reads WHERE tool LIKE 'hook_%'",
        params![],
    )
    .unwrap();
    assert!(!rows.is_empty());
    for r in &rows {
        let args = db::text(r, "args").unwrap_or("");
        assert!(!args.contains("pkill") && !args.contains("404"), "{args}");
    }
    let v = rpc(
        &app,
        &w,
        "tools/call",
        json!({ "name": "pensieve_usage", "arguments": { "days": 1 } }),
    )
    .await;
    let u = &v["result"]["structuredContent"];
    assert_eq!(u["hooks"]["compact_starts"], 1, "{u}");
    assert_eq!(u["hooks"]["injected"], 3, "{u}");
    assert_eq!(u["hooks"]["open_starts"], 1, "{u}");
    assert_eq!(u["sessions"]["n"], 1);
    assert_eq!(u["sessions"]["by_cwd"]["~/x"], 1);
    assert_eq!(u["searches"]["n"], 0);
    let _ = std::fs::remove_dir_all(&dir);
}
