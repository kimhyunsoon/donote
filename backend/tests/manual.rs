use std::process::Command;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::{App, handle};
use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::Author;
use donote_backend::manual::{self, Change};
use donote_backend::store;
use serde_json::{Value, json};

const MD: &str = "/할 일.md";
const TABLE: &str = "/가전.table.json";
const CAL: &str = "/일정.cal.json";
const PNG: &[u8] = b"\x89PNG\r\n\x1a\n-----";

struct Client {
    app: Arc<App>,
    cookie: String,
}

async fn bytes_of(res: Response<Body>) -> Vec<u8> {
    axum::body::to_bytes(res.into_body(), 1 << 26)
        .await
        .unwrap()
        .to_vec()
}

async fn json_of(res: Response<Body>) -> Value {
    serde_json::from_slice(&bytes_of(res).await).unwrap()
}

impl Client {
    async fn send(&self, method: &str, path: &str, kind: &str, body: Vec<u8>) -> Response<Body> {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookie);
        if !kind.is_empty() {
            b = b
                .header(header::CONTENT_TYPE, kind)
                .header(header::CONTENT_LENGTH, body.len());
        }
        handle(self.app.clone(), b.body(Body::from(body)).unwrap()).await
    }

    async fn get(&self, path: &str) -> Response<Body> {
        self.send("GET", path, "", vec![]).await
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let body = body.to_string().into_bytes();
        let res = self.send("POST", path, "application/json", body).await;
        (res.status().as_u16(), json_of(res).await)
    }

    async fn upload(&self, name: &str, content: &[u8]) -> (u16, Value) {
        let mut body = format!(
            "--XX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: text/html\r\n\r\n"
        )
        .into_bytes();
        body.extend(content);
        body.extend(b"\r\n--XX--\r\n");
        let kind = "multipart/form-data; boundary=XX";
        let res = self.send("POST", "/api/files", kind, body).await;
        (res.status().as_u16(), json_of(res).await)
    }
}

fn rev(path: &str) -> String {
    store::repo().snapshot().unwrap().docs[path].rev.clone()
}

fn text(path: &str) -> String {
    store::repo().snapshot().unwrap().docs[path].text.clone()
}

fn log(format: &str) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(store::repo().dir())
        .args(["log", &format!("--format={format}"), "main"])
        .output()
        .unwrap();
    String::from_utf8(out.stdout).unwrap()
}

/// 다른 쪽에서 커밋한 것처럼 문서 하나를 바꾼다
fn outside(path: &str, from: &str, to: &str) {
    let s = store::repo().snapshot().unwrap();
    let mut docs: Docs = s.to_docs();
    let now = docs[path].replacen(from, to, 1);
    docs.insert(path.into(), now);
    store::repo()
        .commit(s.commit.as_deref(), &docs, Author::Claude, "밖에서")
        .unwrap()
        .unwrap();
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn manual_edits_and_files() {
    let dir = std::env::temp_dir().join(format!("donote-manual-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let mut c = Client {
        app,
        cookie: String::new(),
    };

    // 로그인 없이는 모두 거부한다
    for (method, path) in [
        ("POST", "/api/edit/checkbox"),
        ("POST", "/api/edit/cell"),
        ("POST", "/api/edit/attach"),
        ("POST", "/api/files"),
        ("GET", "/api/files/unused"),
        ("GET", "/api/files/abc"),
        ("DELETE", "/api/files/abc"),
    ] {
        let res = c.send(method, path, "", vec![]).await;
        assert_eq!(res.status(), 401, "{method} {path}");
    }
    let login = json!({ "username": "tester", "password": "secret-pw" }).to_string();
    let res = c
        .send(
            "POST",
            "/api/auth/login",
            "application/json",
            login.into_bytes(),
        )
        .await;
    let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
    c.cookie = cookie.split(';').next().unwrap().into();

    let docs = Docs::from([
        (
            MD.into(),
            "# 할 일\n\n- [ ] 하나\n- [x] 둘\n\n끝\n".to_string(),
        ),
        (
            TABLE.into(),
            "{\n  \"title\": \"가전\",\n  \"columns\": [\n    {\"key\": \"name\", \"label\": \"이름\", \"type\": \"text\"},\n    {\"key\": \"status\", \"label\": \"상태\", \"type\": \"select\", \"options\": [\"주문\", \"완료\"]},\n    {\"key\": \"done\", \"label\": \"끝\", \"type\": \"check\"},\n    {\"key\": \"receipt\", \"label\": \"영수증\", \"type\": \"file\"}\n  ],\n  \"rows\": [\n    {\"id\": \"r_1\", \"name\": \"세탁기\", \"done\": false},\n    {\"id\": \"r_2\", \"name\": \"건조기\"}\n  ]\n}\n"
                .to_string(),
        ),
        (
            CAL.into(),
            "{\n  \"title\": \"일정\",\n  \"events\": [\n    {\"id\": \"e_1\", \"title\": \"점심\", \"start\": \"2026-12-04\"}\n  ]\n}\n"
                .to_string(),
        ),
    ]);
    store::repo()
        .commit(None, &docs, Author::Claude, "처음")
        .unwrap();

    // 체크박스: 커밋 하나로 남고, 새 rev 를 돌려준다
    let old = rev(MD);
    let check = |rev: &str, line: u64, on: bool| json!({ "path": MD, "rev": rev, "line": line, "checked": on });
    let (status, body) = c.post("/api/edit/checkbox", check(&old, 3, true)).await;
    assert_eq!(
        (status, body["rev"].as_str()),
        (200, Some(rev(MD).as_str()))
    );
    assert_eq!(text(MD), "# 할 일\n\n- [x] 하나\n- [x] 둘\n\n끝\n");
    assert_eq!(log("%an %s"), "manual 할 일: 할 일 체크\nclaude 처음\n");

    // 낡은 rev 는 409 이고 아무것도 바뀌지 않는다
    let before = (text(MD), log("%H"));
    let (status, body) = c.post("/api/edit/checkbox", check(&old, 4, false)).await;
    assert_eq!((status, &body["error"]), (409, &json!("changed")));
    assert_eq!(before, (text(MD), log("%H")));

    // 다른 문서만 바뀌었으면 보던 rev 로 저장된다
    let mine = rev(MD);
    outside(TABLE, "건조기", "로봇청소기");
    let (status, _) = c.post("/api/edit/checkbox", check(&mine, 4, false)).await;
    assert_eq!(status, 200);
    assert!(text(TABLE).contains("로봇청소기"));

    // 검사하는 사이에 다른 문서가 커밋되면 다시 읽어 저장하고, 그 문서가 바뀌었으면 거절한다
    let race = |path: &'static str, from: &'static str, to: &'static str| {
        let calls = std::cell::Cell::new(0);
        let out = manual::apply(MD, &rev(MD), |d| {
            calls.set(calls.get() + 1);
            if calls.get() == 1 {
                outside(path, from, to);
            }
            Ok(Change {
                text: d.text.replace("끝", "마지막"),
                message: "x".into(),
            })
        });
        (out.unwrap().status(), calls.get())
    };
    assert_eq!(race(TABLE, "로봇청소기", "건조기"), (200, 2));
    assert!(text(MD).contains("마지막") && text(TABLE).contains("건조기"));
    let before = log("%H").lines().count();
    assert_eq!(race(MD, "마지막", "끝"), (409, 1));
    assert_eq!(log("%H").lines().count(), before + 1);
    outside(TABLE, "건조기", "로봇청소기");

    // 이미 그 값이면 커밋하지 않는다
    let commits = log("%H");
    let (status, body) = c
        .post("/api/edit/checkbox", check(&rev(MD), 4, false))
        .await;
    assert_eq!(
        (status, body["rev"].as_str()),
        (200, Some(rev(MD).as_str()))
    );
    assert_eq!(commits, log("%H"));

    for (line, path, want) in [
        (1, MD, 400),
        (99, MD, 400),
        (3, TABLE, 400),
        (3, "/없음.md", 404),
    ] {
        let known = if want == 404 { "x".into() } else { rev(path) };
        let body = json!({ "path": path, "rev": known, "line": line, "checked": true });
        assert_eq!(c.post("/api/edit/checkbox", body).await.0, want, "{path}");
    }
    for body in [
        json!({}),
        json!({ "path": MD, "rev": rev(MD), "line": -1, "checked": true }),
    ] {
        assert_eq!(c.post("/api/edit/checkbox", body).await.0, 400);
    }

    // 표의 칸과 일정
    let cell = |row: &str, key: &str, v: Value| json!({ "path": TABLE, "rev": rev(TABLE), "rowId": row, "key": key, "value": v });
    assert_eq!(
        c.post("/api/edit/cell", cell("r_1", "done", json!(true)))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post("/api/edit/cell", cell("r_2", "status", json!("완료")))
            .await
            .0,
        200
    );
    assert!(text(TABLE).contains("{\"id\": \"r_1\", \"name\": \"세탁기\", \"done\": true}"));
    assert!(text(TABLE).contains("\"로봇청소기\", \"status\": \"완료\"}"));
    assert_eq!(
        c.post("/api/edit/cell", cell("r_2", "status", Value::Null))
            .await
            .0,
        200
    );
    assert!(!text(TABLE).contains("\"status\": \"완료\""));
    for (body, error) in [
        (cell("r_1", "name", json!("x")), "not_editable"),
        (cell("r_1", "status", json!("배송")), "invalid_value"),
        (cell("r_9", "done", json!(true)), "no_item"),
    ] {
        let (status, got) = c.post("/api/edit/cell", body).await;
        assert_eq!((status, &got["error"]), (400, &json!(error)));
    }
    let (status, _) = c
        .post(
            "/api/edit/cell",
            cell("r_1", "receipt", json!(["file:nope"])),
        )
        .await;
    assert_eq!(status, 422, "없는 파일");
    let stale = json!({ "path": TABLE, "rev": old, "rowId": "r_1", "key": "done", "value": false });
    assert_eq!(c.post("/api/edit/cell", stale).await.0, 409);
    let event =
        json!({ "path": CAL, "rev": rev(CAL), "eventId": "e_1", "key": "status", "value": "완료" });
    assert_eq!(c.post("/api/edit/cell", event).await.0, 200);
    assert!(text(CAL).contains("\"status\": \"완료\""));
    let res = c.get("/api/events?from=2026-12-01&to=2026-12-31").await;
    let events = json_of(res).await;
    assert_eq!(events["events"][0]["rev"], json!(rev(CAL)));

    // 파일: 내용으로 종류를 정한다
    let (status, png) = c.upload("영수증 %221%22.txt", PNG).await;
    assert_eq!(status, 201, "{png}");
    assert_eq!(png["mime"], "image/png");
    let (_, svg) = c.upload("a.svg", b"<svg onload=\"alert(1)\"/>").await;
    let (_, html) = c
        .upload("a.png", b"<!doctype html><script>1</script>")
        .await;
    let (_, pdf) = c.upload("a.pdf", b"%PDF-1.7").await;
    for (f, kind, how) in [
        (&png, "image/png", "inline"),
        (&pdf, "application/pdf", "inline"),
        (&svg, "application/octet-stream", "attachment"),
        (&html, "application/octet-stream", "attachment"),
    ] {
        let res = c
            .get(&format!("/api/files/{}", f["id"].as_str().unwrap()))
            .await;
        assert_eq!(res.status(), 200);
        let h = res.headers();
        assert_eq!(h[header::CONTENT_TYPE], kind);
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert!(h["content-disposition"].to_str().unwrap().starts_with(how));
    }
    let png_id = png["id"].as_str().unwrap().to_string();
    let png_path = format!("/api/files/{png_id}");
    let res = c.get(&png_path).await;
    let named = res.headers()["content-disposition"]
        .to_str()
        .unwrap()
        .to_string();
    assert!(
        named.ends_with("''%EC%98%81%EC%88%98%EC%A6%9D%20%221%22.txt"),
        "{named}"
    );
    assert_eq!(bytes_of(res).await, PNG);
    assert_eq!(std::fs::read(dir.join("files").join(&png_id)).unwrap(), PNG);

    let max = 20 * 1024 * 1024;
    assert_eq!(c.upload("a", &vec![0; max]).await.0, 201);
    assert_eq!(c.upload("a", &vec![0; max + 1]).await.0, 413);
    assert_eq!(c.get("/api/files/..%2fdonote.db").await.status(), 404);
    assert_eq!(c.get("/api/files/donote.db").await.status(), 404);

    // 붙이기: 표의 칸과 마크다운
    let mine = rev(MD);
    let (status, _) = c
        .post(
            "/api/edit/cell",
            cell("r_1", "receipt", json!([format!("file:{png_id}")])),
        )
        .await;
    assert_eq!(status, 200);
    let put = |rev: &str, line: Value, id: &str| json!({ "path": MD, "rev": rev, "line": line, "files": [id] });
    let pdf_id = pdf["id"].as_str().unwrap();
    assert_eq!(
        c.post("/api/edit/attach", put(&mine, json!(4), &png_id))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post("/api/edit/attach", put(&mine, json!(4), pdf_id))
            .await
            .0,
        409
    );
    assert_eq!(
        c.post("/api/edit/attach", put(&rev(MD), json!(null), pdf_id))
            .await
            .0,
        200
    );
    assert_eq!(
        c.post("/api/edit/attach", put(&rev(MD), json!(3), pdf_id))
            .await
            .0,
        400
    );
    assert_eq!(
        c.post("/api/edit/attach", put(&rev(MD), json!(null), "nope"))
            .await
            .0,
        400
    );
    assert!(
        text(MD).contains(&format!(
            "- [ ] 둘\n\n![영수증 \"1\".txt](file:{png_id})\n\n끝\n\n[a.pdf](file:{pdf_id})\n"
        )),
        "{}",
        text(MD)
    );

    // 안 쓰는 파일과 지우기
    let unused = |v: Value| -> Vec<String> {
        v["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|f| f["id"].as_str().unwrap().to_string())
            .collect()
    };
    let list = unused(json_of(c.get("/api/files/unused").await).await);
    assert!(!list.contains(&png_id) && !list.contains(&pdf_id.to_string()));
    let svg_id = svg["id"].as_str().unwrap().to_string();
    assert!(list.contains(&svg_id) && list.len() == 3);
    let del = |id: &str| format!("/api/files/{id}");
    assert_eq!(
        c.send("DELETE", &del(&png_id), "", vec![]).await.status(),
        409
    );
    assert_eq!(
        c.send("DELETE", &del(&svg_id), "", vec![]).await.status(),
        200
    );
    assert_eq!(
        c.send("DELETE", &del(&svg_id), "", vec![]).await.status(),
        404
    );
    assert!(!dir.join("files").join(&svg_id).exists());
    assert_eq!(c.get(&del(&svg_id)).await.status(), 404);

    // 형식이 깨진 문서가 가리키는 파일도 지우지 않는다
    let html_id = html["id"].as_str().unwrap().to_string();
    let docs_dir = store::repo().dir().to_path_buf();
    std::fs::write(
        docs_dir.join("깨짐.table.json"),
        format!("{{\"file:{html_id}\""),
    )
    .unwrap();
    for args in [
        vec!["add", "-A"],
        vec![
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        let ok = Command::new("git")
            .arg("-C")
            .arg(&docs_dir)
            .args(args)
            .status();
        assert!(ok.unwrap().success());
    }
    assert_eq!(
        c.send("DELETE", &del(&html_id), "", vec![]).await.status(),
        409
    );
    // 이때 수동 수정은 거부되고 원본은 그대로다
    let commits = log("%H");
    assert_eq!(
        c.post("/api/edit/checkbox", check(&rev(MD), 3, false))
            .await
            .0,
        422
    );
    assert_eq!(commits, log("%H"));

    let _ = std::fs::remove_dir_all(&dir);
}
