//! Pensieve 제안 승인과 반려: 계층의 주인 누구든 정하고, 정한 주인이 남는다.
//! 주인이 아닌 계정은 정하지 못하고, 끝난 제안은 다른 주인도 다시 정하지 못한다(반려한 것의 다시 승인은 된다)
use donote_backend::bootstrap;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::pensieve::store::{self, Error, Who};
use donote_backend::pensieve::today;
use serde_json::{Value, json};

fn ok(r: store::Result<Value>) -> Value {
    match r {
        Ok(v) => v,
        Err(Error::Bad(m)) => panic!("{m}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

/// 거절된 쓰기의 글
fn refused(r: store::Result<Value>) -> String {
    match r {
        Err(Error::Bad(m)) => m,
        Ok(v) => panic!("거절돼야 한다: {v}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

fn user(name: &str) -> i64 {
    let c = db::conn();
    db::run(
        &c,
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![name, password::hash_sync("secret-pw"), name],
    )
    .unwrap();
    id_of(&c, name)
}

fn id_of(c: &rusqlite::Connection, name: &str) -> i64 {
    db::get(c, "SELECT id FROM users WHERE username = ?", params![name])
        .unwrap()
        .and_then(|r| db::int(&r, "id"))
        .unwrap()
}

/// 전체 기억 새로 쓰기 제안을 올리고 제안 id 를 준다
fn propose(user: i64, title: &str) -> String {
    let v = ok(store::write(
        &db::conn(),
        Who { user, key: None },
        &json!({
            "kind": "rule",
            "subtype": "default",
            "title": title,
            "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
            "areas": ["tools"],
            "keys": ["승인시험", "approve", "시험"],
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
            "props": { "layer": "all" },
        }),
        today(),
    ));
    v["proposal"]
        .as_str()
        .unwrap_or_else(|| panic!("제안이 돼야 한다: {v}"))
        .to_string()
}

/// 제안의 상태와 정한 계정
fn state(pid: &str) -> (String, Option<i64>) {
    let r = db::get(
        &db::conn(),
        "SELECT status, decided_by FROM pv_proposals WHERE id = ?",
        params![pid],
    )
    .unwrap()
    .unwrap();
    (
        db::text(&r, "status").unwrap().to_string(),
        db::int(&r, "decided_by"),
    )
}

fn approve(user: i64, pid: &str) -> store::Result<Value> {
    store::approve(&db::conn(), user, pid, None, today())
}

fn reject(user: i64, pid: &str) -> store::Result<Value> {
    store::reject(&db::conn(), user, pid, Some("시험 반려"))
}

/// 앱에 계정 지우기가 없으므로 DB 에서 직접 지운다. Pensieve 밖에서 계정을 가리키는 줄은 먼저 지운다
fn delete_user(user: i64) -> db::Result<()> {
    let c = db::conn();
    for t in ["notices", "visits", "push_subscriptions", "mcp_keys"] {
        db::run(
            &c,
            &format!("DELETE FROM {t} WHERE user_id = ?"),
            params![user],
        )?;
    }
    db::run(&c, "DELETE FROM users WHERE id = ?", params![user])?;
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_approve() {
    let dir = std::env::temp_dir().join(format!("donote-pv-approve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = id_of(&db::conn(), "boss");
    let cleo = user("cleo");
    let amy = user("amy");
    let dan = user("dan");
    db::run(
        &db::conn(),
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES ('all', ?, 'owner', '2026-12-17T00:00:00')",
        params![cleo],
    )
    .unwrap();

    // 주인이 둘이면 제안 결과가 두 주인을 모두 이름으로 알린다
    let v = ok(store::write(
        &db::conn(),
        Who {
            user: amy,
            key: None,
        },
        &json!({
            "kind": "rule", "subtype": "default", "title": "승인시험 안내 글",
            "body": [{ "t": "text", "c": ["본문"] }], "areas": ["tools"], "keys": ["승인시험", "approve", "안내"],
            "sources": [{ "kind": "conversation" }], "basis": "user", "props": { "layer": "all" },
        }),
        today(),
    ));
    let note = v["note"].as_str().unwrap();
    assert!(note.contains("boss, cleo"), "{note}");

    // 주인이 아닌 계정은 승인도 반려도 못 한다. 제안한 계정 자신도 마찬가지다
    let p1 = propose(amy, "승인시험 첫 제안");
    for who in [amy, dan] {
        refused(approve(who, &p1));
        refused(reject(who, &p1));
    }
    assert_eq!(state(&p1), ("pending".into(), None));

    // 둘째 주인이 승인하면 그 주인이 남고, 첫 주인은 다시 승인도 반려도 못 한다
    let v = ok(approve(cleo, &p1));
    let made = v["id"].as_str().unwrap().to_string();
    assert_eq!(state(&p1), ("approved".into(), Some(cleo)));
    assert!(refused(approve(boss, &p1)).contains("이미 끝난"));
    assert!(refused(reject(boss, &p1)).contains("이미 끝난"));
    refused(reject(cleo, &p1));
    assert_eq!(state(&p1), ("approved".into(), Some(cleo)));
    // 승인으로 쓴 기억의 작성자는 그대로 제안한 계정이다
    let a = db::get(
        &db::conn(),
        "SELECT author_id FROM pv_entries WHERE id = ?",
        params![&made],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::int(&a, "author_id"), Some(amy));

    // 첫 주인이 반려하면 그 주인이 남고, 다른 주인은 다시 반려하지 못한다. 제안한 계정은 거두지 못한다
    let p2 = propose(amy, "승인시험 둘째 제안");
    ok(reject(boss, &p2));
    assert_eq!(state(&p2), ("rejected".into(), Some(boss)));
    assert!(refused(reject(cleo, &p2)).contains("이미 끝난"));
    refused(store::withdraw(&db::conn(), amy, &p2));
    // 반려한 제안의 다시 승인은 어느 주인이나 하고, 정한 계정이 그 주인으로 바뀐다
    ok(approve(cleo, &p2));
    assert_eq!(state(&p2), ("approved".into(), Some(cleo)));
    refused(approve(boss, &p2));

    // 거둔 제안은 정한 주인이 없고, 주인도 정하지 못한다
    let p3 = propose(amy, "승인시험 거둘 제안");
    ok(store::withdraw(&db::conn(), amy, &p3));
    assert_eq!(state(&p3), ("withdrawn".into(), None));
    refused(approve(boss, &p3));
    refused(reject(cleo, &p3));

    // 두 주인이 같은 제안을 함께 승인하면 하나만 된다
    let p4 = propose(amy, "승인시험 함께 승인");
    let both: Vec<_> = [boss, cleo]
        .into_iter()
        .map(|o| {
            let pid = p4.clone();
            std::thread::spawn(move || approve(o, &pid).is_ok())
        })
        .collect();
    let done = both
        .into_iter()
        .map(|t| t.join().unwrap())
        .filter(|x| *x)
        .count();
    assert_eq!(done, 1);
    let (st, by) = state(&p4);
    assert_eq!(st, "approved");
    assert!(by == Some(boss) || by == Some(cleo));
    assert_eq!(
        db::get(
            &db::conn(),
            "SELECT COUNT(*) AS n FROM pv_entries WHERE title = '승인시험 함께 승인'",
            params![],
        )
        .unwrap()
        .and_then(|r| db::int(&r, "n")),
        Some(1)
    );

    // 화면: 상세와 목록에 정한 계정의 이름
    let d = ok(store::screen_proposal(&db::conn(), amy, &p1, today()).map(|v| v.unwrap()));
    assert_eq!(d["decided_by"], "cleo");
    let d = ok(store::screen_proposal(&db::conn(), dan, &p1, today()).map(|v| json!(v)));
    assert!(d.is_null(), "주인도 제안한 계정도 아니면 보지 못한다");
    let list = ok(store::screen_proposals(&db::conn(), amy));
    let row = list["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == p1.as_str())
        .unwrap();
    assert_eq!(row["decided_by"], "cleo");
    let p5 = propose(amy, "승인시험 기다리는 제안");
    let list = ok(store::screen_proposals(&db::conn(), cleo));
    let row = list["proposals"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == p5.as_str())
        .unwrap();
    assert!(row["decided_by"].is_null());

    // 백업의 제안 줄에 정한 계정이 실린다
    let files = store::export(&db::conn()).ok().unwrap();
    let mine = &files[&format!("u{amy}/proposals.jsonl")];
    assert!(mine.contains(&format!("\"decided_by\":{cleo}")), "{mine}");

    // 정한 주인 계정을 지워도(다른 주인이 남음) 제안은 남고 정한 계정만 비워진다
    delete_user(cleo).unwrap();
    assert_eq!(state(&p1), ("approved".into(), None));

    let _ = std::fs::remove_dir_all(&dir);
}
