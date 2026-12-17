//! Pensieve 소유와 작성자: 계층 기억의 오너는 계층이고, 쓴 계정은 따로 남는다.
//! 계정을 지워도 계층 기억과 그 이력은 남고, 오너를 넘겨도 이력과 고치기가 이어진다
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

fn who(user: i64) -> Who {
    Who { user, key: None }
}

fn args(title: &str, layer: Option<&str>) -> Value {
    let mut v = json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": ["소유시험", "owner", "시험"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    if let Some(l) = layer {
        v["props"] = json!({ "layer": l });
    }
    v
}

fn write(user: i64, v: &Value) -> Value {
    ok(store::write(&db::conn(), who(user), v, today()))
}

fn row(id: &str) -> db::Row {
    db::get(
        &db::conn(),
        "SELECT user_id, author_id, layer, rev FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .unwrap_or_else(|| panic!("{id} 가 없다"))
}

fn n(sql: &str, id: &str) -> i64 {
    db::get(&db::conn(), sql, params![id])
        .unwrap()
        .and_then(|r| db::int(&r, "n"))
        .unwrap()
}

fn history(user: i64, id: &str) -> usize {
    ok(store::get(
        &db::conn(),
        who(user),
        &json!({ "id": id }),
        today(),
    ))["history"]
        .as_array()
        .unwrap()
        .len()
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
async fn pensieve_owner() {
    let dir = std::env::temp_dir().join(format!("donote-pv-owner-{}", std::process::id()));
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
    let ben = user("ben");

    // 오너가 바로 쓴 계층 기억: 줄에는 오너가 없고 쓴 계정이 남는다
    let direct = write(boss, &args("소유시험 오너가 쓴 전체", Some("all")));
    let direct = direct["id"].as_str().unwrap().to_string();
    let r = row(&direct);
    assert_eq!(db::int(&r, "user_id"), None);
    assert_eq!(db::int(&r, "author_id"), Some(boss));

    // 제안을 승인한 기억: 쓴 계정은 제안한 계정, 이력의 낸 계정도 제안한 계정
    let p = write(amy, &args("소유시험 에이미가 제안한 전체", Some("all")));
    let pid = p["proposal"].as_str().unwrap().to_string();
    let v = ok(store::approve(&db::conn(), boss, &pid, None, today()));
    let proposed = v["id"].as_str().unwrap().to_string();
    let r = row(&proposed);
    assert_eq!(db::int(&r, "user_id"), None);
    assert_eq!(db::int(&r, "author_id"), Some(amy));
    assert_eq!(
        n(
            "SELECT COUNT(*) AS n FROM pv_history WHERE entry_id = ? AND by_id IS NOT NULL AND user_id IS NULL AND layer = 'all'",
            &proposed
        ),
        1
    );
    let by = db::get(
        &db::conn(),
        "SELECT by_id FROM pv_history WHERE entry_id = ?",
        params![&proposed],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::int(&by, "by_id"), Some(amy));

    // 개인 기억은 user_id 가 오너이고 쓴 계정도 같다
    let mine = write(ben, &args("소유시험 벤의 개인", None));
    let mine = mine["id"].as_str().unwrap().to_string();
    let r = row(&mine);
    assert_eq!(db::int(&r, "user_id"), Some(ben));
    assert_eq!(db::int(&r, "author_id"), Some(ben));

    // 오너가 계층 기억을 고치면 이력이 이어진다
    let rev = db::int(&row(&direct), "rev").unwrap();
    let mut up = json!({ "id": &direct, "rev": rev, "title": "소유시험 오너가 고친 전체" });
    write(boss, &up);
    assert_eq!(history(boss, &direct), 2);
    assert_eq!(
        history(ben, &direct),
        2,
        "다른 계정도 계층 기억의 이력을 본다"
    );

    // 계정을 지우면 그 계정의 개인 기억만 사라지고, 쓴 계층 기억과 이력은 남는다
    delete_user(amy).unwrap();
    let r = row(&proposed);
    assert_eq!(db::int(&r, "author_id"), None);
    assert_eq!(history(ben, &proposed), 1);
    delete_user(ben).unwrap();
    assert!(
        db::get(
            &db::conn(),
            "SELECT 1 AS n FROM pv_entries WHERE id = ?",
            params![&mine]
        )
        .unwrap()
        .is_none()
    );
    assert_eq!(
        n(
            "SELECT COUNT(*) AS n FROM pv_history WHERE entry_id = ?",
            &mine
        ),
        0
    );
    // 계층의 마지막 오너는 지울 수 없다
    assert!(delete_user(boss).is_err());

    // 주인은 여럿일 수 있다(지금은 DB 에서만 더함): 둘 다 바로 고치고, 이력은 이어진다
    let cleo = user("cleo");
    db::run(
        &db::conn(),
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES ('all', ?, 'owner', '2026-12-17T00:00:00')",
        params![cleo],
    )
    .unwrap();
    assert!(store::owns_all(&db::conn(), cleo).ok().unwrap());
    assert!(store::owns_all(&db::conn(), boss).ok().unwrap());
    let rev = db::int(&row(&direct), "rev").unwrap();
    up = json!({ "id": &direct, "rev": rev, "title": "소유시험 둘째 오너가 고친 전체" });
    let v = write(cleo, &up);
    assert!(v.get("proposal").is_none(), "둘째 오너도 바로 고친다: {v}");
    let rev = db::int(&row(&direct), "rev").unwrap();
    up = json!({ "id": &direct, "rev": rev, "title": "소유시험 첫 오너가 다시 고친 전체" });
    let v = write(boss, &up);
    assert!(v.get("proposal").is_none(), "{v}");
    assert_eq!(history(cleo, &direct), 4);
    // 다른 오너가 남아 있으면 지울 수 있고, 계층 기억은 남는다
    delete_user(boss).unwrap();
    assert_eq!(db::int(&row(&direct), "author_id"), None);
    assert_eq!(history(cleo, &direct), 4);
    assert_eq!(store::own_layer(&db::conn(), "boss").unwrap(), Some(cleo));
    // 마지막 오너는 지울 수 없다
    assert!(delete_user(cleo).is_err());

    // 백업: 계층 기억은 계층 폴더로, 개인 폴더에는 개인 기억만
    let mine = write(cleo, &args("소유시험 클레오의 개인", None));
    let mine = mine["id"].as_str().unwrap().to_string();
    let files = store::export(&db::conn()).ok().unwrap();
    let all = &files["all/entries.jsonl"];
    assert!(all.contains(&direct) && all.contains(&proposed), "{all}");
    assert!(!all.contains(&mine));
    assert!(files["all/history.jsonl"].contains(&direct));
    assert!(files["all/members.jsonl"].contains(&format!("\"user_id\":{cleo}")));
    let own = &files[&format!("u{cleo}/entries.jsonl")];
    assert!(own.contains(&mine) && !own.contains(&direct), "{own}");
    assert!(!files.keys().any(|k| k.starts_with(&format!("u{boss}/"))));

    let _ = std::fs::remove_dir_all(&dir);
}
