//! Pensieve 전체 계층의 기본 규칙 채우기: 전체에 안의 규칙이 없으면 setup.json 으로 오너 계정에 채우고,
//! 계정마다 남은 옛 설정 복사본은 같은 번호의 전체 규칙이 맡으므로 내린다
use donote_backend::bootstrap;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::pensieve::store::{self, Error, Who};
use donote_backend::pensieve::{after_days, today};
use serde_json::{Value, json};

fn ok(r: store::Result<Value>) -> Value {
    match r {
        Ok(v) => v,
        Err(Error::Bad(m)) => panic!("{m}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

fn user(name: &str) -> i64 {
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![name, password::hash_sync("secret-pw"), name],
    )
    .unwrap();
    id_of(name)
}

fn id_of(name: &str) -> i64 {
    db::get(
        &db::conn(),
        "SELECT id FROM users WHERE username = ?",
        params![name],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "id"))
    .unwrap()
}

/// 옛 처음 설정이 계정에 복사해 둔 안의 규칙과 같은 모양
fn copy(user: i64, key: &str, title: &str) -> String {
    let v = ok(store::write(
        &db::conn(),
        Who { user, key: None },
        &json!({
            "kind": "rule",
            "subtype": "must",
            "title": title,
            "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
            "areas": ["tools"],
            "keys": ["pensieve", "펜시브", "복사본"],
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
            "props": { "setup": key },
        }),
        today(),
    ));
    v["id"].as_str().unwrap().to_string()
}

/// (status, layer, user_id)
fn entry(id: &str) -> (String, String, i64) {
    let r = db::get(
        &db::conn(),
        "SELECT status, layer, user_id FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .unwrap();
    (
        db::text(&r, "status").unwrap().to_string(),
        db::text(&r, "layer").unwrap().to_string(),
        db::int(&r, "user_id").unwrap(),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_seed() {
    let dir = std::env::temp_dir().join(format!("donote-pv-seed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        // 시작할 때 채우지 않고, 옛 복사본을 만든 뒤 손으로 부른다
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = id_of("boss");
    let alice = user("alice");
    let total = || {
        db::get(
            &db::conn(),
            "SELECT COUNT(*) AS n FROM pv_entries WHERE layer = 'all'",
            params![],
        )
        .unwrap()
        .and_then(|r| db::int(&r, "n"))
        .unwrap()
    };
    assert_eq!(total(), 0, "끄면 시작할 때 채우지 않는다");

    let boss_copy = copy(boss, "d1", "오너의 옛 읽기 규칙");
    let alice_copy = copy(alice, "d7", "다른 계정의 옛 권한 규칙");
    let alice_old = copy(alice, "d2", "이미 내린 옛 복사본");
    ok(store::retire(
        &db::conn(),
        Who {
            user: alice,
            key: None,
        },
        &json!({ "id": alice_old, "reason": "먼저 내림" }),
        today(),
    ));
    let alice_own = ok(store::write(
        &db::conn(),
        Who {
            user: alice,
            key: None,
        },
        &json!({
            "kind": "rule",
            "subtype": "default",
            "title": "손으로 쓴 개인 안의 규칙",
            "body": [{ "t": "text", "c": ["개인 덧붙이기"] }],
            "areas": ["tools"],
            "keys": ["pensieve", "펜시브", "덧붙이기"],
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
        }),
        today(),
    ))["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 채우기: 기본 규칙 11개가 오너 계정의 전체 기억으로 생긴다
    let v = ok(store::seed_all(&db::conn(), today()));
    assert_eq!(v, json!({ "created": 11, "retired": 2 }));
    assert_eq!(total(), 11);
    let rows = db::all(
        &db::conn(),
        "SELECT * FROM pv_entries WHERE layer = 'all' ORDER BY created_at, id",
        params![],
    )
    .unwrap();
    let template: Value = serde_json::from_str(include_str!("../src/pensieve/setup.json")).unwrap();
    let due = after_days(today(), 365);
    for r in &rows {
        assert_eq!(db::int(r, "user_id"), None);
        assert_eq!(db::int(r, "author_id"), Some(boss));
        assert_eq!(db::text(r, "status"), Some("valid"));
        assert_eq!(db::text(r, "subtype"), Some("must"));
        assert_eq!(db::text(r, "basis"), Some("user"));
        assert_eq!(db::text(r, "review_due"), Some(due.as_str()));
        let props: Value = serde_json::from_str(db::text(r, "props").unwrap()).unwrap();
        let key = props["setup"].as_str().unwrap();
        let t = template["rules"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["key"] == key)
            .unwrap();
        assert_eq!(db::text(r, "title"), t["title"].as_str());
        assert_eq!(props.get("phase"), t.get("phase"), "{key}");
        let security = db::int(r, "security") == Some(1);
        assert_eq!(security, key == "d7" || key == "d10", "{key}");
    }
    let all_of = |key: &str| {
        rows.iter()
            .find(|r| {
                db::text(r, "props")
                    .unwrap()
                    .contains(&format!("\"{key}\""))
            })
            .map(|r| db::text(r, "id").unwrap().to_string())
            .unwrap()
    };

    // 옛 복사본: 오너 것은 대체되고, 다른 계정 것은 까닭만 적혀 내린다. 손으로 쓴 것과 이미 내린 것은 그대로
    assert_eq!(entry(&boss_copy).0, "superseded");
    let link = db::get(
        &db::conn(),
        "SELECT src FROM pv_links WHERE dst = ? AND rel = 'supersedes'",
        params![&boss_copy],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::text(&link, "src"), Some(all_of("d1").as_str()));
    assert_eq!(entry(&alice_copy).0, "retired");
    let why = db::get(
        &db::conn(),
        "SELECT reason FROM pv_history WHERE entry_id = ? AND action = 'retire'",
        params![&alice_copy],
    )
    .unwrap()
    .unwrap();
    assert!(
        db::text(&why, "reason").unwrap().contains(&all_of("d7")),
        "까닭에 맡은 전체 규칙이 적힌다"
    );
    assert_eq!(entry(&alice_old).0, "retired");
    assert_eq!(entry(&alice_own).0, "valid");

    // 다시 불러도 아무것도 하지 않는다. 전체 안의 규칙을 모두 내려도 다시 채우지 않는다
    assert_eq!(
        ok(store::seed_all(&db::conn(), today())),
        json!({ "created": 0, "retired": 0 })
    );
    for r in &rows {
        ok(store::retire(
            &db::conn(),
            Who {
                user: boss,
                key: None,
            },
            &json!({ "id": db::text(r, "id").unwrap(), "reason": "시험" }),
            today(),
        ));
    }
    assert_eq!(
        ok(store::seed_all(&db::conn(), today())),
        json!({ "created": 0, "retired": 0 })
    );
    assert_eq!(total(), 11);
}
