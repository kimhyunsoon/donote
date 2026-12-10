//! 멘션과 리마인더가 한 번만 알려지고, 열린 화면과 닫힌 기기에 맞게 간다
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use donote_backend::core::{db, password};
use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::Author;
use donote_backend::notices::mentions::{self, Change};
use donote_backend::notices::{self, reminders};
use donote_backend::{bootstrap, params, server, store};
use futures_util::StreamExt;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;
use tokio::time::{sleep, timeout};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{WebSocketStream, client_async};

const WAIT: Duration = Duration::from_secs(10);
/// 알리기 전에 기다리는 시간(MENTION_MS)보다 길다
const QUIET: Duration = Duration::from_millis(1600);

type Ws = WebSocketStream<TcpStream>;

struct Device {
    port: u16,
    cookie: String,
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
    async fn login(port: u16, name: &str) -> Device {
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
        }
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut headers = format!("Cookie: {}\r\n", self.cookie);
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        if !body.is_empty() {
            headers += "Content-Type: application/json\r\n";
        }
        let (status, text) = http(self.port, method, path, &headers, &body).await;
        let body = text.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    async fn ok(&self, page: &str, ops: Value) {
        let path = format!("/api/pages/{page}/ops");
        let (status, v) = self.call("POST", &path, Some(json!({ "ops": ops }))).await;
        assert_eq!(status, 200, "{v}");
    }

    async fn block(&self, page: &str, id: &str) -> Value {
        let p = self.call("GET", &format!("/api/pages/{page}"), None).await;
        let list = p.1["blocks"].as_array().unwrap().clone();
        list.into_iter()
            .find(|b| b["id"] == id)
            .unwrap_or(Value::Null)
    }

    /// 블럭의 글을 바꾼다
    async fn write(&self, page: &str, id: &str, c: Value) {
        let mut b = self.block(page, id).await;
        let rev = b.as_object_mut().unwrap().shift_remove("rev");
        b["c"] = c;
        self.ok(page, json!([{ "op": "set", "rev": rev, "block": b }]))
            .await;
    }

    async fn insert(&self, page: &str, id: &str, c: Value) {
        let block = json!({ "id": id, "t": "text", "c": c });
        self.ok(
            page,
            json!([{ "op": "insert", "after": null, "block": block }]),
        )
        .await;
    }

    async fn remove(&self, page: &str, id: &str) {
        let rev = self.block(page, id).await["rev"].clone();
        self.ok(page, json!([{ "op": "remove", "id": id, "rev": rev }]))
            .await;
    }

    async fn list(&self) -> (Vec<Value>, i64) {
        let (_, v) = self.call("GET", "/api/notices", None).await;
        let list = v["notices"].as_array().unwrap().clone();
        (list, v["unread"].as_i64().unwrap())
    }

    /// 알림이 이만큼 될 때까지
    async fn until(&self, n: usize) -> Vec<Value> {
        let start = Instant::now();
        loop {
            let (list, _) = self.list().await;
            if list.len() >= n {
                assert_eq!(list.len(), n, "{list:?}");
                return list;
            }
            assert!(start.elapsed() < WAIT, "{list:?}");
            sleep(Duration::from_millis(50)).await;
        }
    }

    /// 더 알리지 않는다
    async fn still(&self, n: usize) {
        sleep(QUIET).await;
        let (list, _) = self.list().await;
        assert_eq!(list.len(), n, "{list:?}");
    }

    async fn open(&self) -> Ws {
        let url = format!("ws://127.0.0.1:{}/api/socket?tab=t", self.port);
        let mut req = url.into_client_request().unwrap();
        let origin = format!("http://127.0.0.1:{}", self.port);
        for (k, v) in [("cookie", self.cookie.as_str()), ("origin", &origin)] {
            req.headers_mut().append(k, v.parse().unwrap());
        }
        let stream = TcpStream::connect(("127.0.0.1", self.port)).await.unwrap();
        client_async(req, stream).await.unwrap().0
    }
}

/// 다음 알림. 페이지가 바뀌었다는 글은 건너뛴다
async fn told(ws: &mut Ws, time: Duration) -> Option<Value> {
    let until = Instant::now() + time;
    loop {
        let left = until.checked_duration_since(Instant::now())?;
        let Ok(Some(Ok(m))) = timeout(left, ws.next()).await else {
            return None;
        };
        if let Message::Text(t) = m {
            let v: Value = serde_json::from_str(&t).unwrap();
            if v.get("notice").is_some() || v.get("job").is_some() {
                return Some(v);
            }
        }
    }
}

/// 받은 푸시의 머리글. 주소마다 정한 상태로 답한다
#[derive(Clone, Default)]
struct Service {
    got: Arc<Mutex<Vec<(String, String)>>>,
    status: Arc<Mutex<HashMap<String, u16>>>,
}

impl Service {
    async fn start() -> (Service, u16) {
        let s = Service::default();
        let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        let service = s.clone();
        tokio::spawn(async move {
            while let Ok((mut c, _)) = l.accept().await {
                let s = service.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0; 16384];
                    let mut all = vec![];
                    loop {
                        let n = c.read(&mut buf).await.unwrap_or(0);
                        all.extend_from_slice(&buf[..n]);
                        let text = String::from_utf8_lossy(&all).into_owned();
                        let Some((head, _)) = text.split_once("\r\n\r\n") else {
                            assert!(n > 0);
                            continue;
                        };
                        let at = head.split(' ').nth(1).unwrap().to_string();
                        let code = *s.status.lock().unwrap().get(&at).unwrap_or(&201);
                        s.got.lock().unwrap().push((at, head.to_lowercase()));
                        let reply = format!(
                            "HTTP/1.1 {code} x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                        );
                        let _ = c.write_all(reply.as_bytes()).await;
                        return;
                    }
                });
            }
        });
        (s, port)
    }

    fn at(&self, path: &str) -> usize {
        let got = self.got.lock().unwrap();
        got.iter().filter(|(p, _)| p == path).count()
    }

    async fn until(&self, path: &str, n: usize) {
        let start = Instant::now();
        while self.at(path) < n {
            assert!(start.elapsed() < WAIT, "{path}");
            sleep(Duration::from_millis(30)).await;
        }
        assert_eq!(self.at(path), n);
    }
}

const PAGE: &str = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n";
const TABLE: &str = "{\"v\":1,\"cols\":[{\"id\":\"c_1\",\"t\":\"content\",\"name\":\"내용\"}]}\n{\"id\":\"r_1\",\"c_1\":[\"가위\"]}\n";

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn notices_are_told_once() {
    let dir = std::env::temp_dir().join(format!("donote-notices-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("COMMIT_SECONDS", "3600");
        std::env::set_var("MENTION_MS", "400");
        std::env::set_var("PUSH_MS", "800");
        // RFC 8291 부록의 열쇠
        std::env::set_var(
            "VAPID_PUBLIC_KEY",
            "BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8",
        );
        std::env::set_var(
            "VAPID_PRIVATE_KEY",
            "yfWPiYE-n46HLnH0KqZOF1fJJU3MYrct3AELtAQ-oRw",
        );
        std::env::set_var("VAPID_SUBJECT", "mailto:test@example.com");
    }
    // 켜기 전부터 있던 멘션은 알리지 않는다
    let repo = donote_backend::docs::repo::Repo::open(dir.join("docs")).unwrap();
    let docs = Docs::from([
        (
            "/pages/p_a.jsonl".into(),
            format!(
                "{PAGE}{{\"id\":\"b_1\",\"t\":\"text\",\"c\":[\"처음\"]}}\n{{\"id\":\"b_old\",\"t\":\"text\",\"c\":[{{\"user\":1}},{{\"remind\":\"2020-01-01T09:00\"}}]}}\n{{\"id\":\"b_older\",\"t\":\"remind\",\"at\":\"2099-01-01T15:00\",\"c\":[\"예전 리마인더\"]}}\n"
            ),
        ),
        (
            "/pages/p_b.jsonl".into(),
            format!(
                "{PAGE}{{\"id\":\"b_t\",\"t\":\"table\",\"view\":\"table\",\"table\":\"t_1\"}}\n"
            ),
        ),
        ("/tables/t_1.jsonl".into(), TABLE.into()),
    ]);
    repo.commit(None, &docs, Author::Manual, "처음").unwrap();
    let app = bootstrap::app().await.unwrap();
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

    let a = Device::login(port, "tester").await;
    let b = Device::login(port, "other").await;
    closed_to_strangers(port).await;
    mentioned(&a, &b).await;
    moved(&a, &b).await;
    remembered(&a, &b).await;
    reminded(&a, &b).await;
    pushed(&a, &b).await;

    stop.send(()).unwrap();
    timeout(WAIT, serving).await.unwrap().unwrap().unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

async fn closed_to_strangers(port: u16) {
    for (method, path) in [
        ("GET", "/api/users"),
        ("GET", "/api/notices"),
        ("GET", "/api/notices/1"),
        ("POST", "/api/notices/read"),
        ("POST", "/api/notices/1/read"),
        ("POST", "/api/notices/1/seen"),
        ("GET", "/api/push"),
        ("POST", "/api/push"),
        ("POST", "/api/push/check"),
        ("DELETE", "/api/push"),
    ] {
        let (status, _) = http(port, method, path, "", "").await;
        assert_eq!(status, 401, "{method} {path}");
    }
}

async fn mentioned(a: &Device, b: &Device) {
    let (_, v) = a.call("GET", "/api/users", None).await;
    assert_eq!(
        v["users"][0],
        json!({ "id": 2, "name": "other", "emoji": null })
    );
    a.still(0).await;

    // 다른 사람. 글을 마저 쓰면 그 글로 보인다
    let (mut x, mut y) = (a.open().await, b.open().await);
    a.insert("p_a", "b_2", json!([{ "user": 2 }])).await;
    a.write("p_a", "b_2", json!([{ "user": 2 }, " 장 보기"]))
        .await;
    let list = b.until(1).await;
    assert_eq!(
        list[0],
        json!({
            "id": 1, "type": "mention", "by": "tester", "page": "p_a", "title": "글",
            "spot": { "block": "b_2" }, "text": "@other 장 보기", "at": list[0]["at"], "read": false,
        })
    );
    assert_eq!(told(&mut y, WAIT).await, Some(json!({ "notice": 1 })));
    assert_eq!(told(&mut x, QUIET).await, None, "다른 사용자의 알림");
    // 자기 자신을 불러도 알리지 않는다
    a.write("p_a", "b_2", json!([{ "user": 2 }, " 장 ", { "user": 1 }]))
        .await;
    a.still(0).await;
    // 다른 사람이 부르면 알린다
    b.insert("p_a", "b_4", json!([{ "user": 1 }])).await;
    assert_eq!(a.until(1).await[0]["by"], "other");
    // 같은 블럭을 다시 고치거나, 뺐다가 되돌려도 다시 알리지 않는다
    a.write("p_a", "b_2", json!(["장 보기"])).await;
    b.write("p_a", "b_2", json!(["장 ", { "user": 2 }, { "user": 1 }]))
        .await;
    b.still(1).await;

    // 알리기 전에 지우면 부르지 않은 것이다
    a.insert("p_a", "b_3", json!([{ "user": 2 }])).await;
    a.remove("p_a", "b_3").await;
    b.still(1).await;
    a.insert("p_a", "b_3", json!([{ "user": 2 }])).await;
    b.until(2).await;

    // 표의 칸
    a.ok(
        "p_b",
        json!([{ "op": "cell", "table": "t_1", "row": "r_1", "col": "c_1", "t": "content", "was": ["가위"], "value": ["가위 ", { "user": 2 }] }]),
    )
    .await;
    let list = b.until(3).await;
    assert_eq!(
        (&list[0]["page"], &list[0]["spot"]),
        (
            &json!("p_b"),
            &json!({ "block": "b_t", "row": "r_1", "col": "c_1" })
        )
    );

    // 읽음. 다른 화면에도 알린다
    assert_eq!(b.list().await.1, 3);
    while told(&mut y, QUIET).await.is_some() {}
    let (_, v) = b.call("POST", "/api/notices/1/read", None).await;
    assert_eq!(v["unread"], 2);
    assert_eq!(told(&mut y, WAIT).await, Some(json!({ "notice": 1 })));
    // 남의 알림은 볼 수도 읽을 수도 없다
    assert_eq!(a.call("GET", "/api/notices/1", None).await.0, 404);
    a.call("POST", "/api/notices/3/read", None).await;
    assert_eq!(b.list().await.1, 2);
    let (_, v) = b.call("POST", "/api/notices/read", None).await;
    assert_eq!(v["unread"], 0);
    assert_eq!(told(&mut y, WAIT).await, Some(json!({ "notice": 0 })));
}

async fn moved(a: &Device, b: &Device) {
    let n = b.list().await.0.len();
    // 다른 페이지로 옮기기
    a.ok("p_a", json!([{ "op": "send", "id": "b_3", "to": "p_b" }]))
        .await;
    b.still(n).await;
    // 알림은 옮겨 간 곳을 가리킨다
    let (list, _) = b.list().await;
    let of = list.iter().find(|x| x["spot"]["block"] == "b_3").unwrap();
    assert_eq!(of["page"], "p_b");

    // 블럭을 나누기: 멘션이 새 블럭으로 간다
    a.insert("p_a", "b_s", json!(["앞글 ", { "user": 2 }, " 뒷글"]))
        .await;
    let n = n + 1;
    b.until(n).await;
    let rev = a.block("p_a", "b_s").await["rev"].clone();
    a.ok("p_a", json!([
        { "op": "set", "rev": rev, "block": { "id": "b_s", "t": "text", "c": ["앞글 "] } },
        { "op": "insert", "after": "b_s", "block": { "id": "b_n", "t": "text", "c": [{ "user": 2 }, " 뒷글"] } },
    ])).await;
    b.still(n).await;
    // 다시 잇기
    let (r1, r2) = (
        a.block("p_a", "b_s").await["rev"].clone(),
        a.block("p_a", "b_n").await["rev"].clone(),
    );
    a.ok("p_a", json!([
        { "op": "remove", "id": "b_n", "rev": r2 },
        { "op": "set", "rev": r1, "block": { "id": "b_s", "t": "text", "c": ["앞글 ", { "user": 2 }, " 뒷글"] } },
    ])).await;
    b.still(n).await;
    // 자리가 바뀐 것과 새로 부른 것이 섞여도 새것만
    let r = a.block("p_a", "b_s").await["rev"].clone();
    a.ok("p_a", json!([
        { "op": "remove", "id": "b_s", "rev": r },
        { "op": "insert", "after": null, "block": { "id": "b_m", "t": "text", "c": ["앞글 ", { "user": 2 }] } },
        { "op": "insert", "after": null, "block": { "id": "b_x", "t": "text", "c": ["전혀 다른 글 ", { "user": 2 }, "!"] } },
    ])).await;
    let list = b.until(n + 1).await;
    assert_eq!(list[0]["spot"]["block"], "b_x");

    // 지운 블럭의 알림은 페이지까지만 간다
    a.remove("p_a", "b_x").await;
    let (list, _) = b.list().await;
    assert_eq!(
        (&list[0]["page"], &list[0]["spot"], &list[0]["text"]),
        (&json!("p_a"), &Value::Null, &json!("전혀 다른 글 @other!"))
    );
    // 되돌린 커밋으로 돌아온 것은 알리지 않고, AI 의 결과는 알린다
    let n = b.list().await.0.len();
    commit("b_r", Change::Back);
    b.still(n).await;
    commit("b_ai", Change::By(Some(1)));
    let list = b.until(n + 1).await;
    assert_eq!(
        (&list[0]["spot"]["block"], &list[0]["by"]),
        (&json!("b_ai"), &json!("tester"))
    );
}

/// other 를 부르는 블럭을 더해 커밋한다
fn commit(id: &str, change: Change) {
    let w = store::writer().unwrap();
    let now = w.snapshot().unwrap();
    let path = "/pages/p_a.jsonl".to_string();
    let text = now.docs[&path].text.clone()
        + &format!("{{\"id\":\"{id}\",\"t\":\"text\",\"c\":[\"{id} \",{{\"user\":2}}]}}\n");
    let next = now.with([(path.clone(), Some(text))]);
    w.commit_changes(&next, &[path].into(), Author::Claude, "x", change)
        .unwrap()
        .unwrap();
}

/// 꺼졌다 켜져도 한 번만 알린다
async fn remembered(a: &Device, b: &Device) {
    let n = b.list().await.0.len();
    mentions::catch_up().unwrap();
    b.still(n).await;
    // 저장하고 적기 전에 꺼진 것
    db::run(
        &db::conn(),
        "DELETE FROM mentions WHERE place = 'b_ai'",
        params![],
    )
    .unwrap();
    mentions::catch_up().unwrap();
    b.until(n + 1).await;
    mentions::catch_up().unwrap();
    b.still(n + 1).await;
    a.call("POST", "/api/notices/read", None).await;
    b.call("POST", "/api/notices/read", None).await;
}

async fn reminded(a: &Device, b: &Device) {
    // 예전 것은 알리지 않는다
    let n = a.list().await.0.len();
    let m = b.list().await.0.len();
    let at = |t: &str| reminders::check(&format!("2099-01-01T{t}")).unwrap();
    at("09:00");
    a.still(n).await;

    let remind = |t: &str| json!([{ "remind": format!("2099-01-01T{t}") }, " 약 먹기"]);
    a.insert("p_a", "b_p", remind("10:00")).await;
    a.ok("p_a", json!([{ "op": "insert", "after": null, "block": { "id": "b_q", "t": "remind", "at": "2099-01-01T10:00", "c": ["조명 확인"] } }])).await;
    a.ok("p_b", json!([{ "op": "row_insert", "table": "t_1", "after": null, "row": { "id": "r_2", "c_1": ["칸 ", { "remind": "2099-01-01T10:30" }] }, "types": { "c_1": "content" } }])).await;
    at("09:59");
    assert_eq!(a.list().await.0.len(), n);
    at("10:00");
    // 건 사람에게만
    let list = a.until(n + 2).await;
    b.still(m).await;
    assert_eq!(a.block("p_a", "b_q").await["by"], 1);
    let texts: Vec<&Value> = list.iter().take(2).map(|x| &x["text"]).collect();
    assert!(texts.contains(&&json!("약 먹기")) && texts.contains(&&json!("조명 확인")));
    assert_eq!(
        (&list[0]["type"], &list[0]["by"], &list[0]["at"]),
        (&json!("remind"), &Value::Null, &json!("2099-01-01T10:00"))
    );
    // 다시 확인하거나 시계가 뒤로 가도 한 번
    for t in ["10:00", "09:30", "10:01"] {
        at(t);
    }
    assert_eq!(a.list().await.0.len(), n + 2);
    // 옮겨도 한 번
    a.ok("p_a", json!([{ "op": "send", "id": "b_q", "to": "p_b" }]))
        .await;
    at("10:02");
    assert_eq!(a.list().await.0.len(), n + 2);
    // 때를 바꾸면 그때 다시
    a.write("p_a", "b_p", remind("10:20")).await;
    at("10:19");
    assert_eq!(a.list().await.0.len(), n + 2);
    // 되돌려 지난 때가 되면 알리지 않는다
    a.write("p_a", "b_p", remind("10:00")).await;
    at("10:25");
    assert_eq!(a.list().await.0.len(), n + 2);
    a.write("p_a", "b_p", remind("10:27")).await;
    at("10:29");
    a.until(n + 3).await;
    // 꺼져 있던 동안 지난 것은 한 번에 나온다
    a.insert("p_a", "b_l", remind("11:00")).await;
    at("13:00");
    let list = a.until(n + 5).await;
    let spots: Vec<&Value> = list.iter().take(2).map(|x| &x["spot"]["block"]).collect();
    assert!(spots.contains(&&json!("b_l")) && spots.contains(&&json!("b_t")));
    at("13:01");
    assert_eq!(a.list().await.0.len(), n + 5);
    // 지우면 예약도 없다
    a.insert("p_a", "b_g", remind("14:00")).await;
    a.remove("p_a", "b_g").await;
    at("14:00");
    assert_eq!(a.list().await.0.len(), n + 5);
    // 넣을 때 지난 것은 알리지 않지만 늦게 저장된 것은 알린다
    a.insert("p_a", "b_g", remind("13:30")).await;
    a.insert("p_a", "b_h", remind("13:59")).await;
    at("14:00");
    let list = a.until(n + 6).await;
    assert_eq!(list[0]["spot"]["block"], "b_h");
    assert!(notices::now_text().len() == 16);
    b.still(m).await;

    // 건 사람을 모르는 예전 것은 같은 페이지를 고쳐도 그대로 모두에게 간다
    assert_eq!(a.block("p_a", "b_older").await.get("by"), None);
    at("15:00");
    a.until(n + 7).await;
    b.until(m + 1).await;

    // 남의 번호로 적어도 저장한 사람이 주인이다
    let mine = json!([{ "remind": "2099-01-01T16:00", "by": 2 }, " 서류"]);
    a.insert("p_a", "b_f", mine).await;
    assert_eq!(a.block("p_a", "b_f").await["c"][0]["by"], 1);
    // 다른 페이지로 보내도 건 사람은 그대로다
    let theirs = json!({ "id": "b_rr", "t": "remind", "at": "2099-01-01T16:00", "c": ["예약"] });
    b.ok(
        "p_a",
        json!([{ "op": "insert", "after": null, "block": theirs }]),
    )
    .await;
    a.ok("p_a", json!([{ "op": "send", "id": "b_rr", "to": "p_b" }]))
        .await;
    assert_eq!(a.block("p_b", "b_rr").await["by"], 2);
    // 한 자리에 같은 때로 둘이 걸면 둘 다 받는다
    let both = json!([{ "remind": "2099-01-01T16:00", "by": 1 }, " 서류 ", { "remind": "2099-01-01T16:00" }]);
    b.write("p_a", "b_f", both).await;
    let c = a.block("p_a", "b_f").await["c"].clone();
    assert_eq!((&c[0]["by"], &c[2]["by"]), (&json!(1), &json!(2)));
    at("16:00");
    a.until(n + 8).await;
    let list = b.until(m + 3).await;
    let spots: Vec<&Value> = list.iter().take(2).map(|x| &x["spot"]["block"]).collect();
    assert!(spots.contains(&&json!("b_f")) && spots.contains(&&json!("b_rr")));
    // 남의 리마인더를 복사하면 복사한 사람의 것이고 원래 것은 그대로다
    let copy =
        json!({ "id": "b_cp", "t": "remind", "at": "2099-01-01T16:00", "by": 2, "c": ["예약"] });
    a.ok(
        "p_b",
        json!([{ "op": "insert", "after": null, "block": copy }]),
    )
    .await;
    let by = async |id: &str| a.block("p_b", id).await["by"].clone();
    assert_eq!((by("b_cp").await, by("b_rr").await), (json!(1), json!(2)));

    // 때를 바꾼 사람이 새 주인이다. 주인이 빠진 채 저장한 같은 때의 것은 주인을 잇는다
    b.write(
        "p_a",
        "b_p",
        json!([{ "remind": "2099-01-01T17:00", "by": 1 }]),
    )
    .await;
    assert_eq!(a.block("p_a", "b_p").await["c"][0]["by"], 2);
    b.write(
        "p_a",
        "b_p",
        json!([{ "remind": "2099-01-01T17:00" }, " 다시"]),
    )
    .await;
    assert_eq!(a.block("p_a", "b_p").await["c"][0]["by"], 2);
    at("17:00");
    b.until(m + 4).await;
    a.still(n + 8).await;
}

async fn pushed(a: &Device, b: &Device) {
    let (service, port) = Service::start().await;
    let url = |name: &str| format!("http://127.0.0.1:{port}/{name}");
    let keys = json!({
        "p256dh": "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4",
        "auth": "BTBZMqHH6r4Tts7J_aSIgg",
    });
    let on = |name: &str| json!({ "endpoint": url(name), "keys": keys.clone() });
    let (_, v) = a.call("GET", "/api/push", None).await;
    assert!(v["key"].as_str().unwrap().starts_with("BP4z"));
    for bad in [
        json!({}),
        json!({ "endpoint": "ftp://x", "keys": keys }),
        json!({ "endpoint": "https://example.com/push", "keys": keys }),
        json!({ "endpoint": "https://fcm.googleapis.com.example.com/x", "keys": keys }),
        json!({ "endpoint": url("x"), "keys": {} }),
    ] {
        assert_eq!(a.call("POST", "/api/push", Some(bad)).await.0, 400);
    }
    for name in ["a1", "a2", "gone", "down"] {
        assert_eq!(a.call("POST", "/api/push", Some(on(name))).await.0, 201);
    }
    assert_eq!(b.call("POST", "/api/push", Some(on("b1"))).await.0, 201);
    service.status.lock().unwrap().insert("/gone".into(), 410);
    service.status.lock().unwrap().insert("/down".into(), 500);

    // 화면에서 본 기기를 빼고 나머지에만
    let mut x = a.open().await;
    b.insert("p_a", "b_u", json!([{ "user": 1 }])).await;
    let got = told(&mut x, WAIT).await.unwrap()["notice"].clone();
    let path = format!("/api/notices/{got}/seen");
    // 남의 기기는 뺄 수 없다
    b.call("POST", &path, Some(json!({ "endpoint": url("a1") })))
        .await;
    a.call("POST", &path, Some(json!({ "endpoint": url("a2") })))
        .await;
    service.until("/a1", 1).await;
    service.until("/gone", 1).await;
    service.until("/down", 1).await;
    sleep(QUIET).await;
    assert_eq!(
        (service.at("/a1"), service.at("/a2"), service.at("/b1")),
        (1, 0, 0)
    );
    let head = service.got.lock().unwrap()[0].1.clone();
    assert!(
        head.contains("content-encoding: aes128gcm") && head.contains("authorization: vapid t=")
    );
    // 끝난 구독은 지운다. 잠깐 안 되는 것은 남긴다
    let check = async |name: &str| {
        let body = json!({ "endpoint": url(name) });
        a.call("POST", "/api/push/check", Some(body)).await.1["on"].clone()
    };
    assert_eq!(check("gone").await, false);
    assert_eq!(check("down").await, true);
    let due = db::get(&db::conn(), "SELECT tries FROM pushes", params![]).unwrap();
    assert_eq!(db::int(&due.unwrap(), "tries"), Some(1));

    // 읽은 것은 보내지 않는다
    b.insert("p_a", "b_v", json!([{ "user": 1 }])).await;
    told(&mut x, WAIT).await;
    a.call("POST", "/api/notices/read", None).await;
    sleep(QUIET).await;
    assert_eq!(service.at("/a1"), 1);
    // 같은 기기로 다른 사용자가 들어오면 그 사용자의 것만 간다
    b.call("POST", "/api/push", Some(on("a1"))).await;
    assert_eq!(check("a1").await, false);
    b.insert("p_a", "b_w", json!([{ "user": 1 }])).await;
    a.insert("p_a", "b_z", json!([{ "user": 2 }])).await;
    service.until("/b1", 1).await;
    service.until("/a2", 1).await;
    service.until("/a1", 2).await;
    // 앞에 있던 앱에서 본 것은 어느 기기에도 보내지 않는다. 남의 알림은 지우지 못한다
    while told(&mut x, QUIET).await.is_some() {}
    b.insert("p_a", "b_da", json!([{ "user": 1 }])).await;
    let got = told(&mut x, WAIT).await.unwrap()["notice"].clone();
    let path = format!("/api/notices/{got}/seen");
    assert_eq!(
        b.call("POST", &path, Some(json!({ "all": true }))).await.0,
        200
    );
    assert_eq!(
        a.call("POST", &path, Some(json!({ "all": false }))).await.0,
        400
    );
    service.until("/a2", 2).await;
    b.insert("p_a", "b_db", json!([{ "user": 1 }])).await;
    let got = told(&mut x, WAIT).await.unwrap()["notice"].clone();
    let path = format!("/api/notices/{got}/seen");
    assert_eq!(
        a.call("POST", &path, Some(json!({ "all": true }))).await.0,
        200
    );
    sleep(QUIET).await;
    assert_eq!(service.at("/a2"), 2);
    // 끄기
    let off = json!({ "endpoint": url("a2") });
    a.call("DELETE", "/api/push", Some(off)).await;
    assert_eq!(check("a2").await, false);
}
