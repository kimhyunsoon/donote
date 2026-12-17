//! Pensieve 계층 기억 내리기: 계정마다 끄지 않고, 주인이 내릴 때만 모든 계정에서 빠진다.
//! 주인이 아닌 계정의 내리기는 must 든 default 든 내리기 제안이 되고, 정하기 전에는 아무에게서도 빠지지 않는다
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

fn refused(r: store::Result<Value>) -> String {
    match r {
        Err(Error::Bad(m)) => m,
        Ok(v) => panic!("거절돼야 한다: {v}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

fn who(user: i64) -> Who {
    Who { user, key: None }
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

/// 주인이 전체 계층에 바로 쓴 규칙
fn all_rule(owner: i64, title: &str, subtype: &str) -> String {
    let v = ok(store::write(
        &db::conn(),
        who(owner),
        &json!({
            "kind": "rule",
            "subtype": subtype,
            "title": title,
            "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
            "areas": ["tools"],
            "keys": ["내리기시험", "retire", "시험"],
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
            "props": { "layer": "all" },
        }),
        today(),
    ));
    v["id"].as_str().unwrap().to_string()
}

fn retire(user: i64, id: &str) -> Value {
    ok(store::retire(
        &db::conn(),
        who(user),
        &json!({ "id": id, "reason": "이 계정에는 맞지 않음" }),
        today(),
    ))
}

/// 찾기, get, 시작 묶음 셋 모두에서 보이는지
fn sees(user: i64, id: &str) -> bool {
    let found = ok(store::search(
        &db::conn(),
        who(user),
        &json!({ "query": "내리기시험", "limit": 100 }),
        today(),
    ))["results"]
        .to_string()
        .contains(id);
    let got = store::get(&db::conn(), who(user), &json!({ "id": id }), today())
        .map(|v| v["status"] == "valid")
        .unwrap_or(false);
    let start = ok(store::start(&db::conn(), who(user), None, today()))["global"]
        .to_string()
        .contains(id);
    assert_eq!(found, got, "찾기와 get 이 다르다: {user} {id}");
    assert_eq!(found, start, "찾기와 시작 묶음이 다르다: {user} {id}");
    found
}

fn status(id: &str) -> String {
    db::get(
        &db::conn(),
        "SELECT status FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .and_then(|r| db::text(&r, "status").map(String::from))
    .unwrap()
}

fn proposal(pid: &str) -> (String, String) {
    let r = db::get(
        &db::conn(),
        "SELECT status, action FROM pv_proposals WHERE id = ?",
        params![pid],
    )
    .unwrap()
    .unwrap();
    (
        db::text(&r, "status").unwrap().to_string(),
        db::text(&r, "action").unwrap().to_string(),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_retire() {
    let dir = std::env::temp_dir().join(format!("donote-pv-retire-{}", std::process::id()));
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
    let amy = user("amy");
    let dan = user("dan");
    let everyone = [boss, amy, dan];

    let soft = all_rule(boss, "내리기시험 기본 규칙", "default");
    let hard = all_rule(boss, "내리기시험 지킬 규칙", "must");
    for u in everyone {
        assert!(sees(u, &soft) && sees(u, &hard), "{u}");
    }

    // 일반 계정의 내리기는 default 든 must 든 내리기 제안이고, 정하기 전에는 아무에게서도 빠지지 않는다
    let v = retire(amy, &soft);
    let p_soft = v["proposal"].as_str().unwrap().to_string();
    assert_eq!(v["action"], "retire");
    assert!(
        v["note"]
            .as_str()
            .unwrap()
            .contains("모든 계정에서 내려져요"),
        "{v}"
    );
    let v = retire(amy, &hard);
    let p_hard = v["proposal"].as_str().unwrap().to_string();
    assert_eq!(v["action"], "retire");
    for u in everyone {
        assert!(
            sees(u, &soft) && sees(u, &hard),
            "제안만으로 빠지지 않는다: {u}"
        );
    }
    assert_eq!(status(&soft), "valid");
    // 같은 계정이 다시 내리면 기다리는 제안을 돌려준다
    let v = retire(amy, &soft);
    assert_eq!(v["proposal"], p_soft.as_str());
    assert!(v["note"].as_str().unwrap().contains("이미 기다리고"), "{v}");
    // 다른 일반 계정의 같은 내리기도 기다리는 제안 하나를 돌려준다
    assert_eq!(retire(dan, &soft)["proposal"], p_soft.as_str());
    // 다른 제안(기한 연장)은 따로 쌓인다
    let p_dan = ok(store::extend(
        &db::conn(),
        who(dan),
        &json!({ "id": soft, "reason": "시험" }),
        today(),
    ))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    assert_ne!(p_dan, p_soft);

    // 일반 계정은 내리기 제안을 승인하지 못한다
    let e = refused(store::approve(&db::conn(), dan, &p_soft, None, today()));
    assert!(e.contains("제안이 없어요"), "{e}");
    assert_eq!(proposal(&p_soft).0, "pending");

    // 주인이 반려하면 그대로 보인다
    ok(store::reject(&db::conn(), boss, &p_hard, None));
    assert_eq!(proposal(&p_hard).0, "rejected");
    for u in everyone {
        assert!(sees(u, &hard), "{u}");
    }

    // 주인이 승인하면 모든 계정에서 빠진다
    ok(store::approve(&db::conn(), boss, &p_soft, None, today()));
    assert_eq!(status(&soft), "retired");
    for u in everyone {
        assert!(!sees(u, &soft), "{u}");
    }
    // 같은 기억의 남은 제안은 승인할 수 없고 반려할 수 있다
    let e = refused(store::approve(&db::conn(), boss, &p_dan, None, today()));
    assert!(e.contains("내린 기억"), "{e}");
    assert_eq!(proposal(&p_dan).0, "pending");
    // 화면도 승인을 막는다
    let v = store::screen_proposal(&db::conn(), boss, &p_dan, today())
        .ok()
        .flatten()
        .unwrap();
    assert_eq!(v["can_approve"], false, "{v}");
    assert_eq!(v["can_reject"], true, "{v}");
    ok(store::reject(&db::conn(), boss, &p_dan, None));
    // 내린 기억을 다시 내리면 제안이 아니라 거절이다
    let e = refused(store::retire(
        &db::conn(),
        who(amy),
        &json!({ "id": soft, "reason": "시험" }),
        today(),
    ));
    assert!(e.contains("이미 내린 기억"), "{e}");

    // 주인의 내리기는 제안 없이 바로 모든 계정에서 빠진다
    let v = ok(store::retire(
        &db::conn(),
        who(boss),
        &json!({ "id": hard, "reason": "시험" }),
        today(),
    ));
    assert!(v["proposal"].is_null(), "{v}");
    for u in everyone {
        assert!(!sees(u, &hard), "{u}");
    }

    // 옛 끄기 표와 끄기 제안이 있는 DB: 기동 때 표를 지우고, 정하지 않은 끄기 제안은 내리기 제안이 된다
    let keep = all_rule(boss, "내리기시험 옛 끄기 대상", "default");
    let c = db::conn();
    db::exec(
        &c,
        "CREATE TABLE pv_off (user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, \
         entry_id TEXT NOT NULL REFERENCES pv_entries(id) ON DELETE CASCADE, proposal TEXT NOT NULL, \
         at TEXT NOT NULL, PRIMARY KEY (user_id, entry_id))",
    )
    .unwrap();
    for (pid, st) in [
        ("p_oldwait", "pending"),
        ("p_oldno", "rejected"),
        ("p_oldyes", "approved"),
    ] {
        db::run(
            &c,
            "INSERT INTO pv_proposals (id, layer, user_id, action, entry_id, base_rev, payload, status, created_at) \
             VALUES (?, 'all', ?, 'off', ?, 1, '{}', ?, '2026-12-17 10:00')",
            params![pid, amy, &keep, st],
        )
        .unwrap();
    }
    db::run(
        &c,
        "INSERT INTO pv_off (user_id, entry_id, proposal, at) VALUES (?, ?, 'p_oldyes', '2026-12-17 10:00')",
        params![amy, &keep],
    )
    .unwrap();
    drop(c);
    donote_backend::db::migrate().unwrap();
    assert!(db::columns(&db::conn(), "pv_off").unwrap().is_empty());
    assert_eq!(proposal("p_oldwait"), ("pending".into(), "retire".into()));
    assert_eq!(proposal("p_oldno"), ("rejected".into(), "retire".into()));
    assert_eq!(proposal("p_oldyes"), ("approved".into(), "off".into()));
    assert!(sees(amy, &keep), "끈 줄이 있던 계정에도 다시 보인다");
    // 다시 돌려도 바뀌지 않는다
    donote_backend::db::migrate().unwrap();
    assert_eq!(proposal("p_oldwait"), ("pending".into(), "retire".into()));
    // 바뀐 제안은 내리기로 승인된다
    ok(store::approve(
        &db::conn(),
        boss,
        "p_oldwait",
        None,
        today(),
    ));
    assert_eq!(status(&keep), "retired");

    let _ = std::fs::remove_dir_all(&dir);
}
