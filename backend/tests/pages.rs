use std::process::Command;
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, Response, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::Author;
use donote_backend::server;
use donote_backend::{pending, store};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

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
    serde_json::from_slice(&bytes_of(res).await).unwrap_or(Value::Null)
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
        let (_stop, rx) = watch::channel(false);
        let router = server::router(self.app.clone(), rx);
        let req = b.body(Body::from(body)).unwrap();
        router.oneshot(req).await.unwrap()
    }

    /// 본문 없이 헤더를 붙여 보낸다
    async fn with(&self, method: &str, path: &str, headers: &[(&str, &str)]) -> Response<Body> {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookie);
        for (k, v) in headers {
            b = b.header(*k, *v);
        }
        let (_stop, rx) = watch::channel(false);
        let router = server::router(self.app.clone(), rx);
        router
            .oneshot(b.body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    async fn get(&self, path: &str) -> Value {
        let res = self.send("GET", path, "", vec![]).await;
        assert_eq!(res.status(), 200, "{path}");
        json_of(res).await
    }

    async fn post(&self, path: &str, body: Value) -> (u16, Value) {
        let body = body.to_string().into_bytes();
        let res = self.send("POST", path, "application/json", body).await;
        (res.status().as_u16(), json_of(res).await)
    }

    async fn delete(&self, path: &str) -> (u16, Value) {
        let res = self.send("DELETE", path, "", vec![]).await;
        (res.status().as_u16(), json_of(res).await)
    }

    async fn ops(&self, page: &str, ops: Value) -> (u16, Value) {
        self.post(&format!("/api/pages/{page}/ops"), json!({ "ops": ops }))
            .await
    }

    async fn ok(&self, page: &str, ops: Value) -> Value {
        let (status, v) = self.ops(page, ops).await;
        assert_eq!(status, 200, "{v}");
        v
    }

    async fn page(&self, id: &str) -> Value {
        self.get(&format!("/api/pages/{id}")).await
    }

    async fn rev(&self, page: &str, block: &str) -> Value {
        self.block(page, block).await["rev"].clone()
    }

    async fn block(&self, page: &str, block: &str) -> Value {
        let p = self.page(page).await;
        let list = p["blocks"].as_array().unwrap();
        list.iter()
            .find(|b| b["id"] == block)
            .cloned()
            .unwrap_or(Value::Null)
    }

    async fn order(&self, page: &str) -> Vec<String> {
        let p = self.page(page).await;
        p["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["id"].as_str().unwrap().to_string())
            .collect()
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

fn git(args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(store::repo().dir())
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    String::from_utf8(out.stdout).unwrap().trim().to_string()
}

fn head() -> String {
    git(&["rev-parse", "main"])
}

fn count() -> usize {
    git(&["log", "--format=%H", "main"]).lines().count()
}

fn committed(path: &str) -> String {
    store::repo().snapshot().unwrap().docs[path].text.clone()
}

fn flush() {
    pending::flush(&store::write_lock()).unwrap();
}

/// 다른 쪽에서 커밋한 것처럼 문서 하나를 바꾼다
fn outside(path: &str, from: &str, to: &str) {
    let s = store::repo().snapshot().unwrap();
    let mut docs: Docs = s.to_docs();
    assert!(docs[path].contains(from));
    let now = docs[path].replacen(from, to, 1);
    docs.insert(path.into(), now);
    store::repo()
        .commit(s.commit.as_deref(), &docs, Author::Manual, "밖에서")
        .unwrap()
        .unwrap();
}

fn text(id: &str, s: &str) -> Value {
    json!({ "id": id, "t": "text", "c": [s] })
}

const TABLE: &str = "{\"v\":1,\"cols\":[{\"id\":\"c_1\",\"t\":\"content\",\"name\":\"내용\"}]}\n{\"id\":\"r_1\",\"c_1\":[\"가위\"]}\n";

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn pages_blocks_and_files() {
    let dir = std::env::temp_dir().join(format!("donote-pages-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("COMMIT_SECONDS", "3600");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let mut c = Client {
        app,
        cookie: String::new(),
    };

    // 로그인 없이는 모두 거부한다
    for (method, path) in [
        ("GET", "/api/pages"),
        ("POST", "/api/pages"),
        ("GET", "/api/pages/p_a"),
        ("DELETE", "/api/pages/p_a"),
        ("POST", "/api/pages/p_a/ops"),
        ("POST", "/api/pages/p_a/leave"),
        ("GET", "/api/search?q=a"),
        ("POST", "/api/pages/p_a/place"),
        ("GET", "/api/visits"),
        ("POST", "/api/visits"),
        ("POST", "/api/files"),
        ("GET", "/api/files"),
        ("GET", "/api/files/unused"),
        ("GET", "/api/files/abc"),
        ("DELETE", "/api/files/abc"),
        ("GET", "/api/pages/p_a/share"),
        ("POST", "/api/pages/p_a/share"),
    ] {
        let res = c.send(method, path, "", vec![]).await;
        assert_eq!(res.status(), 401, "{method} {path}");
    }
    let login = json!({ "username": "tester", "password": "secret-pw" }).to_string();
    let path = "/api/auth/login";
    let res = c
        .send("POST", path, "application/json", login.into_bytes())
        .await;
    let cookie = res.headers()[header::SET_COOKIE].to_str().unwrap();
    c.cookie = cookie.split(';').next().unwrap().into();

    pages(&c).await;
    blocks(&c).await;
    home(&c).await;
    conflicts(&c).await;
    moves(&c).await;
    places(&c).await;
    commits(&c).await;
    files(&c, &dir).await;
    ranges(&c).await;
    shares(&c).await;
    broken(&c).await;
    let _ = std::fs::remove_dir_all(&dir);
}

async fn pages(c: &Client) {
    let (status, v) = c
        .post(
            "/api/pages",
            json!({ "title": "집", "icon": "house", "id": "p_house" }),
        )
        .await;
    assert_eq!((status, &v["id"]), (201, &json!("p_house")));
    let (status, v) = c.post("/api/pages", json!({ "title": "답사" })).await;
    assert_eq!(status, 201);
    let trip = v["id"].as_str().unwrap().to_string();
    assert!(trip.starts_with("p_"));
    for body in [
        json!({}),
        json!({ "title": 1 }),
        json!({ "title": "가\n나" }),
        json!({ "title": "a", "icon": "<svg>" }),
        json!({ "title": "a", "id": "../a" }),
        json!({ "title": "a", "id": "b_1" }),
        json!([]),
    ] {
        assert_eq!(c.post("/api/pages", body.clone()).await.0, 400, "{body}");
    }
    let again = json!({ "title": "둘", "id": "p_house" });
    assert_eq!(c.post("/api/pages", again).await.0, 409);

    // 새 맨 위 페이지는 끝에 붙는다
    let tree = c.get("/api/pages").await;
    assert_eq!(tree["nodes"][0]["icon"], "house");
    assert_eq!(tree["nodes"][1]["title"], "답사");
    // 아직 커밋하지 않았다
    assert_eq!(store::repo().head().unwrap(), None);

    // 제목과 아이콘
    let p = c.page("p_house").await;
    let put = |rev: &Value| json!([{ "op": "head", "rev": rev, "title": "우리 집" }]);
    let done = c.ok("p_house", put(&p["head"])).await;
    assert_ne!(done["head"], p["head"]);
    // 같은 것을 다시 보내도 된다
    c.ok("p_house", put(&p["head"])).await;
    let other = json!([{ "op": "head", "rev": p["head"], "title": "다른 집", "icon": null }]);
    let (status, v) = c.ops("p_house", other.clone()).await;
    assert_eq!((status, &v["error"]), (409, &json!("changed")));
    assert_eq!(v["head"]["title"], "우리 집");
    let now = json!([{ "op": "head", "rev": v["head"]["rev"], "title": "집" }]);
    c.ok("p_house", now).await;
    // 내용이 같으면 rev 도 같다
    assert_eq!(c.get("/api/pages").await["rev"], tree["rev"]);

    assert_eq!(c.delete(&format!("/api/pages/{trip}")).await.0, 200);
    assert_eq!(c.delete(&format!("/api/pages/{trip}")).await.0, 404);
    assert_ne!(c.get("/api/pages").await["rev"], tree["rev"]);
    assert_eq!(c.ops("p_none", json!([{ "op": "head" }])).await.0, 404);
}

async fn blocks(c: &Client) {
    let put =
        |id: &str, after: Value| json!({ "op": "insert", "after": after, "block": text(id, id) });
    let v = c
        .ok(
            "p_house",
            json!([
                put("b_1", Value::Null),
                put("b_2", json!("b_1")),
                put("b_0", Value::Null)
            ]),
        )
        .await;
    assert_eq!(c.order("p_house").await, ["b_0", "b_1", "b_2"]);
    assert_eq!(v["revs"]["b_1"], c.rev("p_house", "b_1").await);

    // 다시 온 같은 넣기는 한 번만, 같은 id 의 다른 내용은 거절한다
    c.ok("p_house", json!([put("b_1", Value::Null)])).await;
    assert_eq!(c.order("p_house").await.len(), 3);
    let other = json!([{ "op": "insert", "after": null, "block": text("b_1", "다름") }]);
    assert_eq!(c.ops("p_house", other).await.0, 409);

    // 바꾸기와 종류 바꾸기
    let rev = c.rev("p_house", "b_1").await;
    let to = json!({ "id": "b_1", "t": "heading", "level": 2, "c": ["제목"] });
    let v = c
        .ok("p_house", json!([{ "op": "set", "rev": rev, "block": to }]))
        .await;
    assert_ne!(v["revs"]["b_1"], rev);
    assert_eq!(c.block("p_house", "b_1").await["level"], 2);

    // 옮기기
    let shift = |id: &str, after: Value| json!([{ "op": "move", "id": id, "after": after }]);
    c.ok("p_house", shift("b_2", Value::Null)).await;
    assert_eq!(c.order("p_house").await, ["b_2", "b_0", "b_1"]);
    c.ok("p_house", shift("b_2", json!("b_1"))).await;
    assert_eq!(c.order("p_house").await, ["b_0", "b_1", "b_2"]);

    // 하위 페이지
    let sub = json!([{
        "op": "insert", "after": "b_2",
        "block": { "id": "b_p", "t": "page", "page": "p_work" },
        "page": { "title": "작업실", "icon": "lamp" },
    }]);
    c.ok("p_house", sub).await;
    let p = c.page("p_work").await;
    assert_eq!(
        (&p["title"], &p["parent"]),
        (&json!("작업실"), &json!("p_house"))
    );
    assert_eq!(p["path"][0]["title"], "집");
    let tree = c.get("/api/pages").await;
    assert_eq!(tree["nodes"][0]["children"][0]["id"], "p_work");

    // 잘못된 연산은 하나라도 있으면 묶음 전체를 저장하지 않는다
    let before = c.page("p_house").await;
    let rev = c.rev("p_house", "b_2").await;
    let page_rev = c.rev("p_house", "b_p").await;
    for (op, want) in [
        (json!({ "op": "burn" }), 400),
        (json!("remove"), 400),
        (json!({ "op": "remove", "id": "b_2" }), 400),
        (json!({ "op": "remove", "rev": rev }), 400),
        (json!({ "op": "insert", "block": text("b_x", "x") }), 400),
        (
            json!({ "op": "insert", "after": 1, "block": text("b_x", "x") }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": text("x", "x") }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "t": "text" } }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "quote" } }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "page", "page": "p_x" } }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "page", "page": "p_house" }, "page": { "title": "x" } }),
            409,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "table", "view": "table", "table": "t_x" } }),
            400,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "pageref", "page": "p_none" } }),
            422,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "text", "c": [{ "user": 99 }] } }),
            422,
        ),
        (
            json!({ "op": "insert", "after": null, "block": { "id": "b_x", "t": "file", "file": "nope", "as": "file" } }),
            422,
        ),
        (
            json!({ "op": "set", "rev": page_rev, "block": text("b_p", "x") }),
            400,
        ),
        (
            json!({ "op": "set", "rev": page_rev, "block": { "id": "b_p", "t": "page", "page": "p_x" } }),
            400,
        ),
        (
            json!({ "op": "set", "rev": rev, "block": { "id": "b_2", "t": "page", "page": "p_work" } }),
            400,
        ),
        (json!({ "op": "move", "id": "b_2", "after": "b_2" }), 400),
        (json!({ "op": "move", "id": "b_2" }), 400),
        (json!({ "op": "move", "id": "b_2", "after": "b_none" }), 409),
        (json!({ "op": "send", "id": "b_2", "to": "p_house" }), 400),
        (json!({ "op": "send", "id": "b_2", "to": "p_none" }), 404),
        (json!({ "op": "send", "id": "b_p", "to": "p_work" }), 400),
    ] {
        let first = json!({ "op": "insert", "after": null, "block": text("b_ok", "x") });
        let (status, v) = c.ops("p_house", json!([first, op])).await;
        assert_eq!(status, want, "{op} {v}");
    }
    assert_eq!(c.page("p_house").await, before);
    for body in [
        json!({}),
        json!({ "ops": [] }),
        json!({ "ops": 1 }),
        json!([]),
    ] {
        assert_eq!(c.post("/api/pages/p_house/ops", body).await.0, 400);
    }
}

fn minutes_ago(v: &Value) -> i64 {
    let at = chrono::NaiveDateTime::parse_from_str(v.as_str().unwrap(), "%Y-%m-%dT%H:%M").unwrap();
    let now = chrono::Utc::now() + chrono::Duration::hours(9);
    (now.naive_utc() - at).num_minutes()
}

async fn home(c: &Client) {
    let (_, v) = c.post("/api/pages", json!({ "title": "시각" })).await;
    let id = v["id"].as_str().unwrap().to_string();
    let put: Vec<Value> = (0..12)
        .map(|i| json!({ "op": "insert", "after": null, "block": text(&format!("b_home{i}"), if i == 11 { "" } else { "글" }) }))
        .collect();
    c.ok(&id, json!(put)).await;
    let v = c.get("/api/home").await;
    let p = &v["pages"][&id];
    // 빈 글은 빼고 앞부분만
    assert_eq!(p["blocks"].as_array().unwrap().len(), 6);
    assert_eq!(p["blocks"][0]["id"], "b_home10");
    assert!((0..2).contains(&minutes_ago(&p["at"])));
    assert_eq!(c.page(&id).await["at"], p["at"]);

    // 커밋한 뒤에는 그 문서를 바꾼 커밋의 때를 쓴다
    flush();
    let before = pending::times().unwrap();
    let path = format!("/pages/{id}.jsonl");
    assert!(before[&path] > 0);
    std::thread::sleep(std::time::Duration::from_millis(1100));
    c.ok(
        "p_house",
        json!([{ "op": "insert", "after": null, "block": text("b_hometmp", "글") }]),
    )
    .await;
    flush();
    let after = pending::times().unwrap();
    assert_eq!(after[&path], before[&path]);
    assert!(after["/pages/p_house.jsonl"] > before["/pages/p_house.jsonl"]);
    let rev = c.rev("p_house", "b_hometmp").await;
    c.ok(
        "p_house",
        json!([{ "op": "remove", "id": "b_hometmp", "rev": rev }]),
    )
    .await;
    assert_eq!(c.delete(&format!("/api/pages/{id}")).await.0, 200);
    flush();
}

async fn conflicts(c: &Client) {
    let rev = c.rev("p_house", "b_2").await;
    let set = |s: &str, rev: &Value| json!([{ "op": "set", "rev": rev, "block": text("b_2", s) }]);
    c.ok("p_house", set("먼저", &rev)).await;
    // 낡은 rev 는 409 이고 지금 내용을 준다
    let (status, v) = c.ops("p_house", set("나중", &rev)).await;
    assert_eq!((status, &v["error"]), (409, &json!("changed")));
    assert_eq!(v["blocks"]["b_2"]["c"], json!(["먼저"]));
    assert_eq!(c.block("p_house", "b_2").await["c"], json!(["먼저"]));
    // 받은 rev 로 다시 보내면 저장된다
    c.ok("p_house", set("나중", &v["blocks"]["b_2"]["rev"]))
        .await;
    // 이미 그 내용이면 rev 가 낡아도 된다
    c.ok("p_house", set("나중", &rev)).await;
    // 다른 블럭이 바뀌거나 자리가 바뀐 것은 부딪치지 않는다
    let rev = c.rev("p_house", "b_2").await;
    let b0 = c.rev("p_house", "b_0").await;
    c.ok(
        "p_house",
        json!([
            { "op": "set", "rev": b0, "block": text("b_0", "다른 블럭") },
            { "op": "move", "id": "b_2", "after": null },
        ]),
    )
    .await;
    c.ok("p_house", set("그대로", &rev)).await;

    // 지워진 블럭
    let rev = c.rev("p_house", "b_0").await;
    let drop = json!([{ "op": "remove", "id": "b_0", "rev": rev }]);
    let stale = json!([{ "op": "remove", "id": "b_0", "rev": "0" }]);
    let (status, v) = c.ops("p_house", stale).await;
    assert_eq!(
        (status, &v["blocks"]["b_0"]["c"]),
        (409, &json!(["다른 블럭"]))
    );
    c.ok("p_house", drop.clone()).await;
    c.ok("p_house", drop).await;
    let gone = json!([{ "op": "set", "rev": rev, "block": text("b_0", "x") }]);
    let (status, v) = c.ops("p_house", gone).await;
    assert_eq!((status, &v["blocks"]["b_0"]), (409, &Value::Null));
}

async fn moves(c: &Client) {
    // 표가 있는 페이지는 커밋으로 만들어 둔다
    flush();
    let s = store::repo().snapshot().unwrap();
    let mut docs = s.to_docs();
    let work = format!(
        "{}{}\n",
        docs["/pages/p_work.jsonl"], r#"{"id":"b_t","t":"table","view":"table","table":"t_1"}"#
    );
    docs.insert("/pages/p_work.jsonl".into(), work);
    docs.insert("/tables/t_1.jsonl".into(), TABLE.into());
    store::repo()
        .commit(s.commit.as_deref(), &docs, Author::Manual, "표")
        .unwrap();
    c.post("/api/pages", json!({ "title": "보관", "id": "p_box" }))
        .await;

    // 다른 페이지로: 쌓인 편집과 따로, 두 파일을 한 커밋으로 바꾼다
    c.ok(
        "p_work",
        json!([{ "op": "insert", "after": null, "block": text("b_w", "편집") }]),
    )
    .await;
    let before = count();
    let send = |id: &str, to: &str| json!([{ "op": "send", "id": id, "to": to }]);
    c.ok("p_work", send("b_w", "p_box")).await;
    assert_eq!(count(), before + 2);
    assert_eq!(
        git(&["show", "--format=%s", "--name-only", "main"]),
        "보관 외 1: 고침\n\npages/p_box.jsonl\npages/p_work.jsonl"
    );
    assert_eq!(c.order("p_box").await, ["b_w"]);
    // 다시 와도 된다
    c.ok("p_work", send("b_w", "p_box")).await;
    assert_eq!(count(), before + 2);

    // 표 블럭을 옮기면 표 파일은 그대로다
    let place = json!([{ "op": "send", "id": "b_t", "to": "p_box", "after": null }]);
    c.ok("p_work", place).await;
    assert_eq!(c.order("p_box").await, ["b_t", "b_w"]);
    assert_eq!(committed("/tables/t_1.jsonl"), TABLE);
    assert_eq!(
        c.page("p_box").await["tables"]["t_1"]["rows"][0]["c_1"],
        json!(["가위"])
    );
    assert_eq!(
        c.get("/api/search?q=%EA%B0%80%EC%9C%84").await["results"][0]["id"],
        "p_box"
    );

    // 하위 페이지를 옮기면 parent 도 바뀐다
    c.ok("p_house", send("b_p", "p_box")).await;
    assert_eq!(c.page("p_work").await["parent"], "p_box");
    assert_eq!(c.order("p_house").await, ["b_2", "b_1"]);
    // 자기 안으로는 옮길 수 없다
    let inner = json!([{
        "op": "insert", "after": null,
        "block": { "id": "b_in", "t": "page", "page": "p_in" }, "page": { "title": "안" },
    }]);
    c.ok("p_work", inner).await;
    assert_eq!(c.ops("p_box", send("b_p", "p_in")).await.0, 400);

    // 참조하는 곳이 있으면 지우지 않는다. 함께 지워지는 페이지끼리는 막지 않는다
    let refer = json!([{ "op": "insert", "after": null, "block": { "id": "b_r", "t": "pageref", "page": "p_in" } }]);
    c.ok("p_house", refer).await;
    let inside = json!([{ "op": "insert", "after": null, "block": { "id": "b_s", "t": "text", "c": [{ "page": "p_work" }] } }]);
    c.ok("p_in", inside).await;
    let rev = c.rev("p_box", "b_p").await;
    let drop = json!([{ "op": "remove", "id": "b_p", "rev": rev }]);
    for (status, v) in [
        c.ops("p_box", drop.clone()).await,
        c.delete("/api/pages/p_work").await,
    ] {
        assert_eq!((status, &v["error"]), (409, &json!("referenced")));
        assert_eq!(v["pages"], json!([{ "id": "p_house", "title": "집" }]));
    }
    let rev = c.rev("p_house", "b_r").await;
    c.ok(
        "p_house",
        json!([{ "op": "remove", "id": "b_r", "rev": rev }]),
    )
    .await;

    // 블럭을 지우면 하위 페이지와 표 파일도 같은 커밋에서 지운다
    flush();
    let before = count();
    c.ok("p_box", drop).await;
    let rev = c.rev("p_box", "b_t").await;
    c.ok(
        "p_box",
        json!([{ "op": "remove", "id": "b_t", "rev": rev }]),
    )
    .await;
    assert_eq!(count(), before);
    flush();
    assert_eq!(count(), before + 1);
    let left: Vec<String> = store::repo()
        .snapshot()
        .unwrap()
        .docs
        .keys()
        .cloned()
        .collect();
    assert_eq!(left, ["/pages/p_box.jsonl", "/pages/p_house.jsonl"]);
    let res = c.send("GET", "/api/pages/p_in", "", vec![]).await;
    assert_eq!(res.status(), 404);
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap().to_string())
        .collect()
}

async fn places(c: &Client) {
    let roots = || async { ids(&c.get("/api/pages").await["nodes"]) };
    c.post("/api/pages", json!({ "title": "가", "id": "p_a" }))
        .await;
    assert_eq!(roots().await, ["p_house", "p_box", "p_a"]);
    // 하위 페이지는 부모의 맨 끝에 만든다
    let child = json!({ "title": "안", "id": "p_c", "parent": "p_a" });
    assert_eq!(c.post("/api/pages", child).await.0, 201);
    let a = c.page("p_a").await;
    assert_eq!(
        a["blocks"].as_array().unwrap().last().unwrap()["page"],
        "p_c"
    );
    assert_eq!(c.page("p_c").await["parent"], "p_a");
    let lost = json!({ "title": "x", "parent": "p_none" });
    assert_eq!(c.post("/api/pages", lost).await.0, 404);
    let tree = c.get("/api/pages").await;
    assert_eq!(tree["nodes"][2]["head"], a["head"]);

    // 맨 위끼리는 순서만 바뀐다
    let place = |id: &str, body: Value| {
        let path = format!("/api/pages/{id}/place");
        async move { c.post(&path, body).await.0 }
    };
    let n = count();
    assert_eq!(
        place("p_a", json!({ "parent": null, "after": null })).await,
        200
    );
    assert_eq!(
        place("p_box", json!({ "parent": null, "after": "p_house" })).await,
        200
    );
    assert_eq!(roots().await, ["p_a", "p_house", "p_box"]);
    assert_eq!(count(), n);

    // 맨 위를 다른 페이지 안으로. 끝에 page 블럭이 생기고 바로 커밋한다
    assert_eq!(place("p_box", json!({ "parent": "p_a" })).await, 200);
    assert!(count() > n);
    assert_eq!(c.page("p_box").await["parent"], "p_a");
    let children = |tree: &Value| ids(&tree["nodes"][0]["children"]);
    assert_eq!(children(&c.get("/api/pages").await), ["p_c", "p_box"]);
    assert_eq!(roots().await, ["p_a", "p_house"]);
    // 같은 부모 안에서 맨 앞으로, 그리고 형제 다음으로
    assert_eq!(
        place("p_box", json!({ "parent": "p_a", "after": null })).await,
        200
    );
    assert_eq!(children(&c.get("/api/pages").await), ["p_box", "p_c"]);
    assert_eq!(
        place("p_box", json!({ "parent": "p_a", "after": "p_c" })).await,
        200
    );
    assert_eq!(children(&c.get("/api/pages").await), ["p_c", "p_box"]);
    // 자기 안으로는 옮길 수 없다
    assert_eq!(place("p_a", json!({ "parent": "p_box" })).await, 400);
    assert_eq!(place("p_a", json!({ "parent": "p_a" })).await, 400);
    assert_eq!(
        place("p_box", json!({ "parent": "p_a", "after": "p_none" })).await,
        409
    );
    // 맨 위로 꺼낸다
    assert_eq!(
        place("p_box", json!({ "parent": null, "after": "p_a" })).await,
        200
    );
    assert_eq!(roots().await, ["p_a", "p_box", "p_house"]);
    assert_eq!(c.page("p_box").await["parent"], Value::Null);
    assert_eq!(children(&c.get("/api/pages").await), ["p_c"]);
    assert_eq!(place("p_none", json!({ "parent": null })).await, 404);
    assert_eq!(place("p_a", json!({ "after": null })).await, 400);
    assert_eq!(place("p_a", json!({ "parent": 1 })).await, 400);

    // 최근에 연 페이지
    assert_eq!(c.get("/api/visits").await["pages"], json!([]));
    for p in ["p_a", "p_box", "p_a", "p_c"] {
        assert_eq!(c.post("/api/visits", json!({ "page": p })).await.0, 200);
        // 순서는 ms 단위 시각으로 가린다
        tokio::time::sleep(std::time::Duration::from_millis(2)).await;
    }
    assert_eq!(
        c.post("/api/visits", json!({ "page": "p_none" })).await.0,
        404
    );
    assert_eq!(c.post("/api/visits", json!({})).await.0, 400);
    let recent = c.get("/api/visits").await;
    assert_eq!(ids(&recent["pages"]), ["p_c", "p_a", "p_box"]);
    assert_eq!(recent["pages"][0]["title"], "안");
    // 지운 페이지는 보이지 않는다
    assert_eq!(c.delete("/api/pages/p_c").await.0, 200);
    assert_eq!(ids(&c.get("/api/visits").await["pages"]), ["p_a", "p_box"]);
    assert_eq!(c.delete("/api/pages/p_a").await.0, 200);
    assert_eq!(roots().await, ["p_box", "p_house"]);
    flush();
}

async fn commits(c: &Client) {
    // 여러 번 고쳐도 떠날 때 커밋 하나다
    let before = count();
    for (i, s) in ["가", "나", "다"].iter().enumerate() {
        let after = if i == 0 { Value::Null } else { json!("b_c0") };
        let put = json!([{ "op": "insert", "after": after, "block": text(&format!("b_c{i}"), s) }]);
        c.ok("p_house", put).await;
    }
    assert_eq!(count(), before);
    assert_eq!(c.order("p_house").await[..3], ["b_c0", "b_c2", "b_c1"]);
    assert_eq!(c.post("/api/pages/p_house/leave", json!({})).await.0, 200);
    assert_eq!(count(), before + 1);
    assert_eq!(
        git(&["log", "-1", "--format=%an|%s", "main"]),
        "manual|집: 고침"
    );
    assert!(committed("/pages/p_house.jsonl").contains("[\"다\"]"));
    // 남은 것이 없으면 커밋하지 않는다
    assert_eq!(c.post("/api/pages/p_house/leave", json!({})).await.0, 200);
    assert_eq!(count(), before + 1);
    // 도로 되돌린 편집도 남지 않는다
    let rev = c.rev("p_house", "b_c0").await;
    let v = c
        .ok(
            "p_house",
            json!([{ "op": "set", "rev": rev, "block": text("b_c0", "라") }]),
        )
        .await;
    let back = json!([{ "op": "set", "rev": v["revs"]["b_c0"], "block": text("b_c0", "가") }]);
    c.ok("p_house", back).await;
    flush();
    assert_eq!(count(), before + 1);

    // 편집을 쌓는 동안 다른 커밋이 들어오면 합친다
    let rev = c.rev("p_house", "b_c1").await;
    c.ok(
        "p_house",
        json!([{ "op": "set", "rev": rev, "block": text("b_c1", "내 편집") }]),
    )
    .await;
    outside("/pages/p_house.jsonl", "[\"다\"]", "[\"밖에서\"]");
    let seen = c.page("p_house").await.to_string();
    assert!(seen.contains("내 편집") && seen.contains("밖에서"));
    let put = json!([{ "op": "insert", "after": null, "block": text("b_c9", "더") }]);
    c.ok("p_house", put).await;
    flush();
    let now = committed("/pages/p_house.jsonl");
    assert!(now.contains("내 편집") && now.contains("밖에서") && now.contains("[\"더\"]"));
    // 같은 블럭이 겹치면 편집을 잃지 않는다
    let rev = c.rev("p_house", "b_c1").await;
    c.ok(
        "p_house",
        json!([{ "op": "set", "rev": rev, "block": text("b_c1", "내 글") }]),
    )
    .await;
    outside("/pages/p_house.jsonl", "내 편집", "남의 글");
    assert_eq!(c.block("p_house", "b_c1").await["c"], json!(["내 글"]));
    flush();
    assert!(committed("/pages/p_house.jsonl").contains("내 글"));
}

async fn files(c: &Client, dir: &std::path::Path) {
    // 내용으로 종류를 정한다
    let (status, png) = c.upload("영수증 %221%22.txt", PNG).await;
    assert_eq!(status, 201, "{png}");
    let (_, svg) = c.upload("a.svg", b"<svg onload=\"alert(1)\"/>").await;
    let (_, html) = c
        .upload("a.png", b"<!doctype html><script>1</script>")
        .await;
    let (_, pdf) = c.upload("a.pdf", b"%PDF-1.7").await;
    let id = |v: &Value| v["id"].as_str().unwrap().to_string();
    let at = |v: &Value| format!("/api/files/{}", id(v));
    for (f, kind, how) in [
        (&png, "image/png", "inline"),
        (&pdf, "application/pdf", "inline"),
        (&svg, "application/octet-stream", "attachment"),
        (&html, "application/octet-stream", "attachment"),
    ] {
        let res = c.send("GET", &at(f), "", vec![]).await;
        assert_eq!(res.status(), 200);
        let h = res.headers();
        assert_eq!(h[header::CONTENT_TYPE], kind);
        assert_eq!(h["x-content-type-options"], "nosniff");
        assert_eq!(h["content-security-policy"], "sandbox");
        assert!(h["content-disposition"].to_str().unwrap().starts_with(how));
    }
    let res = c.send("GET", &at(&png), "", vec![]).await;
    let named = res.headers()["content-disposition"].to_str().unwrap();
    assert!(
        named.ends_with("''%EC%98%81%EC%88%98%EC%A6%9D%20%221%22.txt"),
        "{named}"
    );
    assert_eq!(bytes_of(res).await, PNG);
    assert_eq!(
        std::fs::read(dir.join("files").join(id(&png))).unwrap(),
        PNG
    );
    let max = 20 * 1024 * 1024;
    assert_eq!(c.upload("a", &vec![0; max]).await.0, 201);
    assert_eq!(c.upload("a", &vec![0; max + 1]).await.0, 413);
    for path in ["/api/files/..%2fdonote.db", "/api/files/donote.db"] {
        assert_eq!(c.send("GET", path, "", vec![]).await.status(), 404);
    }

    // 커밋하지 않은 편집이 가리키는 파일도 쓰는 파일이다
    let put = json!([
        { "op": "insert", "after": null, "block": { "id": "b_f1", "t": "file", "file": id(&png), "as": "thumb", "w": 320 } },
        { "op": "insert", "after": null, "block": { "id": "b_f2", "t": "text", "c": ["붙임 ", { "file": id(&pdf) }] } },
    ]);
    c.ok("p_box", put).await;
    assert_eq!(c.page("p_box").await["files"][id(&pdf)]["name"], "a.pdf");
    let unused = c.get("/api/files/unused").await;
    let list: Vec<&str> = unused["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["id"].as_str().unwrap())
        .collect();
    assert!(list.len() == 3 && list.contains(&id(&svg).as_str()));
    assert_eq!(c.delete(&at(&png)).await.0, 409);
    assert_eq!(c.delete(&at(&svg)).await.0, 200);
    assert_eq!(c.delete(&at(&svg)).await.0, 404);
    assert!(!dir.join("files").join(id(&svg)).exists());
    // 블럭을 지우면 지울 수 있다
    let rev = c.rev("p_box", "b_f2").await;
    c.ok(
        "p_box",
        json!([{ "op": "remove", "id": "b_f2", "rev": rev }]),
    )
    .await;
    assert_eq!(c.delete(&at(&pdf)).await.0, 200);
    flush();

    // 빈 파일과 파일이 아닌 것은 받지 않는다
    let before = c.get("/api/files").await["files"].as_array().unwrap().len();
    let (status, v) = c.upload("빈 것.txt", b"").await;
    assert_eq!((status, &v["error"]), (400, &json!("file_empty")));
    let wrong =
        b"--XX\r\nContent-Disposition: form-data; name=\"file\"\r\n\r\nx\r\n--XX--\r\n".to_vec();
    let kind = "multipart/form-data; boundary=XX";
    let res = c.send("POST", "/api/files", kind, wrong).await;
    assert_eq!(res.status(), 400);
    // 다 오지 않은 본문
    let cut = b"--XX\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a\"\r\n\r\nhalf"
        .to_vec();
    let res = c.send("POST", "/api/files", kind, cut).await;
    assert!(res.status().is_client_error() || res.status().is_server_error());
    let (status, _) = c.post("/api/files", json!({ "file": "x" })).await;
    assert_eq!(status, 406);
    let all = c.get("/api/files").await;
    assert_eq!(all["files"].as_array().unwrap().len(), before);

    // 이미지의 크기를 알려 준다. 모르면 null
    let (_, sized) = c.upload("크기.gif", b"GIF89a\x10\0\x20\0").await;
    assert_eq!(
        (&sized["width"], &sized["height"]),
        (&json!(16), &json!(32))
    );
    assert_eq!(png["width"], Value::Null);
    let first = &c.get("/api/files").await["files"][0];
    assert_eq!((&first["id"], &first["width"]), (&sized["id"], &json!(16)));
    // 여는 종류도 받을 수 있다
    let res = c
        .send("GET", &format!("{}?save=1", at(&sized)), "", vec![])
        .await;
    let named = res.headers()["content-disposition"].to_str().unwrap();
    assert!(named.starts_with("attachment;"), "{named}");
    assert_eq!(res.headers()[header::CONTENT_TYPE], "image/gif");

    file_blocks(c, &id(&sized)).await;

    // 크기를 모르는 예전 이미지는 켤 때 잰다
    let clear = "UPDATE files SET width = NULL, height = NULL";
    donote_backend::core::db::exec(&donote_backend::core::db::conn(), clear).unwrap();
    donote_backend::files::measure_all().unwrap();
    let list = c.get("/api/files").await;
    let one = list["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["id"] == sized["id"]);
    assert_eq!(one.unwrap()["height"], 32);

    flush();

    // 형식이 깨진 문서가 가리키는 파일도 지우지 않고, 저장도 하지 않는다
    let clean = head();
    let bad = store::repo().dir().join("pages/p_bad.jsonl");
    std::fs::write(bad, format!("{{\"file\":\"{}\"", id(&html))).unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "x"]);
    assert_eq!(c.delete(&at(&html)).await.0, 409);
    let put = json!([{ "op": "insert", "after": null, "block": text("b_y", "x") }]);
    assert_eq!(c.ops("p_box", put).await.0, 422);
    git(&["reset", "-q", "--hard", &clean]);
    // 안 쓰는 파일은 안 쓰게 된 뒤 7일 동안 다시 쓰이지 않으면 지운다
    let (_, old) = c.upload("오래된 것.gif", b"GIF89a\x01\0\x01\0").await;
    let (_, back) = c.upload("다시 쓸 것.gif", b"GIF89a\x01\0\x01\0").await;
    let sweep = |now: &str| donote_backend::files::sweep(now).unwrap();
    sweep("2100-01-01 00:00:00");
    let block = json!({ "id": "b_back", "t": "file", "file": back["id"], "as": "file" });
    c.ok(
        "p_box",
        json!([{ "op": "insert", "after": null, "block": block }]),
    )
    .await;
    sweep("2100-01-07 23:59:59");
    assert!(dir.join("files").join(id(&old)).exists());
    sweep("2100-01-08 00:00:00");
    assert!(!dir.join("files").join(id(&old)).exists());
    assert_eq!(c.delete(&at(&old)).await.0, 404);
    // 다시 쓰이면 날을 새로 센다
    assert!(dir.join("files").join(id(&back)).exists());
    let rev = c.rev("p_box", "b_back").await;
    c.ok(
        "p_box",
        json!([{ "op": "remove", "id": "b_back", "rev": rev }]),
    )
    .await;
    sweep("2100-01-09 00:00:00");
    sweep("2100-01-15 00:00:00");
    assert!(dir.join("files").join(id(&back)).exists());
    sweep("2100-01-16 00:00:00");
    assert!(!dir.join("files").join(id(&back)).exists());
    // 살피는 사이에 다시 넣었다가 빼도 날을 새로 센다
    let (_, quick) = c.upload("잠깐 쓴 것.gif", b"GIF89a\x01\0\x01\0").await;
    sweep("2100-02-01 00:00:00");
    let block = json!({ "id": "b_quick", "t": "file", "file": quick["id"], "as": "file" });
    c.ok(
        "p_box",
        json!([{ "op": "insert", "after": null, "block": block }]),
    )
    .await;
    let rev = c.rev("p_box", "b_quick").await;
    c.ok(
        "p_box",
        json!([{ "op": "remove", "id": "b_quick", "rev": rev }]),
    )
    .await;
    sweep("2100-02-08 00:00:00");
    assert!(dir.join("files").join(id(&quick)).exists());
    sweep("2100-02-15 00:00:00");
    assert!(!dir.join("files").join(id(&quick)).exists());
    // 쓰는 파일은 그대로 둔다
    assert!(dir.join("files").join(id(&png)).exists());
}

/// 여러 기기가 같은 파일 블럭을 고치거나 그사이 페이지와 파일이 사라진 경우
async fn file_blocks(c: &Client, file: &str) {
    let thumb = |w: i64| json!({ "id": "b_th", "t": "file", "file": file, "as": "thumb", "w": w });
    let put = json!([{ "op": "insert", "after": null, "block": thumb(300) }]);
    c.ok("p_box", put.clone()).await;
    // 같은 것이 다시 와도 한 번만 들어간다
    c.ok("p_box", put).await;
    let rev = c.rev("p_box", "b_th").await;
    let set = |rev: &Value, block: Value| json!([{ "op": "set", "rev": rev, "block": block }]);
    c.ok("p_box", set(&rev, thumb(480))).await;
    // 낡은 rev 로 고치면 지금 내용을 준다
    let plain = json!({ "id": "b_th", "t": "file", "file": file, "as": "file" });
    let (status, v) = c.ops("p_box", set(&rev, plain.clone())).await;
    assert_eq!((status, &v["error"]), (409, &json!("changed")));
    assert_eq!(v["blocks"]["b_th"]["w"], 480);
    // 같은 값이면 낡은 rev 라도 된다
    c.ok("p_box", set(&rev, thumb(480))).await;
    let (status, _) = c
        .ops(
            "p_box",
            json!([{ "op": "remove", "id": "b_th", "rev": rev }]),
        )
        .await;
    assert_eq!(status, 409);
    let now = c.rev("p_box", "b_th").await;
    c.ok("p_box", set(&now, plain)).await;
    assert_eq!(c.block("p_box", "b_th").await.get("w"), None);
    let now = c.rev("p_box", "b_th").await;
    for bad in [
        json!({ "id": "b_th", "t": "file", "file": file, "as": "file", "w": 300 }),
        thumb(47),
        thumb(4001),
        json!({ "id": "b_th", "t": "file", "file": file, "as": "thumb", "w": 300.5 }),
        json!({ "id": "b_th", "t": "file", "file": file, "as": "big" }),
        json!({ "id": "b_th", "t": "file", "file": "../x", "as": "file" }),
        json!({ "id": "b_th", "t": "upload", "up": "u_1" }),
        json!({ "id": "b_th", "t": "text", "c": [{ "up": "u_1" }] }),
    ] {
        assert_eq!(c.ops("p_box", set(&now, bad.clone())).await.0, 400, "{bad}");
    }

    // 없는 파일을 가리키면 어느 파일인지 알려 주고 아무것도 저장하지 않는다
    let mixed = json!([
        { "op": "insert", "after": null, "block": text("b_mix", "글") },
        { "op": "insert", "after": null, "block": { "id": "b_no", "t": "file", "file": "gone1", "as": "file" } },
        { "op": "insert", "after": null, "block": { "id": "b_no2", "t": "text", "c": [{ "file": "gone2" }] } },
    ]);
    let (status, v) = c.ops("p_box", mixed).await;
    assert_eq!((status, &v["error"]), (422, &json!("missing_files")));
    assert_eq!(v["files"], json!(["gone1", "gone2"]));
    assert!(!c.order("p_box").await.contains(&"b_mix".to_string()));

    // 올리는 동안 페이지가 지워지면 파일은 안 쓰는 파일로 남는다
    let new = json!({ "id": "p_away", "title": "곧 지울 페이지" });
    assert_eq!(c.post("/api/pages", new).await.0, 201);
    let (_, up) = c.upload("늦은 것.gif", b"GIF89a\x01\0\x01\0").await;
    assert_eq!(c.delete("/api/pages/p_away").await.0, 200);
    let block = json!({ "id": "b_late", "t": "file", "file": up["id"], "as": "thumb" });
    let put = json!([{ "op": "insert", "after": null, "block": block }]);
    assert_eq!(c.ops("p_away", put).await.0, 404);
    let unused = c.get("/api/files/unused").await;
    assert_eq!(unused["files"][0]["id"], up["id"]);

    // 올린 뒤 저장하기 전에 파일이 지워졌다
    let at = format!("/api/files/{}", up["id"].as_str().unwrap());
    assert_eq!(c.delete(&at).await.0, 200);
    let block = json!({ "id": "b_late", "t": "file", "file": up["id"], "as": "thumb" });
    let put = json!([{ "op": "insert", "after": null, "block": block }]);
    let (status, v) = c.ops("p_box", put).await;
    assert_eq!((status, &v["files"]), (422, &json!([up["id"]])));
}

fn header_of<'a>(res: &'a Response<Body>, k: &str) -> &'a str {
    res.headers()
        .get(k)
        .map(|v| v.to_str().unwrap())
        .unwrap_or("")
}

/// 파일은 나눠 읽어 보내고, 구간 하나만 206 으로 준다
async fn ranges(c: &Client) {
    let data: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
    let n = data.len();
    let (status, v) = c.upload("큰.bin", &data).await;
    assert_eq!(status, 201, "{v}");
    let at = format!("/api/files/{}", v["id"].as_str().unwrap());

    let res = c.with("GET", &at, &[]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(header_of(&res, "content-length"), n.to_string());
    assert_eq!(header_of(&res, "accept-ranges"), "bytes");
    let etag = header_of(&res, "etag").to_string();
    assert_eq!(bytes_of(res).await, data);

    let last = n - 1;
    for (range, start, end) in [
        ("bytes=0-99".to_string(), 0, 99),
        ("bytes=100000-200000".to_string(), 100_000, 200_000),
        ("bytes=-500".to_string(), n - 500, last),
        (format!("bytes={}-", n - 10), n - 10, last),
        (format!("bytes={}-{}", n - 5, n + 100), n - 5, last),
    ] {
        let res = c.with("GET", &at, &[("range", &range)]).await;
        assert_eq!(res.status(), 206, "{range}");
        assert_eq!(
            header_of(&res, "content-range"),
            format!("bytes {start}-{end}/{n}"),
            "{range}"
        );
        assert_eq!(
            header_of(&res, "content-length"),
            (end - start + 1).to_string()
        );
        assert_eq!(bytes_of(res).await, &data[start..=end], "{range}");
    }
    for range in [format!("bytes={n}-"), "bytes=5-3".into(), "bytes=-0".into()] {
        let res = c.with("GET", &at, &[("range", &range)]).await;
        assert_eq!(res.status(), 416, "{range}");
        assert_eq!(header_of(&res, "content-range"), format!("bytes */{n}"));
    }
    // 여러 구간은 전체를 준다
    let res = c.with("GET", &at, &[("range", "bytes=0-1,5-6")]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(header_of(&res, "content-range"), "");
    assert_eq!(bytes_of(res).await, data);

    let res = c.with("HEAD", &at, &[]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(header_of(&res, "content-length"), n.to_string());
    assert_eq!(
        header_of(&res, "content-disposition"),
        "attachment; filename*=UTF-8''%ED%81%B0.bin"
    );
    assert!(bytes_of(res).await.is_empty());
    let res = c.with("HEAD", &at, &[("range", "bytes=10-19")]).await;
    assert_eq!(res.status(), 206);
    assert_eq!(header_of(&res, "content-length"), "10");
    assert_eq!(header_of(&res, "content-range"), format!("bytes 10-19/{n}"));
    assert!(bytes_of(res).await.is_empty());

    let res = c.with("GET", &at, &[("if-none-match", &etag)]).await;
    assert_eq!(res.status(), 304);
    assert!(bytes_of(res).await.is_empty());
}

async fn shares(c: &Client) {
    let new = json!({ "id": "p_sh", "title": "나눔", "icon": "house" });
    assert_eq!(c.post("/api/pages", new).await.0, 201);
    let (_, shown) = c.upload("보임.png", PNG).await;
    let (_, other) = c.upload("숨김.png", PNG).await;
    let shown = shown["id"].as_str().unwrap().to_string();
    let other = other["id"].as_str().unwrap().to_string();
    let put = json!([
        { "op": "insert", "after": null, "block": { "id": "b_s1", "t": "text", "c": ["부름 ", { "user": 1 }, " ", { "page": "p_house" }] } },
        { "op": "insert", "after": "b_s1", "block": { "id": "b_s2", "t": "file", "file": shown, "as": "thumb" } },
        { "op": "insert", "after": "b_s2", "block": { "id": "b_s3", "t": "page", "page": "p_shk" }, "page": { "title": "안쪽" } },
    ]);
    c.ok("p_sh", put).await;
    let inner = json!([{ "op": "insert", "after": null, "block": text("b_k1", "안쪽 글") }]);
    c.ok("p_shk", inner).await;
    let hide = json!([{ "op": "insert", "after": null, "block": { "id": "b_o1", "t": "file", "file": other, "as": "file" } }]);
    c.ok("p_house", hide).await;

    assert_eq!(c.get("/api/pages/p_sh/share").await["token"], Value::Null);
    let (status, v) = c.post("/api/pages/p_sh/share", json!({ "on": true })).await;
    assert_eq!(status, 200);
    let token = v["token"].as_str().unwrap().to_string();
    assert_eq!(token.len(), 32);
    assert_eq!(c.get("/api/pages/p_sh/share").await["token"], token);
    assert_eq!(
        c.post("/api/pages/p_none/share", json!({ "on": true }))
            .await
            .0,
        404
    );
    assert_eq!(
        c.post("/api/pages/p_sh/share", json!({ "on": 1 })).await.0,
        400
    );

    // 로그인하지 않은 사람
    let out = Client {
        app: c.app.clone(),
        cookie: String::new(),
    };
    let at = format!("/api/share/{token}");
    let res = out.send("GET", &at, "", vec![]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["cache-control"], "no-store");
    let v = json_of(res).await;
    assert_eq!(v["title"], "나눔");
    let mut keys: Vec<&String> = v.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(
        keys,
        [
            "blocks", "files", "icon", "pages", "tables", "title", "users"
        ]
    );
    assert_eq!(v["blocks"][0]["c"][0], "부름 ");
    assert_eq!(v["blocks"][0].get("rev"), None);
    assert_eq!(v["users"]["1"], "tester");
    assert_eq!(v["pages"]["p_shk"]["title"], "안쪽");
    assert_eq!(v["pages"]["p_house"]["title"], "집");
    assert_eq!(v["pages"]["p_house"].as_object().unwrap().len(), 3);
    assert!(v["files"][&shown].is_object());
    assert!(!v.to_string().contains("안쪽 글"));

    // 그 페이지가 가리키는 파일만
    let file = |id: &str| format!("/api/share/{token}/files/{id}");
    let res = out.send("GET", &file(&shown), "", vec![]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(res.headers()["content-type"], "image/png");
    assert_eq!(header_of(&res, "content-security-policy"), "sandbox");
    assert_eq!(header_of(&res, "content-length"), PNG.len().to_string());
    assert_eq!(bytes_of(res).await, PNG);
    let res = out
        .with("GET", &file(&shown), &[("range", "bytes=1-3")])
        .await;
    assert_eq!(res.status(), 206);
    assert_eq!(header_of(&res, "x-robots-tag"), "noindex");
    assert_eq!(
        header_of(&res, "content-range"),
        format!("bytes 1-3/{}", PNG.len())
    );
    assert_eq!(bytes_of(res).await, &PNG[1..=3]);
    let res = out.with("HEAD", &file(&shown), &[]).await;
    assert_eq!(res.status(), 200);
    assert_eq!(header_of(&res, "content-length"), PNG.len().to_string());
    assert!(bytes_of(res).await.is_empty());
    let res = out.with("HEAD", &file(&other), &[]).await;
    assert_eq!(res.status(), 404);
    for path in [
        file(&other),
        file("../donote.db"),
        format!("/api/files/{shown}"),
        "/api/pages/p_sh".into(),
        "/api/pages/p_shk".into(),
        "/api/pages/p_sh/share".into(),
    ] {
        let res = out.send("GET", &path, "", vec![]).await;
        assert!([401, 404].contains(&res.status().as_u16()), "{path}");
    }
    for (method, path) in [
        ("POST", at.clone()),
        ("DELETE", at.clone()),
        ("POST", "/api/pages/p_sh/share".into()),
        ("POST", "/api/pages/p_sh/ops".into()),
    ] {
        let res = out
            .send(method, &path, "application/json", b"{}".to_vec())
            .await;
        assert!(!res.status().is_success(), "{method} {path}");
    }

    // 블럭에서 빠진 파일은 더 받을 수 없다
    let rev = c.rev("p_sh", "b_s2").await;
    c.ok(
        "p_sh",
        json!([{ "op": "remove", "id": "b_s2", "rev": rev }]),
    )
    .await;
    let res = out.send("GET", &file(&shown), "", vec![]).await;
    assert_eq!(res.status(), 404);

    deep_shares(c, &out, &token, &other).await;

    // 다시 켜면 새 주소이고 전 주소는 없는 주소와 같다
    let unknown = out
        .send("GET", &format!("/api/share/{}", "a".repeat(32)), "", vec![])
        .await;
    let unknown = (unknown.status(), bytes_of(unknown).await);
    let (_, v) = c.post("/api/pages/p_sh/share", json!({ "on": true })).await;
    let again = v["token"].as_str().unwrap().to_string();
    assert_ne!(again, token);
    let res = out.send("GET", &at, "", vec![]).await;
    assert_eq!((res.status(), bytes_of(res).await), unknown);
    let (status, v) = c
        .post("/api/pages/p_sh/share", json!({ "on": false }))
        .await;
    assert_eq!((status, &v["token"]), (200, &Value::Null));
    let res = out
        .send("GET", &format!("/api/share/{again}"), "", vec![])
        .await;
    assert_eq!(res.status(), 404);

    // 지운 페이지의 주소는 열리지 않는다
    let (_, v) = c.post("/api/pages/p_sh/share", json!({ "on": true })).await;
    let last = format!("/api/share/{}", v["token"].as_str().unwrap());
    assert_eq!(c.delete("/api/pages/p_sh").await.0, 200);
    assert_eq!(out.send("GET", &last, "", vec![]).await.status(), 404);
    flush();
}

/// p_sh 아래 p_shk, 그 아래 p_shg. p_house 는 트리 밖에서 p_sh 와 p_shk 가 참조하고,
/// p_house 아래 p_shh 와 p_house 가 참조하는 p_shf 는 열리지 않는다
async fn deep_shares(c: &Client, out: &Client, token: &str, other: &str) {
    let grand = json!({ "id": "p_shg", "title": "손주", "parent": "p_shk" });
    assert_eq!(c.post("/api/pages", grand).await.0, 201);
    let (_, inner) = c.upload("안.png", PNG).await;
    let inner = inner["id"].as_str().unwrap().to_string();
    let put = json!([{ "op": "insert", "after": null, "block": { "id": "b_g1", "t": "file", "file": inner, "as": "thumb" } }]);
    c.ok("p_shg", put).await;
    let refer = json!([{ "op": "insert", "after": null, "block": { "id": "b_k2", "t": "pageref", "page": "p_house" } }]);
    c.ok("p_shk", refer).await;
    let far = json!({ "id": "p_shf", "title": "먼곳" });
    assert_eq!(c.post("/api/pages", far).await.0, 201);
    let held = json!({ "id": "p_shh", "title": "집안", "parent": "p_house" });
    assert_eq!(c.post("/api/pages", held).await.0, 201);
    let refer = json!([{ "op": "insert", "after": null, "block": { "id": "b_o2", "t": "pageref", "page": "p_shf" } }]);
    c.ok("p_house", refer).await;

    let get = |path: String| async move {
        let res = out.send("GET", &path, "", vec![]).await;
        let status = res.status().as_u16();
        (
            status,
            if status == 200 {
                json_of(res).await
            } else {
                Value::Null
            },
        )
    };
    let sub = |id: &str| format!("/api/share/{token}/pages/{id}");
    let sub_file = |id: &str, f: &str| format!("/api/share/{token}/pages/{id}/files/{f}");

    // 꺼져 있으면 하위 페이지는 없는 주소와 같다
    assert_eq!(get(sub("p_shk")).await.0, 404);
    assert_eq!(c.get("/api/pages/p_sh/share").await["deep"], false);
    let root = get(format!("/api/share/{token}")).await.1;
    assert_eq!(root.get("path"), None);
    assert_eq!(root["pages"]["p_house"]["title"], "집");

    for bad in [
        json!({}),
        json!({ "deep": 1 }),
        json!({ "on": true, "deep": "x" }),
    ] {
        assert_eq!(c.post("/api/pages/p_sh/share", bad).await.0, 400);
    }
    let (status, v) = c
        .post("/api/pages/p_sh/share", json!({ "deep": true }))
        .await;
    assert_eq!(status, 200);
    assert_eq!(
        (v["token"].as_str(), &v["deep"]),
        (Some(token), &json!(true))
    );
    assert_eq!(c.get("/api/pages/p_sh/share").await["deep"], true);

    let root = get(format!("/api/share/{token}")).await.1;
    assert_eq!(root["path"], json!([]));
    assert_eq!(root["pages"]["p_shk"]["open"], true);
    assert_eq!(root["pages"]["p_house"]["open"], true);

    let (status, k) = get(sub("p_shk")).await;
    assert_eq!(status, 200);
    assert_eq!(k["title"], "안쪽");
    assert_eq!(
        k["path"],
        json!([{ "id": "p_sh", "title": "나눔", "icon": "house" }])
    );
    assert_eq!(k["pages"]["p_shg"]["open"], true);
    assert_eq!(k["pages"]["p_house"]["open"], true);
    assert_eq!(k["blocks"][0]["page"], "p_house");
    let (status, g) = get(sub("p_shg")).await;
    assert_eq!(status, 200);
    let crumbs: Vec<&str> = g["path"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap())
        .collect();
    assert_eq!(crumbs, ["p_sh", "p_shk"]);
    assert_eq!(get(sub("p_sh")).await.0, 200);

    // 참조한 페이지는 열리고, 그 페이지의 하위 페이지와 참조는 열리지 않는다
    let (status, h) = get(sub("p_house")).await;
    assert_eq!(status, 200);
    assert_eq!(h["title"], "집");
    assert_eq!(
        h["path"],
        json!([{ "id": "p_sh", "title": "나눔", "icon": "house" }])
    );
    assert_eq!(h["pages"].get("p_shf"), None);
    assert_eq!(h["pages"].get("p_shh"), None);
    assert!(!h.to_string().contains("먼곳"));
    assert_eq!(get(sub_file("p_house", other)).await.0, 200);
    for id in ["p_shf", "p_shh", "p_none", "../p_house", ""] {
        assert_eq!(get(sub(id)).await.0, 404, "{id}");
    }

    // 파일은 그것을 가리키는 페이지로만
    assert_eq!(get(sub_file("p_shg", &inner)).await.0, 200);
    for (page, f) in [("p_shk", inner.as_str()), ("p_shk", other)] {
        assert_eq!(get(sub_file(page, f)).await.0, 404, "{page}");
    }
    assert_eq!(
        get(format!("/api/share/{token}/files/{inner}")).await.0,
        404
    );

    // 트리 밖으로 옮기면 그때부터 열리지 않는다
    let place = |body: Value| c.post("/api/pages/p_shk/place", body);
    assert_eq!(place(json!({ "parent": null })).await.0, 200);
    assert_eq!(get(sub("p_shk")).await.0, 404);
    assert_eq!(get(sub("p_shg")).await.0, 404);
    assert_eq!(get(sub_file("p_shg", &inner)).await.0, 404);
    assert_eq!(place(json!({ "parent": "p_sh" })).await.0, 200);
    assert_eq!(get(sub("p_shg")).await.0, 200);

    // 다시 끄면 하위 페이지는 닫힌다
    let (_, v) = c
        .post("/api/pages/p_sh/share", json!({ "deep": false }))
        .await;
    assert_eq!(
        (v["token"].as_str(), &v["deep"]),
        (Some(token), &json!(false))
    );
    assert_eq!(get(sub("p_shk")).await.0, 404);
    assert_eq!(get(sub("p_house")).await.0, 404);
}

async fn broken(c: &Client) {
    // 문서가 아닌 파일이 섞여 있으면 쓰지 않고, 그 파일을 지우지도 않는다
    std::fs::write(store::repo().dir().join("글.md"), "# 글\n").unwrap();
    git(&["add", "-A"]);
    git(&["commit", "-qm", "x"]);
    let before = head();
    let put = json!([{ "op": "insert", "after": null, "block": text("b_z", "x") }]);
    let (status, v) = c.ops("p_box", put).await;
    assert_eq!((status, &v["error"]), (503, &json!("locked")));
    let new = json!({ "title": "새" });
    assert_eq!(c.post("/api/pages", new).await.0, 503);
    assert_eq!(c.post("/api/pages/p_box/leave", json!({})).await.0, 200);
    assert_eq!(head(), before);
    assert!(store::repo().dir().join("글.md").exists());
}
