//! 커밋하지 않은 편집이 서버가 꺼져도 남는지 실제 프로세스로 본다
use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use donote_backend::docs::check::Docs;
use donote_backend::docs::repo::{Author, Repo};
use serde_json::{Value, json};

const WAIT: Duration = Duration::from_secs(30);
const PATH: &str = "/pages/p_a.jsonl";
const PAGE: &str = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n{\"id\":\"b_1\",\"t\":\"text\",\"c\":[\"처음\"]}\n";

struct Server {
    dir: PathBuf,
    port: u16,
    child: Option<Child>,
    cookie: String,
}

fn until<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(start.elapsed() < WAIT, "기다리다 끝남: {what}");
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn http(port: u16, method: &str, path: &str, headers: &str, body: &[u8]) -> Option<(u16, String)> {
    let mut s = TcpStream::connect(("127.0.0.1", port)).ok()?;
    s.set_read_timeout(Some(WAIT)).ok()?;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: x\r\nConnection: close\r\nContent-Length: {}\r\n{headers}\r\n",
        body.len()
    );
    s.write_all(head.as_bytes()).ok()?;
    s.write_all(body).ok()?;
    let mut out = vec![];
    s.read_to_end(&mut out).ok()?;
    let out = String::from_utf8_lossy(&out).into_owned();
    let status = out.split(' ').nth(1)?.parse().ok()?;
    Some((status, out))
}

impl Server {
    fn new(name: &str) -> Server {
        let dir =
            std::env::temp_dir().join(format!("donote-pending-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let repo = Repo::open(dir.join("docs")).unwrap();
        repo.commit(
            None,
            &Docs::from([(PATH.into(), PAGE.into())]),
            Author::Manual,
            "처음",
        )
        .unwrap();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        Server {
            dir,
            port,
            child: None,
            cookie: String::new(),
        }
    }

    fn start(&mut self, seconds: &str) {
        self.start_with(seconds, std::env::var_os("PATH").unwrap_or_default());
    }

    /// git 을 부를 때마다 `git.log` 에 한 줄 남긴다
    fn start_counting(&mut self, seconds: &str) {
        let bin = self.dir.join("bin");
        fs::create_dir_all(&bin).unwrap();
        let real = Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap();
        let real = String::from_utf8(real.stdout).unwrap();
        let log = self.dir.join("git.log");
        let script = format!(
            "#!/bin/sh\necho \"$*\" >> '{}'\nexec '{}' \"$@\"\n",
            log.display(),
            real.trim()
        );
        let at = bin.join("git");
        fs::write(&at, script).unwrap();
        Command::new("chmod").arg("+x").arg(&at).status().unwrap();
        let path = std::env::var("PATH").unwrap_or_default();
        self.start_with(seconds, format!("{}:{path}", bin.display()).into());
    }

    fn git_calls(&self) -> usize {
        fs::read_to_string(self.dir.join("git.log")).map_or(0, |s| s.lines().count())
    }

    /// 경로 없이 커밋의 파일 전체를 읽은 git 호출
    fn full_reads(&self) -> Vec<String> {
        let log = fs::read_to_string(self.dir.join("git.log")).unwrap_or_default();
        log.lines()
            .filter(|l| {
                let words: Vec<&str> = l.split_whitespace().collect();
                words.contains(&"ls-tree") && words.last() == Some(&"--")
            })
            .map(String::from)
            .collect()
    }

    fn clear_git_log(&self) {
        let _ = fs::remove_file(self.dir.join("git.log"));
    }

    fn start_with(&mut self, seconds: &str, path: std::ffi::OsString) {
        let child = Command::new(env!("CARGO_BIN_EXE_donote-backend"))
            .env("PATH", path)
            .env("PORT", self.port.to_string())
            .env("DATA_DIR", &self.dir)
            .env("COMMIT_SECONDS", seconds)
            .env("INITIAL_USERNAME", "tester")
            .env("INITIAL_PASSWORD", "secret-pw")
            .env("RUST_LOG", "error")
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        self.child = Some(child);
        let port = self.port;
        until("backend", || http(port, "GET", "/api/health", "", b""));
        let login = br#"{"username":"tester","password":"secret-pw"}"#;
        let kind = "Content-Type: application/json\r\n";
        let (status, text) = http(port, "POST", "/api/auth/login", kind, login).unwrap();
        assert_eq!(status, 200);
        let line = text
            .lines()
            .find(|l| l.to_lowercase().starts_with("set-cookie"));
        let cookie = line.unwrap().split_once(": ").unwrap().1;
        self.cookie = cookie.split(';').next().unwrap().to_string();
    }

    /// 갑자기 꺼진다
    fn kill(&mut self) {
        if let Some(mut c) = self.child.take() {
            let _ = c.kill();
            let _ = c.wait();
        }
    }

    fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut headers = format!("Cookie: {}\r\n", self.cookie);
        let body = body.map(|b| b.to_string()).unwrap_or_default();
        if !body.is_empty() {
            headers += "Content-Type: application/json\r\n";
        }
        let (status, text) = http(self.port, method, path, &headers, body.as_bytes()).unwrap();
        let body = text.split_once("\r\n\r\n").unwrap().1;
        (status, serde_json::from_str(body).unwrap_or(Value::Null))
    }

    fn block(&self) -> Value {
        self.call("GET", "/api/pages/p_a", None).1["blocks"][0].clone()
    }

    fn write(&self, s: &str) {
        self.write_on("p_a", s);
    }

    fn write_on(&self, page: &str, s: &str) {
        let path = format!("/api/pages/{page}");
        let first = self.call("GET", &path, None).1["blocks"][0].clone();
        let block = json!({ "id": first["id"], "t": "text", "c": [s] });
        let rev = first["rev"].clone();
        let body = json!({ "ops": [{ "op": "set", "rev": rev, "block": block }] });
        let (status, v) = self.call("POST", &format!("{path}/ops"), Some(body));
        assert_eq!(status, 200, "{v}");
    }

    fn repo(&self) -> Repo {
        Repo::open(self.dir.join("docs")).unwrap()
    }

    fn committed(&self) -> String {
        self.repo().snapshot().unwrap().docs[PATH].text.clone()
    }

    fn log(&self) -> Vec<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(self.dir.join("docs"))
            .args(["log", "--format=%an|%s", "main"])
            .output()
            .unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        text.lines().map(String::from).collect()
    }

    fn pending(&self) -> i64 {
        let db = rusqlite::Connection::open(self.dir.join("donote.db")).unwrap();
        db.query_row("SELECT COUNT(*) FROM pending", [], |r| r.get(0))
            .unwrap()
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.kill();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn edits_survive_a_restart() {
    let mut s = Server::new("restart");
    s.start("3600");
    s.write("고침");
    assert_eq!((s.committed().as_str(), s.pending()), (PAGE, 1));
    s.kill();

    s.start("3600");
    assert_eq!(s.block()["c"], json!(["고침"]));
    assert_eq!(s.committed(), PAGE);
    // 이어서 고쳐도 커밋 하나다
    s.write("또 고침");
    s.kill();
    s.start("3600");
    assert_eq!(s.block()["c"], json!(["또 고침"]));
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    assert!(s.committed().contains("또 고침"));
    assert_eq!(s.pending(), 0);
    assert_eq!(s.log(), ["manual|글: 고침", "manual|처음"]);
}

#[test]
fn only_touched_rows_change() {
    let mut s = Server::new("rows");
    let repo = s.repo();
    let now = repo.snapshot().unwrap();
    let other = PAGE.replace("글", "둘째").replace("b_1", "b_2");
    let docs = Docs::from([
        (PATH.into(), PAGE.into()),
        ("/pages/p_z.jsonl".into(), other),
    ]);
    repo.commit(now.commit.as_deref(), &docs, Author::Manual, "둘")
        .unwrap();
    s.start("3600");
    let row = |path: &str| -> Option<(i64, Option<String>, i64)> {
        let db = rusqlite::Connection::open(s.dir.join("donote.db")).unwrap();
        db.query_row(
            "SELECT rowid, text, at FROM pending WHERE path = ?",
            [path],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .ok()
    };
    // 경로 순서가 뒤인 문서를 먼저 고친다
    s.write_on("p_z", "뒤");
    let z = row("/pages/p_z.jsonl").unwrap();
    std::thread::sleep(Duration::from_millis(1100));
    s.write("앞");
    assert_eq!(row("/pages/p_z.jsonl"), Some(z.clone()));
    let a = row(PATH).unwrap();
    assert!(a.1.as_deref().unwrap().contains("앞") && a.2 > z.2);
    // 같은 글을 다시 넣어도 시각은 그대로다
    s.write_on("p_z", "뒤");
    assert_eq!(row("/pages/p_z.jsonl"), Some(z.clone()));

    // 커밋과 같은 글로 되돌리면 행이 사라진다
    s.write("처음");
    assert_eq!(row(PATH), None);
    assert_eq!(s.pending(), 1);
    // 지운 문서는 본문 없이 남는다
    assert_eq!(s.call("DELETE", "/api/pages/p_z", None).0, 200);
    let gone = row("/pages/p_z.jsonl").unwrap();
    assert_eq!((gone.0, gone.1.as_deref()), (z.0, None));
    assert_eq!(s.call("GET", "/api/pages/p_z", None).0, 404);

    // 다시 켜도 이어서 쓰고, 커밋 하나로 묶인다
    s.kill();
    s.start("3600");
    assert_eq!(s.call("GET", "/api/pages/p_z", None).0, 404);
    s.write("또");
    assert_eq!(s.pending(), 2);
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    assert_eq!(s.pending(), 0);
    let head = s.repo().snapshot().unwrap();
    assert!(!head.docs.contains_key("/pages/p_z.jsonl"));
    assert!(s.committed().contains("또"));
    assert_eq!(s.log().len(), 3);

    // 모두 되돌리면 커밋하지 않는다
    s.write("다시");
    s.write("또");
    assert_eq!(s.pending(), 0);
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    assert_eq!(s.log().len(), 3);
}

#[test]
fn reads_do_not_run_git() {
    let mut s = Server::new("reads");
    s.start_counting("3600");
    s.write("고침");
    let read = |s: &Server| {
        assert_eq!(s.call("GET", "/api/pages/p_a", None).0, 200);
        assert_eq!(s.call("GET", "/api/home", None).0, 200);
        assert_eq!(s.call("GET", "/api/search?q=고침", None).0, 200);
    };
    read(&s);
    let before = s.git_calls();
    assert!(before > 0);
    for _ in 0..5 {
        read(&s);
    }
    assert_eq!(s.git_calls(), before);

    // 서버 밖에서 한 커밋도 바로 보인다
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    let repo = s.repo();
    let now = repo.snapshot().unwrap();
    let text = PAGE.replace("처음", "밖에서");
    repo.commit(
        now.commit.as_deref(),
        &Docs::from([(PATH.into(), text)]),
        Author::Manual,
        "밖",
    )
    .unwrap();
    assert_eq!(s.block()["c"], json!(["밖에서"]));
    // ref 를 한 파일로 모아도 같다
    let packed = Command::new("git")
        .arg("-C")
        .arg(s.dir.join("docs"))
        .args(["pack-refs", "--all"])
        .status()
        .unwrap();
    assert!(packed.success());
    assert!(!s.dir.join("docs/.git/refs/heads/main").exists());
    s.write("다시");
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    assert!(s.committed().contains("다시"));
    assert_eq!(
        s.log(),
        [
            "manual|글: 고침",
            "manual|밖",
            "manual|글: 고침",
            "manual|처음"
        ]
    );
}

#[test]
fn commits_do_not_read_every_document_again() {
    let mut s = Server::new("changed");
    // 받을 페이지와, 저장할 모양이 아닌 채로 사람이 커밋한 다른 페이지
    let to = "/pages/p_y.jsonl";
    let other = "/pages/p_z.jsonl";
    let raw = "{\"v\":1, \"title\":\"따로\",\"icon\":null,\"parent\":null}\n{\"id\":\"b_z\", \"t\":\"text\",\"c\":[\"그대로\"]}\n";
    let repo = s.repo();
    let now = repo.snapshot().unwrap();
    let docs = Docs::from([
        (PATH.into(), PAGE.into()),
        (
            to.into(),
            PAGE.replace("글", "받는 곳").replace("b_1", "b_y"),
        ),
        (other.into(), raw.into()),
    ]);
    repo.commit(now.commit.as_deref(), &docs, Author::Manual, "셋")
        .unwrap();
    s.start_counting("3600");
    s.call("GET", "/api/home", None);
    s.clear_git_log();
    let look = |s: &Server| {
        assert_eq!(s.call("GET", "/api/home", None).0, 200);
        assert_eq!(s.call("GET", "/api/pages/p_a", None).0, 200);
        assert_eq!(s.call("GET", "/api/search?q=고침", None).0, 200);
    };

    // 페이지를 떠나며 커밋
    s.write("고침");
    assert_eq!(s.call("POST", "/api/pages/p_a/leave", None).0, 200);
    look(&s);
    // 남긴 편집을 커밋하고 다른 페이지로 보내는 묶음을 바로 커밋
    s.write("또 고침");
    let b = s.block();
    let send = json!({ "ops": [{ "op": "send", "id": b["id"], "to": "p_y" }] });
    let (status, v) = s.call("POST", "/api/pages/p_a/ops", Some(send));
    assert_eq!(status, 200, "{v}");
    look(&s);
    assert_eq!(s.pending(), 0);
    assert_eq!(s.full_reads(), Vec::<String>::new());
    assert_eq!(
        s.log(),
        [
            "manual|글 외 1: 고침",
            "manual|글: 고침",
            "manual|글: 고침",
            "manual|셋",
            "manual|처음"
        ]
    );
    let y = s.repo().snapshot().unwrap().docs[to].text.clone();
    assert!(y.contains("또 고침") && y.contains("b_1"));
    assert!(!s.committed().contains("b_1"));
    // 건드리지 않은 문서는 글자 하나도 바뀌지 않는다
    assert_eq!(s.repo().snapshot().unwrap().docs[other].text, raw);

    // 커밋하며 둔 문서는 저장소에서 다시 읽은 것과 같다
    let rev = |s: &Server, path: &str| s.call("GET", path, None).1["rev"].clone();
    let home = rev(&s, "/api/home");
    let a = rev(&s, "/api/pages/p_a");
    let y = rev(&s, "/api/pages/p_y");
    s.kill();
    s.start_counting("1");
    assert_eq!(rev(&s, "/api/home"), home);
    assert_eq!(rev(&s, "/api/pages/p_a"), a);
    assert_eq!(rev(&s, "/api/pages/p_y"), y);

    // 편집이 멈춰 커밋해도 같다
    s.clear_git_log();
    s.write_on("p_y", "멈춤");
    until("커밋", || (s.log().len() == 6).then_some(()));
    until("비우기", || (s.pending() == 0).then_some(()));
    look(&s);
    assert_eq!(s.full_reads(), Vec::<String>::new());
    assert_eq!(s.log()[0], "manual|받는 곳: 고침");
}

#[test]
fn idle_edits_are_committed() {
    let mut s = Server::new("idle");
    s.start("1");
    for i in 0..4 {
        s.write(&format!("글 {i}"));
        std::thread::sleep(Duration::from_millis(400));
        // 멈추기 전에는 커밋하지 않는다
        assert_eq!(s.log().len(), 1, "{i}");
    }
    until("커밋", || (s.log().len() == 2).then_some(()));
    assert!(s.committed().contains("글 3"));
    until("비우기", || (s.pending() == 0).then_some(()));
    assert_eq!(s.block()["c"], json!(["글 3"]));

    // 꺼지기 전에 남은 것도 다시 켜지면 커밋한다
    s.kill();
    s.start("3600");
    s.write("마지막");
    s.kill();
    s.start("1");
    until("커밋", || (s.log().len() == 3).then_some(()));
    assert!(s.committed().contains("마지막"));
}

#[test]
fn a_commit_cut_short_is_not_made_twice() {
    let mut s = Server::new("cut");
    s.start("3600");
    s.write("고침");
    s.kill();
    // 커밋까지 하고 남긴 편집을 지우기 전에 꺼졌다
    let repo = s.repo();
    let now = repo.snapshot().unwrap();
    let db = rusqlite::Connection::open(s.dir.join("donote.db")).unwrap();
    let text: String = db
        .query_row("SELECT text FROM pending", [], |r| r.get(0))
        .unwrap();
    drop(db);
    let docs = Docs::from([(PATH.into(), text)]);
    repo.commit(now.commit.as_deref(), &docs, Author::Manual, "글: 고침")
        .unwrap();
    s.start("1");
    until("비우기", || (s.pending() == 0).then_some(()));
    assert_eq!(s.log(), ["manual|글: 고침", "manual|처음"]);
    assert_eq!(s.block()["c"], json!(["고침"]));
}

#[test]
fn open_sockets_do_not_hold_the_server() {
    let mut s = Server::new("socket");
    s.start("3600");
    s.write("고침");
    let open = || {
        let mut c = TcpStream::connect(("127.0.0.1", s.port)).unwrap();
        c.set_read_timeout(Some(WAIT)).unwrap();
        let head = format!(
            "GET /api/socket HTTP/1.1\r\nHost: x\r\nOrigin: http://x\r\nCookie: {}\r\nConnection: Upgrade\r\nUpgrade: websocket\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\n\r\n",
            s.cookie
        );
        c.write_all(head.as_bytes()).unwrap();
        let mut b = [0];
        c.read_exact(&mut b).unwrap();
        c
    };
    let mut sockets = [open(), open(), open()];
    let mut child = s.child.take().unwrap();
    let start = Instant::now();
    // SAFETY: 이 시험이 띄운 프로세스다
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let status = until("끝남", || child.try_wait().unwrap());
    assert!(status.success());
    assert!(start.elapsed() < Duration::from_secs(5));
    let mut out = vec![];
    sockets[0].read_to_end(&mut out).unwrap();
    // 마지막은 닫는다는 프레임(1001)이다
    assert!(out.ends_with(&[0x88, 2, 0x03, 0xe9]), "{out:?}");
    s.start("3600");
    assert_eq!(s.block()["c"], json!(["고침"]));
}
