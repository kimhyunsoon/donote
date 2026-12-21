//! Pensieve 계층: 전체 기억은 모든 계정이 읽고, 끈 계정에서만 빠지고, 오너만 바로 고치며
//! 다른 계정의 쓰기는 제안으로 쌓여 오너가 승인하거나 반려한다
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

fn rule_args(title: &str, keys: Value) -> Value {
    json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": keys,
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    })
}

/// 규칙 하나를 쓰고 id 를 돌려준다
fn rule(user: i64, title: &str, keys: Value) -> String {
    let v = ok(store::write(
        &db::conn(),
        who(user),
        &rule_args(title, keys),
        today(),
    ));
    v["id"].as_str().unwrap().to_string()
}

fn to_all(id: &str) {
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET layer = 'all', user_id = NULL WHERE id = ?",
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
        // 빈 Pensieve 에서 시작한다. 기본 규칙 채우기는 pensieve_seed 시험이 본다
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let _app = bootstrap::app().await.unwrap();

    // 시작할 때 전체 계층의 오너가 정해진다
    let boss = id_of(&db::conn(), "boss");
    let layer = db::get(
        &db::conn(),
        "SELECT l.name, m.user_id AS owner_id FROM pv_layers l JOIN pv_members m ON m.layer = l.id AND m.role = 'owner' WHERE l.id = 'all'",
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
    let boss_own = rule(boss, "계층시험 오너 개인 규칙", kw.clone());
    let alice_own = rule(a, "계층시험 앨리스 개인 규칙", kw.clone());
    let bob_own = rule(b, "계층시험 밥 개인 규칙", kw.clone());
    to_all(&all_house);
    to_all(&all_global);
    // key pensieve 만 있는 전체 규칙은 안의 규칙이 아니고 전역 규칙으로 실린다. 오너가 표시하면 안의 규칙이다
    assert!(!house(a).contains(&all_house) && global(a).contains(&all_house));
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET props = json_set(props, '$.house', json('true')) WHERE id = ?",
        params![&all_house],
    )
    .unwrap();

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

    // 계층 기억은 계정마다 끄지 않는다
    assert!(
        db::columns(&db::conn(), "pv_off").unwrap().is_empty(),
        "pv_off 표가 남음"
    );

    // 오너는 props.layer all 로 전체 기억을 바로 쓴다. 규칙은 1년 기한이고 props 에 layer 는 남지 않는다
    let mut args = rule_args("계층시험 오너가 바로 쓴 전체 규칙", kw.clone());
    args["props"] = json!({ "layer": "all" });
    let v = ok(store::write(&db::conn(), who(boss), &args, today()));
    let direct = v["id"].as_str().unwrap().to_string();
    assert_eq!(v["review_due"], store_due(365));
    let got = ok(store::get(
        &db::conn(),
        who(b),
        &json!({ "id": direct }),
        today(),
    ));
    assert_eq!(got["layer"], "all");
    assert_eq!(got["props"], json!({}));
    // 계층은 고쳐서 바꾸지 않는다
    let e = refused(store::write(
        &db::conn(),
        who(boss),
        &json!({ "id": direct, "rev": 1, "props": { "layer": "personal" } }),
        today(),
    ));
    assert!(e.contains("layer 는 바꿀 수 없어요"), "{e}");
    let e = refused(store::write(
        &db::conn(),
        who(boss),
        &json!({ "id": direct, "rev": 1, "props": { "layer": "team" } }),
        today(),
    ));
    assert!(e.contains("props.layer"), "{e}");

    // 다른 계정의 덧붙이기는 제안으로 쌓이고 기억은 생기지 않는다
    let mut args = rule_args("계층시험 밥이 제안한 전체 규칙", kw.clone());
    args["props"] = json!({ "layer": "all", "repo": "x" });
    args["reason"] = json!("모두에게 맞는 규칙");
    let v = ok(store::write(&db::conn(), who(b), &args, today()));
    let p_create = v["proposal"].as_str().unwrap().to_string();
    assert!(p_create.starts_with("p_"));
    assert_eq!(v["status"], "pending");
    assert_eq!(v["changed"], json!([]));
    assert!(
        v["note"].as_str().unwrap().contains("boss 계정이 승인하면"),
        "{v}"
    );
    assert_eq!(
        count("SELECT COUNT(*) AS n FROM pv_entries WHERE title LIKE '%밥이 제안한%'"),
        0
    );
    assert_eq!(proposal(&p_create).0, "pending");
    // 승인 때와 같은 검사를 받는다: 형식, 비밀값, 남의 개인 기억을 가리키는 관계
    let mut bad_args = rule_args("계층시험 형식이 틀린 제안", json!(["하나"]));
    bad_args["props"] = json!({ "layer": "all" });
    let e = refused(store::write(&db::conn(), who(b), &bad_args, today()));
    assert!(e.contains("keys"), "{e}");
    let mut bad_args = rule_args("계층시험 비밀값 제안", kw.clone());
    bad_args["props"] = json!({ "layer": "all" });
    bad_args["body"] = json!([{ "t": "text", "c": ["ghp_abcdefghijklmnopqrstuvwxyz0123456789"] }]);
    let e = refused(store::write(&db::conn(), who(b), &bad_args, today()));
    assert!(e.contains("저장하지 않았어요") || e.contains("비밀"), "{e}");
    let mut bad_args = rule_args("계층시험 개인을 가리키는 제안", kw.clone());
    bad_args["props"] = json!({ "layer": "all" });
    bad_args["links"] = json!([{ "rel": "related", "to": bob_own }]);
    let e = refused(store::write(&db::conn(), who(b), &bad_args, today()));
    assert!(e.contains("회사 기억만 가리킬 수 있어요"), "{e}");
    // 오너의 개인 기억도, 없는 기억도 같은 문장으로 거절한다
    for target in [boss_own.as_str(), "m_nothere"] {
        bad_args["links"] = json!([{ "rel": "related", "to": target }]);
        let e = refused(store::write(&db::conn(), who(b), &bad_args, today()));
        assert_eq!(
            e,
            format!(
                "{target} 는 회사 기억이 아니에요. 회사 기억은 모든 계정이 읽으므로 관계와 본문의 memory 는 회사 기억만 가리킬 수 있어요"
            )
        );
    }
    bad_args["links"] = json!([]);
    bad_args["body"] = json!([{ "t": "text", "c": [{ "memory": boss_own }] }]);
    let e = refused(store::write(&db::conn(), who(b), &bad_args, today()));
    assert!(e.contains("회사 기억만 가리킬 수 있어요"), "{e}");
    // 전체 기억을 가리키는 것은 된다
    bad_args["body"] = json!([{ "t": "text", "c": [{ "memory": all_house }] }]);
    bad_args["links"] = json!([{ "rel": "related", "to": all_house }]);
    let v = ok(store::write(&db::conn(), who(b), &bad_args, today()));
    ok(store::withdraw(
        &db::conn(),
        b,
        v["proposal"].as_str().unwrap(),
    ));
    assert_eq!(
        count("SELECT COUNT(*) AS n FROM pv_proposals WHERE status = 'pending'"),
        1
    );

    // 승인하면 오너의 전체 기억으로 생기고 이력에 제안 id 와 제안한 계정이 남는다
    let e = refused(store::approve(&db::conn(), b, &p_create, None, today()));
    assert!(e.contains("제안이 없어요"), "{e}");
    let v = ok(store::approve(&db::conn(), boss, &p_create, None, today()));
    let made = v["id"].as_str().unwrap().to_string();
    assert_eq!(proposal(&p_create), ("approved".into(), Some(made.clone())));
    let got = ok(store::get(
        &db::conn(),
        who(a),
        &json!({ "id": made }),
        today(),
    ));
    assert_eq!(got["layer"], "all");
    assert_eq!(got["props"], json!({ "repo": "x" }));
    let why = got["history"][0]["reason"].as_str().unwrap();
    assert!(
        why.contains(&p_create) && why.contains("bob") && why.contains("모두에게 맞는 규칙"),
        "{why}"
    );
    let e = refused(store::approve(&db::conn(), boss, &p_create, None, today()));
    assert!(e.contains("이미 끝난 제안"), "{e}");

    // 고치기 제안: rev 는 제안 때 보고, 바뀐 것이 없으면 제안하지 않는다
    let before = entry(&all_house);
    let e = changed(store::write(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "rev": 9, "title": "바꾼 제목" }),
        today(),
    ));
    assert!(e.contains("아무것도 제안하지 않았어요"), "{e}");
    let v = ok(store::write(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "rev": 1, "title": before.2 }),
        today(),
    ));
    assert!(v.get("proposal").is_none(), "{v}");
    let v = ok(store::write(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "rev": 1, "title": "계층시험 밥이 고친 안의 규칙", "add_keys": ["밥"] }),
        today(),
    ));
    let p_update = v["proposal"].as_str().unwrap().to_string();
    assert_eq!(entry(&all_house), before);
    // 그사이 오너가 고치면 승인은 지금 rev 를 받아야 한다
    ok(store::write(
        &db::conn(),
        who(boss),
        &json!({ "id": all_house, "rev": 1, "title": "계층시험 오너가 고친 안의 규칙" }),
        today(),
    ));
    let e = changed(store::approve(&db::conn(), boss, &p_update, None, today()));
    assert!(e.contains("제안 때 rev 1, 지금 2"), "{e}");
    assert_eq!(proposal(&p_update).0, "pending");
    ok(store::approve(
        &db::conn(),
        boss,
        &p_update,
        Some(2),
        today(),
    ));
    let now = entry(&all_house);
    assert_eq!((now.0, now.2.as_str()), (3, "계층시험 밥이 고친 안의 규칙"));
    let got = ok(store::get(
        &db::conn(),
        who(a),
        &json!({ "id": all_house }),
        today(),
    ));
    assert!(got["keys"].as_array().unwrap().contains(&json!("밥")));

    // 반려는 오너만, 사유는 적지 않아도 된다. 반려한 제안은 오너가 다시 승인할 수 있다. 철회는 제안한 계정만
    let v = ok(store::write(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "rev": 3, "title": "계층시험 반려될 제목" }),
        today(),
    ));
    let p_reject = v["proposal"].as_str().unwrap().to_string();
    let e = refused(store::reject(&db::conn(), a, &p_reject, Some("아님")));
    assert!(e.contains("제안이 없어요"), "{e}");
    ok(store::reject(&db::conn(), boss, &p_reject, Some(" ")));
    assert_eq!(proposal(&p_reject).0, "rejected");
    let e = refused(store::reject(&db::conn(), boss, &p_reject, None));
    assert!(e.contains("이미 끝난 제안"), "{e}");
    let v = ok(store::write(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "rev": 3, "title": "계층시험 거둘 제목" }),
        today(),
    ));
    let p_withdraw = v["proposal"].as_str().unwrap().to_string();
    let e = refused(store::withdraw(&db::conn(), a, &p_withdraw));
    assert!(e.contains("제안이 없어요"), "{e}");
    let e = refused(store::withdraw(&db::conn(), boss, &p_withdraw));
    assert!(e.contains("제안이 없어요"), "{e}");
    ok(store::withdraw(&db::conn(), b, &p_withdraw));
    assert_eq!(proposal(&p_withdraw).0, "withdrawn");
    assert_eq!(entry(&all_house).0, 3);

    // 다른 계정의 내리기는 내리기 제안이 된다. 같은 제안은 하나만 기다린다
    let v = ok(store::retire(
        &db::conn(),
        who(b),
        &json!({ "id": direct, "reason": "이 계정에는 맞지 않음", "superseded_by": bob_own }),
        today(),
    ));
    let p_off = v["proposal"].as_str().unwrap().to_string();
    assert_eq!(v["action"], "retire");
    assert_eq!(entry(&direct).1, "valid");
    assert!(
        v["note"]
            .as_str()
            .unwrap()
            .contains("대체 관계는 만들지 않았어요"),
        "{v}"
    );
    let payload: Value = serde_json::from_str(
        db::text(
            &db::get(
                &db::conn(),
                "SELECT payload FROM pv_proposals WHERE id = ?",
                params![&p_off],
            )
            .unwrap()
            .unwrap(),
            "payload",
        )
        .unwrap(),
    )
    .unwrap();
    assert_eq!(
        payload,
        json!({ "id": direct, "reason": "이 계정에는 맞지 않음" })
    );
    let v = ok(store::retire(
        &db::conn(),
        who(b),
        &json!({ "id": direct, "reason": "다시" }),
        today(),
    ));
    assert_eq!(v["proposal"], p_off.as_str());
    assert!(v["note"].as_str().unwrap().contains("이미 기다리고"), "{v}");
    assert!(can_get(b, &direct));
    let v = ok(store::approve(&db::conn(), boss, &p_off, None, today()));
    assert_eq!(v["id"], direct.as_str());
    // 승인하면 모든 계정에서 내려지고, 이력은 제안한 계정의 것으로 남는다
    assert_eq!(entry(&direct).1, "retired");
    for u in [a, b, boss] {
        assert!(!ids(&seen(u, "계층시험")).contains(&direct.as_str()), "{u}");
    }
    let h = db::get(
        &db::conn(),
        "SELECT action, by_id, user_id, reason FROM pv_history WHERE entry_id = ? ORDER BY id DESC LIMIT 1",
        params![&direct],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::text(&h, "action"), Some("retire"));
    assert_eq!(db::int(&h, "by_id"), Some(b));
    assert_eq!(db::int(&h, "user_id"), None);
    assert!(
        db::text(&h, "reason")
            .unwrap()
            .starts_with(&format!("제안 {p_off}("))
    );
    // 이미 내린 기억의 내리기 제안은 승인할 수 없다
    let v = ok(store::retire(
        &db::conn(),
        who(b),
        &json!({ "id": all_global, "reason": "시험" }),
        today(),
    ));
    let p_late = v["proposal"].as_str().unwrap().to_string();
    let v = ok(store::retire(
        &db::conn(),
        who(a),
        &json!({ "id": all_global, "reason": "시험" }),
        today(),
    ));
    // 같은 기억의 내리기 제안은 어느 계정이 올렸든 하나만 기다린다
    assert_eq!(v["proposal"].as_str(), Some(p_late.as_str()));
    ok(store::retire(
        &db::conn(),
        who(boss),
        &json!({ "id": all_global, "reason": "시험" }),
        today(),
    ));
    let e = refused(store::approve(&db::conn(), boss, &p_late, None, today()));
    assert!(e.contains("이미 내린 기억"), "{e}");
    assert_eq!(proposal(&p_late).0, "pending");

    // 관계: 개인에서 전체로는 누구나, 전체에서 나가는 것은 오너만. 기한과 지우기는 오너만
    let v = ok(store::link(
        &db::conn(),
        who(b),
        &json!({ "add": [{ "rel": "related", "from": bob_own, "to": all_house }] }),
        today(),
    ));
    assert_eq!(v["added"], 1);
    let e = refused(store::link(
        &db::conn(),
        who(b),
        &json!({ "add": [{ "rel": "related", "from": all_house, "to": bob_own }] }),
        today(),
    ));
    assert!(e.contains("오너 계정만 관계의 from"), "{e}");
    // 오너 쪽에서 보면 남의 개인 기억과 이은 관계는 보이지 않는다
    let got = ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": all_house }),
        today(),
    ));
    assert!(!got["links"].to_string().contains(&bob_own), "{got}");
    let got = ok(store::get(
        &db::conn(),
        who(b),
        &json!({ "id": all_house }),
        today(),
    ));
    assert!(got["links"].to_string().contains(&bob_own), "{got}");
    ok(store::link(
        &db::conn(),
        who(b),
        &json!({ "close": [{ "rel": "related", "from": bob_own, "to": all_house }] }),
        today(),
    ));
    // 일반 계정의 전체 기억 연장은 제안이고 기한은 그대로다
    let due = |id: &str| {
        db::get(
            &db::conn(),
            "SELECT review_due FROM pv_entries WHERE id = ?",
            params![id],
        )
        .unwrap()
        .and_then(|r| db::text(&r, "review_due").map(String::from))
    };
    let before = due(&all_house);
    let v = ok(store::extend(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "reason": "시험" }),
        today(),
    ));
    assert_eq!(v["action"], "extend", "{v}");
    assert_eq!(due(&all_house), before);
    let e = refused(store::forget(
        &db::conn(),
        who(b),
        &json!({ "id": all_house, "reason": "시험" }),
    ));
    assert!(e.contains("오너 계정만 지울"), "{e}");

    // 백업에 제안이 제안한 계정 폴더로 나간다. 끈 목록은 없다
    let files = store::export(&db::conn()).ok().unwrap();
    let dir_b = format!("u{b}");
    assert!(!files.keys().any(|k| k.ends_with("/off.jsonl")));
    let props = &files[&format!("{dir_b}/proposals.jsonl")];
    assert_eq!(props.lines().count(), 8, "{props}");

    start_bundle(boss, &all_house);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 시작 묶음 글
fn bundle(user: i64) -> String {
    let c = db::conn();
    let house = store::house_rules(&c, who(user), today()).ok().unwrap();
    let start = ok(store::start(&c, who(user), None, today()));
    store::start_text(&house, &start, None, today())
}

/// 이 id 가 실린 줄
fn line_of<'a>(text: &'a str, id: &str) -> Option<&'a str> {
    text.lines().find(|l| l.contains(&format!("({id})")))
}

/// 오너, 다른 계정, 처음 설정을 한 계정의 시작 묶음: [회사] 표시, 기한 지남, 처음 설정 문구
fn start_bundle(boss: i64, all_house: &str) {
    let carol = user("carol");
    let dan = user("dan");
    let kw = json!(["묶음시험", "bundle", "시험"]);
    let late = rule(boss, "묶음시험 기한 지난 전체 규칙", kw.clone());
    to_all(&late);
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET review_due = '2020-01-01' WHERE id = ?",
        params![&late],
    )
    .unwrap();
    ok(store::setup(
        &db::conn(),
        who(boss),
        &json!({ "action": "decline" }),
    ));
    ok(store::setup(
        &db::conn(),
        who(dan),
        &json!({ "action": "apply" }),
    ));

    let (tb, tc, td) = (bundle(boss), bundle(carol), bundle(dan));
    for t in [&tb, &tc, &td] {
        let l = line_of(t, all_house).expect("전체 안의 규칙이 있다");
        assert!(l.starts_with("- [회사] 계층시험"), "{l}");
        assert!(t.contains("[회사] 는 모든 계정이"), "{t}");
    }
    // 기한 지남은 모든 계정에 보인다. 사용자가 정한 선호 규칙이라 만료되지 않고, 쓴 계정에만 묻는 알림이 온다
    let lb = line_of(&tb, &late).expect("오너 묶음에 있다");
    assert!(
        lb.contains("기한 지남") && lb.contains("[회사] 묶음시험"),
        "{lb}"
    );
    assert!(tb.contains("기한 지난 선호 규칙 1개"), "{tb}");
    let lc = line_of(&tc, &late).expect("다른 계정 묶음에 있다");
    assert!(
        lc.contains("기한 지남") && lc.contains("[회사] 묶음시험"),
        "{lc}"
    );
    assert!(
        !tc.contains("기한 지난 선호") && !tc.contains("기한 지난 사실"),
        "{tc}"
    );
    assert!(line_of(&td, &late).is_some(), "계정마다 끄지 않는다: {td}");
    // 찾기, get 도 같다
    let st = |u: i64| {
        ok(store::get(
            &db::conn(),
            who(u),
            &json!({ "id": late }),
            today(),
        ))["status"]
            .clone()
    };
    assert_eq!(st(boss), "overdue");
    assert_eq!(st(carol), "overdue");
    let overdue = |u: i64| {
        ok(store::search(
            &db::conn(),
            who(u),
            &json!({ "query": "묶음시험", "status": "overdue" }),
            today(),
        ))["results"]
            .to_string()
    };
    assert!(overdue(boss).contains(&late));
    assert!(overdue(carol).contains(&late));
    // 처음 설정: 묻지 않은 계정은 전체 안의 규칙이 있어도 제안, 거절한 계정은 한 줄, 마친 계정은 없음
    assert!(tc.contains(store::SETUP_OFFER), "{tc}");
    assert!(tb.contains(store::SETUP_DECLINED_LINE) && !tb.contains("(제안)"));
    assert!(!td.contains("## 처음 설정") && !td.contains(store::SETUP_DECLINED_LINE));
    assert!(store::setup_pending(&db::conn(), carol).ok().unwrap());
    assert!(!store::setup_pending(&db::conn(), dan).ok().unwrap());

    // 같은 주제를 개인으로 쓰면 전체에 이미 있다고 알린다
    let similar = rule_args("묶음시험 기한 지난 전체 규칙 개인판", kw.clone());
    let v = ok(store::write(&db::conn(), who(carol), &similar, today()));
    let note = v["all_note"].as_str().expect("all_note");
    assert!(
        note.starts_with("회사 기억에 이미 있어요") && note.contains(&late),
        "{note}"
    );

    // 개인 규칙도 key pensieve 만으로는 안의 규칙이 아니고 처음 설정 제안도 남는다
    let own = rule(
        carol,
        "묶음시험 캐롤 개인 안의 규칙",
        json!(["pensieve", "묶음시험", "bundle"]),
    );
    let tc = bundle(carol);
    assert!(
        !tc.lines()
            .any(|l| l == format!("- 묶음시험 캐롤 개인 안의 규칙 ({own})")),
        "{tc}"
    );
    assert!(store::setup_pending(&db::conn(), carol).ok().unwrap());
    // 표시한 개인 안의 규칙은 실리고, 그 계정은 처음 설정 제안을 받지 않는다
    let mut marked = rule_args(
        "묶음시험 캐롤 표시한 안의 규칙",
        json!(["pensieve", "묶음시험", "bundle"]),
    );
    marked["props"] = json!({ "house": true });
    let own = ok(store::write(&db::conn(), who(carol), &marked, today()))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let tc = bundle(carol);
    assert!(
        tc.lines()
            .any(|l| l == format!("- 묶음시험 캐롤 표시한 안의 규칙 ({own})")),
        "{tc}"
    );
    assert!(!tc.contains("## 처음 설정"), "{tc}");
    assert!(!store::setup_pending(&db::conn(), carol).ok().unwrap());
}

fn store_due(days: i64) -> String {
    (today() + chrono::Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

fn count(sql: &str) -> i64 {
    db::get(&db::conn(), sql, params![])
        .unwrap()
        .and_then(|r| db::int(&r, "n"))
        .unwrap()
}

/// 제안의 상태와 승인으로 만든 기억
fn proposal(pid: &str) -> (String, Option<String>) {
    let r = db::get(
        &db::conn(),
        "SELECT status, result_id FROM pv_proposals WHERE id = ?",
        params![pid],
    )
    .unwrap()
    .unwrap();
    (
        db::text(&r, "status").unwrap().to_string(),
        db::text(&r, "result_id").map(String::from),
    )
}

fn changed(r: store::Result<Value>) -> String {
    match r {
        Err(Error::Changed(m, _)) => m,
        Ok(v) => panic!("성공하면 안 된다: {v}"),
        Err(_) => panic!("바뀌었다는 거절이어야 한다"),
    }
}
