//! Pensieve 계층: 전체 기억은 모든 계정이 읽고, 끈 계정에서만 빠지고, 주인만 고친다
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
        Ok(v) => panic!("성공하면 안 된다: {v}"),
        Err(Error::Bad(m)) => m,
        Err(_) => panic!("거절 문장이어야 한다"),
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

/// 규칙 하나를 쓰고 id 를 돌려준다
fn rule(user: i64, title: &str, keys: Value) -> String {
    let v = ok(store::write(
        &db::conn(),
        who(user),
        &json!({
            "kind": "rule",
            "subtype": "default",
            "title": title,
            "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
            "areas": ["tools"],
            "keys": keys,
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
        }),
        today(),
    ));
    v["id"].as_str().unwrap().to_string()
}

fn to_all(id: &str) {
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET layer = 'all' WHERE id = ?",
        params![id],
    )
    .unwrap();
}

/// 찾기 결과의 id 와 layer
fn seen(user: i64, query: &str) -> Vec<(String, String)> {
    let v = ok(store::search(
        &db::conn(),
        who(user),
        &json!({ "query": query, "limit": 100 }),
        today(),
    ));
    v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["id"].as_str().unwrap().to_string(),
                r["layer"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn ids(list: &[(String, String)]) -> Vec<&str> {
    list.iter().map(|x| x.0.as_str()).collect()
}

fn can_get(user: i64, id: &str) -> bool {
    store::get(&db::conn(), who(user), &json!({ "id": id }), today()).is_ok()
}

fn house(user: i64) -> Vec<String> {
    store::house_rules(&db::conn(), who(user), today())
        .ok()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

fn global(user: i64) -> Vec<String> {
    let v = ok(store::start(&db::conn(), who(user), None, today()));
    v["global"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

fn entry(id: &str) -> (i64, String, String) {
    let r = db::get(
        &db::conn(),
        "SELECT rev, status, title FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .unwrap();
    (
        db::int(&r, "rev").unwrap(),
        db::text(&r, "status").unwrap().to_string(),
        db::text(&r, "title").unwrap().to_string(),
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_layer() {
    let dir = std::env::temp_dir().join(format!("donote-pv-layer-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
    }
    let _app = bootstrap::app().await.unwrap();

    // 시작할 때 전체 계층의 주인이 정해진다
    let boss = id_of(&db::conn(), "boss");
    let layer = db::get(
        &db::conn(),
        "SELECT name, owner_id FROM pv_layers WHERE id = 'all'",
        params![],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::int(&layer, "owner_id"), Some(boss));
    let a = user("alice");
    let b = user("bob");
    // 이미 정했으면 다른 이름으로 불러도 바뀌지 않는다
    assert_eq!(store::own_layer(&db::conn(), "alice").unwrap(), Some(boss));

    let kw = json!(["계층시험", "layer", "시험"]);
    let all_house = rule(
        boss,
        "계층시험 전체 안의 규칙",
        json!(["pensieve", "계층시험", "layer"]),
    );
    let all_global = rule(boss, "계층시험 전체 전역 규칙", kw.clone());
    let boss_own = rule(boss, "계층시험 주인 개인 규칙", kw.clone());
    let alice_own = rule(a, "계층시험 앨리스 개인 규칙", kw.clone());
    let bob_own = rule(b, "계층시험 밥 개인 규칙", kw.clone());
    to_all(&all_house);
    to_all(&all_global);

    // 전체 기억은 세 계정 모두에게 보이고 layer 가 붙는다. 남의 개인 기억은 보이지 않는다
    let sa = seen(a, "계층시험");
    let sb = seen(b, "계층시험");
    let so = seen(boss, "계층시험");
    for (list, mine) in [(&sa, &alice_own), (&sb, &bob_own), (&so, &boss_own)] {
        let got = ids(list);
        assert!(got.contains(&all_house.as_str()), "{got:?}");
        assert!(got.contains(&all_global.as_str()), "{got:?}");
        assert!(got.contains(&mine.as_str()), "{got:?}");
        assert_eq!(got.len(), 3, "{got:?}");
        for (id, layer) in list.iter() {
            let want = if *id == all_house || *id == all_global {
                "all"
            } else {
                "personal"
            };
            assert_eq!(layer, want, "{id}");
        }
    }
    assert!(can_get(a, &all_global) && can_get(b, &all_global));
    for (u, id) in [
        (a, &bob_own),
        (a, &boss_own),
        (b, &alice_own),
        (boss, &alice_own),
    ] {
        assert!(!can_get(u, id), "{u} {id}");
    }
    let got = ok(store::get(
        &db::conn(),
        who(a),
        &json!({ "id": all_global }),
        today(),
    ));
    assert_eq!(got["layer"], "all");
    // 다른 계정도 전체 기억의 이력을 본다
    assert_eq!(got["history"][0]["action"], "create");
    assert!(got["history"][0]["key"].is_null());

    // 안의 규칙과 전역 규칙에도 전체 기억이 든다
    for u in [a, b, boss] {
        assert!(house(u).contains(&all_house), "{u}");
        assert!(global(u).contains(&all_global), "{u}");
    }
    assert!(!global(a).contains(&bob_own) && !global(a).contains(&boss_own));

    // 끈 전체 규칙은 그 계정에서만 빠진다
    db::run(
        &db::conn(),
        "INSERT INTO pv_off (user_id, entry_id, proposal, at) VALUES (?, ?, 'p_test', '2026-12-14 10:00')",
        params![a, &all_global],
    )
    .unwrap();
    assert!(!ids(&seen(a, "계층시험")).contains(&all_global.as_str()));
    assert!(!can_get(a, &all_global));
    assert!(!global(a).contains(&all_global));
    assert!(ids(&seen(b, "계층시험")).contains(&all_global.as_str()));
    assert!(ids(&seen(boss, "계층시험")).contains(&all_global.as_str()));
    assert!(global(b).contains(&all_global));
    assert!(house(a).contains(&all_house));

    // 주인이 아닌 계정은 전체 기억을 고치지도 내리지도 못한다
    let before = entry(&all_house);
    let c = db::conn();
    let e = refused(store::write(
        &c,
        who(b),
        &json!({ "id": all_house, "rev": 1, "title": "바꾼 제목" }),
        today(),
    ));
    assert!(e.contains("기억이 없어요"), "{e}");
    let e = refused(store::retire(
        &c,
        who(b),
        &json!({ "id": all_house, "reason": "시험" }),
        today(),
    ));
    assert!(e.contains("기억이 없어요"), "{e}");
    let e = refused(store::extend(
        &c,
        who(b),
        &json!({ "id": all_house, "reason": "시험" }),
        today(),
    ));
    assert!(e.contains("기억이 없어요"), "{e}");
    let e = refused(store::link(
        &c,
        who(b),
        &json!({ "add": [{ "rel": "related", "from": bob_own, "to": all_house }] }),
        today(),
    ));
    assert!(e.contains("기억이 없어요"), "{e}");
    drop(c);
    assert_eq!(entry(&all_house), before);
    let c = db::conn();
    let hist = db::get(
        &c,
        "SELECT COUNT(*) AS n FROM pv_history WHERE entry_id = ? OR user_id = ?",
        params![&all_house, b],
    )
    .unwrap()
    .unwrap();
    // 전체 기억을 만든 줄과 밥이 자기 규칙을 만든 줄뿐이다
    assert_eq!(db::int(&hist, "n"), Some(2));
    drop(c);

    // 주인은 그대로 고친다
    ok(store::write(
        &db::conn(),
        who(boss),
        &json!({ "id": all_house, "rev": 1, "title": "계층시험 전체 안의 규칙 고침" }),
        today(),
    ));
    assert_eq!(entry(&all_house).0, 2);
    let _ = std::fs::remove_dir_all(&dir);
}
