//! 실제 포트로 두 기기가 함께 고치는 것을 본다
use std::time::{Duration, Instant};

use donote_backend::core::{db, password};
use donote_backend::docs::check::Docs;
use donote_backend::docs::notice::Notice;
use donote_backend::docs::repo::Author;
use donote_backend::{bootstrap, params, server, socket, store};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::{Error, Message};
use tokio_tungstenite::{WebSocketStream, client_async};

const WAIT: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_millis(300);

type Ws = WebSocketStream<TcpStream>;

struct Device {
    port: u16,
    cookie: String,
    tab: &'static str,
}

async fn http(port: u16, method: &str, path: &str, headers: &str, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let text = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n{body}",
        body.len()
    );
    s.write_all(text.as_bytes()).await.unwrap();
    let mut out = vec![];
    timeout(WAIT, s.read_to_end(&mut out))
        .await
        .unwrap()
        .unwrap();
    let out = String::from_utf8(out).unwrap();
    (out.split(' ').nth(1).unwrap().parse().unwrap(), out)
}

impl Device {
    async fn login(port: u16, name: &str, tab: &'static str) -> Device {
        let body = json!({ "username": name, "password": "secret-pw" }).to_string();
        let kind = "Content-Type: application/json\r\n";
        let (status, text) = http(port, "POST", "/api/auth/login", kind, &body).await;
        assert_eq!(status, 200);
        let line = text
            .lines()
            .find(|l| l.to_lowercase().starts_with("set-cookie"));
        let cookie = line.unwrap().split_once(": ").unwrap().1;
        Device {
            port,
            cookie: cookie.split(';').next().unwrap().to_string(),
            tab,
        }
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut headers = format!("Cookie: {}\r\nX-Tab: {}\r\n", self.cookie, self.tab);
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        if !body.is_empty() {
            headers += "Content-Type: application/json\r\n";
        }
        let (status, text) = http(self.port, method, path, &headers, &body).await;
        let body = text.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    async fn ops(&self, page: &str, ops: Value) -> (u16, Value) {
        let path = format!("/api/pages/{page}/ops");
        self.call("POST", &path, Some(json!({ "ops": ops }))).await
    }

    async fn ok(&self, page: &str, ops: Value) {
        let (status, v) = self.ops(page, ops).await;
        assert_eq!(status, 200, "{v}");
    }

    async fn page(&self, id: &str) -> Value {
        self.call("GET", &format!("/api/pages/{id}"), None).await.1
    }

    async fn block(&self, page: &str, id: &str) -> Value {
        let p = self.page(page).await;
        let list = p["blocks"].as_array().unwrap();
        let found = list.iter().find(|b| b["id"] == id);
        found.cloned().unwrap_or(Value::Null)
    }

    async fn rev(&self, page: &str, id: &str) -> Value {
        self.block(page, id).await["rev"].clone()
    }

    async fn open(&self) -> Ws {
        let origin = format!("http://127.0.0.1:{}", self.port);
        let headers = [("cookie", self.cookie.as_str()), ("origin", &origin)];
        let mut ws = connect(self.port, self.tab, &headers).await.unwrap();
        assert_eq!(text_of(&mut ws).await, "{}");
        ws
    }
}

/// 이어지지 않으면 상태 코드
async fn connect(port: u16, tab: &str, headers: &[(&str, &str)]) -> Result<Ws, u16> {
    let url = format!("ws://127.0.0.1:{port}/api/socket?tab={tab}");
    let mut req = url.into_client_request().unwrap();
    for (k, v) in headers {
        let name = k
            .parse::<tokio_tungstenite::tungstenite::http::HeaderName>()
            .unwrap();
        req.headers_mut().append(name, v.parse().unwrap());
    }
    let stream = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    match timeout(WAIT, client_async(req, stream)).await.unwrap() {
        Ok((ws, _)) => Ok(ws),
        Err(Error::Http(res)) => Err(res.status().as_u16()),
        Err(e) => panic!("{e}"),
    }
}

async fn next(ws: &mut Ws) -> Option<Message> {
    let got = timeout(WAIT, ws.next()).await.expect("기다리다 끝남");
    if let Some(Err(e)) = &got {
        eprintln!("{e}");
    }
    got.and_then(Result::ok)
}

async fn text_of(ws: &mut Ws) -> String {
    loop {
        match next(ws).await {
            Some(Message::Text(t)) => return t.to_string(),
            Some(Message::Ping(_)) => {}
            other => panic!("{other:?}"),
        }
    }
}

/// 다음 알림. 이어져 있다는 글은 건너뛴다
async fn notice(ws: &mut Ws) -> Value {
    loop {
        let t = text_of(ws).await;
        if t != "{}" {
            return serde_json::from_str(&t).unwrap();
        }
    }
}

async fn quiet(ws: &mut Ws) {
    silent(ws, QUIET).await;
}

/// 이만큼 알림이 없다
async fn silent(ws: &mut Ws, time: Duration) {
    let until = Instant::now() + time;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        match timeout(left, ws.next()).await {
            Err(_) => return,
            Ok(Some(Ok(Message::Ping(_)))) => {}
            Ok(Some(Ok(Message::Text(t)))) if t.as_str() == "{}" => {}
            Ok(other) => panic!("{other:?}"),
        }
    }
}

/// 끊길 때의 값
async fn closed(ws: &mut Ws) -> u16 {
    loop {
        match next(ws).await {
            Some(Message::Close(Some(f))) => return f.code.into(),
            Some(Message::Text(_) | Message::Ping(_)) => {}
            other => panic!("{other:?}"),
        }
    }
}

fn text(id: &str, s: &str) -> Value {
    json!({ "id": id, "t": "text", "c": [s] })
}

fn ids(v: &Value) -> Vec<&str> {
    let mut out: Vec<&str> = v["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    out.sort();
    out
}

const TABLE: &str = "{\"v\":1,\"cols\":[{\"id\":\"c_1\",\"t\":\"content\",\"name\":\"내용\"},{\"id\":\"c_2\",\"t\":\"money\",\"name\":\"금액\"}]}
{\"id\":\"r_1\",\"c_1\":[\"가위\"]}
{\"id\":\"r_2\",\"c_2\":1}
";
const PAGE: &str = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n";

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn devices_edit_together() {
    let dir = std::env::temp_dir().join(format!("donote-socket-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("COMMIT_SECONDS", "3600");
        std::env::set_var("SOCKET_SECONDS", "3");
    }
    let app = bootstrap::app().await.unwrap();
    let blocks: String = (1..=4)
        .map(|i| format!("{{\"id\":\"b_{i}\",\"t\":\"text\",\"c\":[\"{i}\"]}}\n"))
        .collect();
    let docs = Docs::from([
        ("/pages/p_a.jsonl".into(), format!("{PAGE}{blocks}")),
        (
            "/pages/p_b.jsonl".into(),
            format!(
                "{PAGE}{{\"id\":\"b_t\",\"t\":\"table\",\"view\":\"table\",\"table\":\"t_1\"}}\n"
            ),
        ),
        ("/tables/t_1.jsonl".into(), TABLE.into()),
    ]);
    store::repo()
        .commit(None, &docs, Author::Manual, "처음")
        .unwrap();
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES ('other', ?, 'other')",
        params![password::hash_sync("secret-pw")],
    )
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let (stop, stopped) = oneshot::channel::<()>();
    let serving = tokio::spawn(server::serve_on(listener, app, async {
        let _ = stopped.await;
    }));

    refused(port).await;
    let a = Device::login(port, "tester", "aaaa").await;
    let b = Device::login(port, "other", "bbbb").await;
    notices(&a, &b).await;
    blocks_at_once(&a, &b).await;
    tables_at_once(&a, &b).await;
    gone_and_sent(&a, &b).await;
    sessions(port).await;
    stuck(&a, &b).await;
    renamed(&a, &b).await;
    pensieve(&a, &b).await;

    // 끝낼 때 열린 소켓을 닫고 바로 끝난다
    let (mut x, mut y) = (a.open().await, b.open().await);
    let _hung = a.open().await;
    let start = Instant::now();
    stop.send(()).unwrap();
    assert_eq!((closed(&mut x).await, closed(&mut y).await), (1001, 1001));
    timeout(WAIT, serving).await.unwrap().unwrap().unwrap();
    assert!(
        start.elapsed() < Duration::from_secs(4),
        "{:?}",
        start.elapsed()
    );
    assert!(TcpStream::connect(("127.0.0.1", port)).await.is_err());
    let _ = std::fs::remove_dir_all(&dir);
}

/// 외부 AI 가 기억을 쓰면 그 계정의 화면에만 알린다
async fn pensieve(a: &Device, b: &Device) {
    let (status, v) = a
        .call(
            "POST",
            "/api/mcp/keys",
            Some(json!({ "name": "키", "scopes": ["pensieve:write"] })),
        )
        .await;
    assert_eq!(status, 200, "{v}");
    let key = v["secret"].as_str().unwrap().to_string();
    let (mut mine, mut theirs) = (a.open().await, b.open().await);
    let msg = json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": {
            "name": "pensieve_write",
            "arguments": { "kind": "case", "subtype": "fix", "title": "소켓", "areas": ["dev"], "keys": ["소켓", "socket", "시험"], "sources": [{ "kind": "conversation" }], "basis": "user", "body": [{ "t": "text", "c": ["글"] }] },
            "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientCapabilities": {}
            }
        }
    })
    .to_string();
    let headers = format!("Authorization: Bearer {key}\r\nContent-Type: application/json\r\n");
    let (status, text) = http(a.port, "POST", "/api/mcp", &headers, &msg).await;
    assert_eq!(status, 200, "{text}");
    let body: Value = serde_json::from_str(text.split_once("\r\n\r\n").unwrap().1).unwrap();
    let id = body["result"]["structuredContent"]["id"].clone();
    assert!(id.is_string(), "{body}");
    assert_eq!(notice(&mut mine).await, json!({ "pensieve": [id] }));
    quiet(&mut theirs).await;
}

async fn refused(port: u16) {
    let a = Device::login(port, "tester", "aaaa").await;
    let here = format!("http://127.0.0.1:{port}");
    let cookie = ("cookie", a.cookie.as_str());

    assert_eq!(
        connect(port, "t", &[("origin", &here)]).await.err(),
        Some(401)
    );
    let forged = ("cookie", "sessionId=abc.def");
    let got = connect(port, "t", &[("origin", &here), forged]).await;
    assert_eq!(got.err(), Some(401));

    let others = [
        "http://evil.example".to_string(),
        format!("http://127.0.0.1:{}", port - 1),
        "http://127.0.0.1".into(),
        format!("http://localhost:{port}"),
        format!("https://127.0.0.1:{port}"),
        format!("http://127.0.0.1:{port}.evil.example"),
        "null".into(),
        String::new(),
    ];
    for o in &others {
        let got = connect(port, "t", &[("origin", o), cookie]).await;
        assert_eq!(got.err(), Some(403), "{o}");
    }
    assert_eq!(connect(port, "t", &[cookie]).await.err(), Some(403));
    let two = [("origin", here.as_str()), ("origin", &here), cookie];
    assert_eq!(connect(port, "t", &two).await.err(), Some(403));

    // TLS 를 푸는 프록시 뒤
    let tls = ("x-forwarded-proto", "https");
    let secure = format!("https://127.0.0.1:{port}");
    let ok = connect(port, "t", &[("origin", &secure), tls, cookie]).await;
    assert!(ok.is_ok());
    let got = connect(port, "t", &[("origin", &here), tls, cookie]).await;
    assert_eq!(got.err(), Some(403));

    // 소켓이 아닌 요청
    let headers = format!("Cookie: {}\r\nOrigin: http://x\r\n", a.cookie);
    for (method, status) in [("GET", 400), ("POST", 404)] {
        let got = http(port, method, "/api/socket", &headers, "").await;
        assert_eq!(got.0, status, "{method}");
    }
}

async fn notices(a: &Device, b: &Device) {
    let (mut mine, mut theirs) = (a.open().await, b.open().await);

    // 바꾸기. 내용은 싣지 않고, 알림을 받았을 때는 이미 저장돼 있다
    let rev = a.rev("p_a", "b_1").await;
    let set = json!([{ "op": "set", "rev": rev, "block": text("b_1", "비밀 글") }]);
    a.ok("p_a", set.clone()).await;
    let raw = loop {
        let t = text_of(&mut theirs).await;
        if t != "{}" {
            break t;
        }
    };
    assert!(!raw.contains("비밀"));
    let v: Value = serde_json::from_str(&raw).unwrap();
    let page = b.page("p_a").await;
    assert_eq!(
        v,
        json!({ "page": "p_a", "blocks": ["b_1"], "rev": page["rev"] })
    );
    assert_eq!(page["blocks"][0]["c"], json!(["비밀 글"]));
    // 고친 탭과 바뀐 것이 없는 저장, 거부된 저장은 알리지 않는다
    a.ok("p_a", set).await;
    let bad = json!([{ "op": "set", "rev": "x", "block": text("b_1", "다름") }]);
    assert_eq!(a.ops("p_a", bad).await.0, 409);
    quiet(&mut mine).await;
    quiet(&mut theirs).await;

    // 넣기, 옮기기, 지우기
    let put = json!([{ "op": "insert", "after": "b_1", "block": text("b_n", "새 글") }]);
    a.ok("p_a", put).await;
    let v = notice(&mut theirs).await;
    assert_eq!((ids(&v), &v["tree"]), (vec!["b_n"], &Value::Null));
    a.ok("p_a", json!([{ "op": "move", "id": "b_n", "after": null }]))
        .await;
    assert_eq!(ids(&notice(&mut theirs).await), ["b_n"]);
    let rev = a.rev("p_a", "b_n").await;
    a.ok("p_a", json!([{ "op": "remove", "id": "b_n", "rev": rev }]))
        .await;
    assert_eq!(ids(&notice(&mut theirs).await), ["b_n"]);

    // 제목과 아이콘
    for (k, v) in [("title", "새 제목"), ("icon", "lamp")] {
        let head = b.page("p_a").await["head"].clone();
        a.ok("p_a", json!([{ "op": "head", "rev": head, k: v }]))
            .await;
        let n = notice(&mut theirs).await;
        assert_eq!(
            (&n["page"], ids(&n), &n["tree"]),
            (&json!("p_a"), vec![], &json!(true))
        );
        assert_eq!(b.page("p_a").await[k], v);
    }

    // 새 페이지, 하위 페이지, 페이지 지우기
    let new = json!({ "id": "p_c", "title": "새 페이지", "icon": null });
    assert_eq!(a.call("POST", "/api/pages", Some(new)).await.0, 201);
    let v = notice(&mut theirs).await;
    assert_eq!((&v["page"], &v["tree"]), (&json!("p_c"), &json!(true)));
    let child = json!({ "id": "b_c", "t": "page", "page": "p_d" });
    let op = json!([{ "op": "insert", "after": null, "block": child, "page": { "title": "안쪽", "icon": null } }]);
    a.ok("p_c", op).await;
    let (x, y) = (notice(&mut theirs).await, notice(&mut theirs).await);
    assert_eq!((&x["page"], ids(&x)), (&json!("p_c"), vec!["b_c"]));
    assert_eq!((&y["page"], &y["tree"]), (&json!("p_d"), &json!(true)));
    assert_eq!(a.call("DELETE", "/api/pages/p_c", None).await.0, 200);
    for id in ["p_c", "p_d"] {
        let v = notice(&mut theirs).await;
        assert_eq!(
            (&v["page"], &v["rev"], &v["tree"]),
            (&json!(id), &Value::Null, &json!(true))
        );
    }

    // 다른 페이지로 옮기면 두 페이지 모두
    a.ok("p_a", json!([{ "op": "send", "id": "b_4", "to": "p_b" }]))
        .await;
    for id in ["p_a", "p_b"] {
        let v = notice(&mut theirs).await;
        assert_eq!((&v["page"], ids(&v)), (&json!(id), vec!["b_4"]));
    }
    quiet(&mut mine).await;

    // 같은 세션의 다른 탭은 받는다
    let other = Device {
        port: a.port,
        cookie: a.cookie.clone(),
        tab: "cccc",
    };
    let mut tab = other.open().await;
    let rev = a.rev("p_a", "b_2").await;
    a.ok(
        "p_a",
        json!([{ "op": "set", "rev": rev, "block": text("b_2", "둘") }]),
    )
    .await;
    assert_eq!(ids(&notice(&mut tab).await), ["b_2"]);
    assert_eq!(ids(&notice(&mut theirs).await), ["b_2"]);
    quiet(&mut mine).await;
}

/// 같은 블럭은 늦은 쪽이 거부되고 다른 블럭은 모두 저장된다
async fn blocks_at_once(a: &Device, b: &Device) {
    let (mut x, mut y) = (a.open().await, b.open().await);
    let revs = (a.rev("p_a", "b_1").await, a.rev("p_a", "b_2").await);
    let set =
        |rev: &Value, id: &str, s: &str| json!([{ "op": "set", "rev": rev, "block": text(id, s) }]);
    let one = set(&revs.0, "b_1", "가 기기");
    let two = set(&revs.1, "b_2", "나 기기");
    let (p, q) = tokio::join!(a.ok("p_a", one), b.ok("p_a", two));
    assert_eq!((p, q), ((), ()));
    assert_eq!(ids(&notice(&mut x).await), ["b_2"]);
    assert_eq!(ids(&notice(&mut y).await), ["b_1"]);
    let page = a.page("p_a").await;
    assert_eq!(page["blocks"][0]["c"], json!(["가 기기"]));
    assert_eq!(page["blocks"][1]["c"], json!(["나 기기"]));

    let rev = a.rev("p_a", "b_3").await;
    let (one, two) = (set(&rev, "b_3", "하나"), set(&rev, "b_3", "둘"));
    let ((s1, v1), (s2, v2)) = tokio::join!(a.ops("p_a", one), b.ops("p_a", two));
    let mut both = [s1, s2];
    both.sort();
    assert_eq!(both, [200, 409]);
    let lost = if s1 == 409 { v1 } else { v2 };
    let now = a.block("p_a", "b_3").await;
    assert_eq!(lost["blocks"]["b_3"], now);
    // 저장된 하나만 알린다
    let (won, beaten) = if s1 == 200 {
        (&mut x, &mut y)
    } else {
        (&mut y, &mut x)
    };
    assert_eq!(ids(&notice(beaten).await), ["b_3"]);
    quiet(won).await;

    // 알림이 온 순서의 마지막이 저장된 것이다
    let last = async {
        for i in 0..20 {
            let rev = a.rev("p_a", "b_1").await;
            a.ok("p_a", set(&rev, "b_1", &format!("글 {i}"))).await;
        }
    };
    last.await;
    let mut v = Value::Null;
    for _ in 0..20 {
        v = notice(&mut y).await;
    }
    assert_eq!(v["rev"], b.page("p_a").await["rev"]);
}

/// 표의 변경은 그 표가 놓인 블럭으로 알린다. 같은 칸은 늦은 쪽이 거부되고 다른 칸은 모두 저장된다
async fn tables_at_once(a: &Device, b: &Device) {
    let (mut x, mut y) = (a.open().await, b.open().await);
    let cell = |row: &str, col: &str, t: &str, was: Value, value: Value| json!([{ "op": "cell", "table": "t_1", "row": row, "col": col, "t": t, "was": was, "value": value }]);
    let name = |s: &str| cell("r_1", "c_1", "content", json!(["가위"]), json!([s]));
    let cost = |n: i64| cell("r_1", "c_2", "money", json!(null), json!(n));

    // 내용은 싣지 않고, 알림을 받았을 때는 이미 저장돼 있다
    a.ok("p_b", name("비밀 가위")).await;
    let n = notice(&mut y).await;
    let page = b.page("p_b").await;
    assert_eq!(
        n,
        json!({ "page": "p_b", "blocks": ["b_t"], "rev": page["rev"] })
    );
    assert_eq!(
        page["tables"]["t_1"]["rows"][0]["c_1"],
        json!(["비밀 가위"])
    );
    quiet(&mut x).await;
    // 바뀐 것이 없거나 거부된 저장은 알리지 않는다
    a.ok("p_b", name("비밀 가위")).await;
    assert_eq!(a.ops("p_b", name("다름")).await.0, 409);
    quiet(&mut y).await;

    // 같은 행의 다른 칸
    let (p, q) = tokio::join!(
        a.ok(
            "p_b",
            cell(
                "r_1",
                "c_1",
                "content",
                json!(["비밀 가위"]),
                json!(["가위"])
            )
        ),
        b.ok("p_b", cost(10))
    );
    assert_eq!((p, q), ((), ()));
    notice(&mut x).await;
    notice(&mut y).await;
    let row = a.page("p_b").await["tables"]["t_1"]["rows"][0].clone();
    assert_eq!(row, json!({ "id": "r_1", "c_1": ["가위"], "c_2": 10 }));

    // 같은 칸
    let set = |n: i64| cell("r_2", "c_2", "money", json!(1), json!(n));
    let ((s1, v1), (s2, v2)) = tokio::join!(a.ops("p_b", set(2)), b.ops("p_b", set(3)));
    let mut both = [s1, s2];
    both.sort();
    assert_eq!(both, [200, 409]);
    let lost = if s1 == 409 { v1 } else { v2 };
    let now = a.page("p_b").await["tables"]["t_1"]["rows"][1]["c_2"].clone();
    assert_eq!((&lost["table"], &lost["now"]), (&json!("t_1"), &now));
    let (won, beaten) = if s1 == 200 {
        (&mut x, &mut y)
    } else {
        (&mut y, &mut x)
    };
    assert_eq!(ids(&notice(beaten).await), ["b_t"]);
    quiet(won).await;

    // 같은 이름의 열을 함께 만들면 하나만 된다
    let add = |id: &str| json!([{ "op": "col_insert", "table": "t_1", "after": null, "cells": {}, "col": { "id": id, "t": "datetime", "name": "일시" } }]);
    let ((s1, _), (s2, _)) = tokio::join!(a.ops("p_b", add("c_a")), b.ops("p_b", add("c_b")));
    let mut both = [s1, s2];
    both.sort();
    assert_eq!(both, [200, 409]);

    // 한쪽이 열을 지우는 동안 그 열의 칸을 고치면 먼저 온 쪽만 된다
    let t = a.page("p_b").await["tables"]["t_1"].clone();
    let col = t["cols"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "c_2");
    let gone = json!([{ "op": "col_remove", "table": "t_1", "id": "c_2", "was": col, "cells": { "r_1": 10, "r_2": now } }]);
    let more = cell("r_2", "c_2", "money", now.clone(), json!(50));
    let ((s1, _), (s2, _)) = tokio::join!(a.ops("p_b", gone), b.ops("p_b", more));
    let mut both = [s1, s2];
    both.sort();
    assert_eq!(both, [200, 409]);
}

/// 한쪽이 지우거나 옮긴 블럭을 고치면 거부하고 지금 모양을 알려 준다
async fn gone_and_sent(a: &Device, b: &Device) {
    let mut y = b.open().await;
    let rev = b.rev("p_a", "b_3").await;
    a.ok("p_a", json!([{ "op": "remove", "id": "b_3", "rev": rev }]))
        .await;
    assert_eq!(ids(&notice(&mut y).await), ["b_3"]);
    let (status, v) = b
        .ops(
            "p_a",
            json!([{ "op": "set", "rev": rev, "block": text("b_3", "쓰던 글") }]),
        )
        .await;
    assert_eq!((status, &v["blocks"]), (409, &json!({ "b_3": null })));
    // 새 id 로는 남길 수 있다
    b.ok(
        "p_a",
        json!([{ "op": "insert", "after": "b_2", "block": text("b_k", "쓰던 글") }]),
    )
    .await;

    let rev = b.rev("p_a", "b_k").await;
    a.ok("p_a", json!([{ "op": "send", "id": "b_k", "to": "p_b" }]))
        .await;
    let (status, v) = b
        .ops(
            "p_a",
            json!([{ "op": "set", "rev": rev, "block": text("b_k", "더 쓴 글") }]),
        )
        .await;
    assert_eq!((status, &v["blocks"]), (409, &json!({ "b_k": null })));
    assert_eq!(b.block("p_b", "b_k").await["c"], json!(["쓰던 글"]));

    // 고친 블럭은 옛 모양으로 지울 수 없다
    let rev = a.rev("p_a", "b_2").await;
    b.ok(
        "p_a",
        json!([{ "op": "set", "rev": rev, "block": text("b_2", "고침") }]),
    )
    .await;
    let gone = json!([{ "op": "remove", "id": "b_2", "rev": rev }]);
    assert_eq!(a.ops("p_a", gone).await.0, 409);
    assert_eq!(a.block("p_a", "b_2").await["c"], json!(["고침"]));

    // 지운 페이지에는 쓸 수 없다
    let new = json!({ "id": "p_z", "title": "", "icon": null });
    assert_eq!(a.call("POST", "/api/pages", Some(new)).await.0, 201);
    assert_eq!(a.call("DELETE", "/api/pages/p_z", None).await.0, 200);
    let put = json!([{ "op": "insert", "after": null, "block": text("b_z", "글") }]);
    assert_eq!(b.ops("p_z", put).await.0, 404);
}

async fn sessions(port: u16) {
    let one = Device::login(port, "tester", "one").await;
    let two = Device::login(port, "tester", "two").await;
    let other = Device::login(port, "other", "other").await;
    let (mut x, mut y, mut z) = (one.open().await, two.open().await, other.open().await);
    let mut again = one.open().await;

    // 로그아웃한 세션의 소켓만 끊는다
    assert_eq!(one.call("POST", "/api/auth/logout", None).await.0, 200);
    assert_eq!(
        (closed(&mut x).await, closed(&mut again).await),
        (4401, 4401)
    );
    let origin = format!("http://127.0.0.1:{port}");
    let headers = [("cookie", one.cookie.as_str()), ("origin", &origin)];
    assert_eq!(connect(port, "t", &headers).await.err(), Some(401));
    quiet(&mut y).await;

    // 세션이 끝나면 알림을 보내지 않고 끊는다
    let mine = two.cookie.split_once('=').unwrap().1;
    let sid = mine.split('.').next().unwrap();
    let run = |sql: &str, sid: &str| db::run(&db::conn(), sql, params![sid]).unwrap().changes;
    assert_eq!(run("UPDATE sessions SET expires = 1 WHERE sid = ?", sid), 1);
    assert_eq!(closed(&mut y).await, 4401);
    quiet(&mut z).await;

    // 같은 세션에 다른 계정이 로그인하면 끊고, 새 세션 id 를 준다
    let mut y = Device::login(port, "tester", "two").await;
    let mut w = y.open().await;
    let body = json!({ "username": "other", "password": "secret-pw" }).to_string();
    let kind = format!("Content-Type: application/json\r\nCookie: {}\r\n", y.cookie);
    let (status, answer) = http(port, "POST", "/api/auth/login", &kind, &body).await;
    assert_eq!(status, 200);
    assert_eq!(closed(&mut w).await, 4401);
    quiet(&mut z).await;
    let headers = [("cookie", y.cookie.as_str()), ("origin", &origin)];
    assert_eq!(connect(port, "t", &headers).await.err(), Some(401));
    let line = answer
        .lines()
        .find(|l| l.to_lowercase().starts_with("set-cookie"));
    let fresh = line.unwrap().split_once(": ").unwrap().1;
    y.cookie = fresh.split(';').next().unwrap().to_string();
    y.tab = "three";
    y.open().await;

    let rev = other.rev("p_a", "b_1").await;
    quiet(&mut z).await;
    y.ok(
        "p_a",
        json!([{ "op": "set", "rev": rev, "block": text("b_1", "다른 계정") }]),
    )
    .await;
    assert_eq!(ids(&notice(&mut z).await), ["b_1"]);
}

/// 받지 않거나 답하지 않는 기기가 다른 기기와 저장을 막지 않는다
/// 이름이 바뀌면 모든 화면에 알린다
async fn renamed(a: &Device, b: &Device) {
    let (mut mine, mut theirs) = (a.open().await, b.open().await);
    let (status, _) = a
        .call("POST", "/api/auth/name", Some(json!({ "name": "수진" })))
        .await;
    assert_eq!(status, 200);
    assert_eq!(notice(&mut theirs).await, json!({ "users": true }));
    assert_eq!(notice(&mut mine).await, json!({ "users": true }));
    let (_, list) = b.call("GET", "/api/users", None).await;
    assert!(
        list["users"]
            .as_array()
            .unwrap()
            .contains(&json!({ "id": 1, "name": "수진", "emoji": null }))
    );
}

async fn stuck(a: &Device, b: &Device) {
    let mut hung = a.open().await;
    let mut good = b.open().await;
    let big = || Notice {
        page: "p_x".into(),
        blocks: (0..4000).map(|i| format!("b_{i}")).collect(),
        rev: None,
        tree: false,
    };
    // 기기의 버퍼를 채우고도 남게 보낸다
    let count = 400;
    let reader = tokio::spawn(async move {
        for _ in 0..count {
            while text_of(&mut good).await == "{}" {}
        }
        good
    });
    let sender = Device {
        port: a.port,
        cookie: a.cookie.clone(),
        tab: "zzzz",
    };
    for i in 0..count {
        socket::notify(None, &[big()]);
        if i % 20 == 0 {
            let start = Instant::now();
            let rev = sender.rev("p_b", "b_4").await;
            let op = json!([{ "op": "set", "rev": rev, "block": text("b_4", &format!("{i}")) }]);
            // 이 저장의 알림은 받는 쪽에서 세지 않게 같은 탭으로 보낸다
            let quiet = Device {
                tab: "bbbb",
                port: sender.port,
                cookie: sender.cookie.clone(),
            };
            quiet.ok("p_b", op).await;
            assert!(start.elapsed() < Duration::from_secs(2));
        }
        sleep(Duration::from_millis(10)).await;
    }
    let mut good = timeout(Duration::from_secs(30), reader)
        .await
        .unwrap()
        .unwrap();
    // 받지 않던 기기는 끊긴다. 남은 것을 읽어도 끝까지 오지 않는다
    silent(&mut good, Duration::from_secs(6)).await;
    let mut got = 0;
    while let Some(Message::Text(_) | Message::Ping(_)) = next(&mut hung).await {
        got += 1;
    }
    assert!(got < count, "{got}");

    // ping 에 답하지 않는 기기도 끊는다
    let mut raw = TcpStream::connect(("127.0.0.1", a.port)).await.unwrap();
    let head = format!(
        "GET /api/socket?tab=q HTTP/1.1\r\nHost: x\r\nOrigin: http://x\r\nCookie: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
        a.cookie
    );
    raw.write_all(head.as_bytes()).await.unwrap();
    let mut out = vec![];
    let cut = timeout(Duration::from_secs(9), raw.read_to_end(&mut out));
    let (cut, ()) = tokio::join!(cut, silent(&mut good, Duration::from_secs(8)));
    cut.expect("끊기지 않음").unwrap();
    assert!(String::from_utf8_lossy(&out).starts_with("HTTP/1.1 101"));
}
