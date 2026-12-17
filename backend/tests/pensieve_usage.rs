//! Pensieve 기한 연장과 쓰임: 계층 기억의 연장은 오너만 바로 하고 다른 계정은 연장 제안이 된다.
//! 쓰임에서 계층 오너는 오너인 계층의 기억마다 모든 계정의 읽기 횟수만 보고, 남의 질의 글과 작업 폴더,
//! 남의 개인 기억, 속하지 않은 팀의 기억은 보지 못한다
use chrono::Duration;
use donote_backend::bootstrap;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::pensieve::reads::{self, Read};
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

fn sure<T>(r: store::Result<T>) -> T {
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

fn team(id: &str, name: &str, members: &[(i64, &str)]) {
    let c = db::conn();
    c.execute(
        "INSERT INTO pv_layers (id, name, kind) VALUES (?, ?, 'team')",
        rusqlite::params![id, name],
    )
    .unwrap();
    for (u, role) in members {
        c.execute(
            "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, '2026-12-18T00:00:00')",
            rusqlite::params![id, u, role],
        )
        .unwrap();
    }
}

fn rule(user: i64, title: &str, layer: Option<&str>) -> String {
    let mut v = json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": ["쓰임시험", "usage", "시험"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    if let Some(l) = layer {
        v["props"] = json!({ "layer": l });
    }
    let out = ok(store::write(&db::conn(), who(user), &v, today()));
    out["id"].as_str().unwrap().to_string()
}

fn read(user: i64, tool: &str, args: Value, ids: &[&str]) {
    read_full(user, tool, args, ids, ids.len() as i64);
}

/// `full` 이 0 이면 빗나간 찾기로 남아 그 계정의 쓰임에 질의 글이 실린다
fn read_full(user: i64, tool: &str, args: Value, ids: &[&str], full: i64) {
    reads::record(
        &db::conn(),
        who(user),
        &Read {
            tool,
            args,
            words: 1,
            ids: ids.iter().map(|x| x.to_string()).collect(),
            total: Some(ids.len() as i64),
            full: Some(full),
        },
    );
}

fn usage(user: i64) -> Value {
    ok(reads::usage(
        &db::conn(),
        who(user),
        &json!({ "days": 7 }),
        today(),
    ))
}

/// 계층 쓰임에서 그 기억의 줄
fn used<'a>(u: &'a Value, layer: &str, id: &str) -> Option<&'a Value> {
    u["layers"]["list"]
        .as_array()?
        .iter()
        .find(|l| l["layer"] == layer)?["used"]
        .as_array()?
        .iter()
        .find(|m| m["id"] == id)
}

fn due_of(id: &str) -> String {
    db::get(
        &db::conn(),
        "SELECT review_due FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .and_then(|r| db::text(&r, "review_due").map(String::from))
    .unwrap()
}

fn after(days: i64) -> String {
    (today() + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_usage() {
    let dir = std::env::temp_dir().join(format!("donote-pv-usage-{}", std::process::id()));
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
    let kim = user("kim");
    let eve = user("eve");
    // 개발 팀: amy 오너, dan 과 kim 구성원. 운영 팀: eve 오너(개발 팀 밖)
    team(
        "dev",
        "개발",
        &[(amy, "owner"), (dan, "member"), (kim, "member")],
    );
    team("ops", "운영", &[(eve, "owner")]);

    let all_read = rule(boss, "전체 규칙 읽힘", Some("all"));
    let all_cold = rule(boss, "전체 규칙 안 읽힘", Some("all"));
    let dev = rule(amy, "개발 팀 규칙", Some("dev"));
    let ops = rule(eve, "운영 팀 규칙", Some("ops"));
    let mine = rule(dan, "dan 개인 규칙", None);
    let boss_own = rule(boss, "boss 개인 규칙", None);

    // 쓰임: 남의 질의 글과 작업 폴더는 결과에 오지 않아야 한다
    read(
        dan,
        "pensieve_guide",
        json!({ "cwd": "~/숨은폴더-dan" }),
        &[&all_read, &dev, &mine],
    );
    read(
        dan,
        "pensieve_search",
        json!({ "query": "숨은질의dan" }),
        &[&all_read, &dev, &mine],
    );
    read(dan, "pensieve_get", json!({ "id": &dev }), &[&dev]);
    read(dan, "hook_recall", json!({}), &[&dev]);
    read(
        eve,
        "pensieve_search",
        json!({ "query": "숨은질의eve" }),
        &[&all_read, &ops],
    );
    read(
        boss,
        "pensieve_search",
        json!({ "query": "보스질의" }),
        &[&boss_own],
    );
    // 빗나간 찾기: 질의 글이 그 계정 자신의 쓰임에만 실린다
    for (u, q) in [
        (dan, "숨은질의dan"),
        (eve, "숨은질의eve"),
        (boss, "보스빗나감"),
    ] {
        read_full(u, "pensieve_search", json!({ "query": q }), &[], 0);
    }
    let boss_cold = rule(boss, "boss 개인 규칙 안 읽힘", None);

    let secrets = [
        "숨은질의dan",
        "숨은질의eve",
        "숨은폴더-dan",
        "\"dan\"",
        "\"eve\"",
        "\"kim\"",
    ];

    // 전체 오너: 전체 기억만, 모든 계정의 찾기를 합함
    let u = usage(boss);
    let text = u.to_string();
    for x in secrets {
        assert!(!text.contains(x), "boss 쓰임에 {x}: {text}");
    }
    // 개인 쪽 신호는 지금처럼 자기 읽기만 센다
    assert!(
        text.contains("보스빗나감"),
        "자기 빗나간 질의는 보인다: {text}"
    );
    assert!(usage(dan).to_string().contains("숨은질의dan"));
    assert_eq!(u["searches"]["n"], 2);
    assert_eq!(u["sessions"]["n"], 0);
    let a = used(&u, "all", &all_read).expect("전체 기억 횟수");
    assert_eq!(
        (a["found"].as_i64(), a["opened"].as_i64()),
        (Some(2), Some(0))
    );
    for id in [&dev, &ops, &mine] {
        assert!(!text.contains(id.as_str()), "boss 쓰임에 남의 기억 {id}");
    }
    let list = u["layers"]["list"].as_array().unwrap();
    assert_eq!(list.len(), 1, "boss 는 전체 계층만");
    assert!(
        list[0]["unread"]["untouched_list"]
            .to_string()
            .contains(&all_cold)
    );
    // 개인 쪽 안 읽힘에는 개인 기억만 있고 계층 기억이 섞이지 않는다
    assert!(
        u["unread"]["untouched_list"]
            .to_string()
            .contains(&boss_cold)
    );
    assert!(
        !u["unread"]["untouched_list"]
            .to_string()
            .contains(&all_cold)
    );

    // 팀 오너: 그 팀 기억만
    let u = usage(amy);
    let text = u.to_string();
    for x in secrets {
        assert!(!text.contains(x), "amy 쓰임에 {x}: {text}");
    }
    let d = used(&u, "dev", &dev).expect("팀 기억 횟수");
    assert_eq!(
        (
            d["found"].as_i64(),
            d["opened"].as_i64(),
            d["injected"].as_i64()
        ),
        (Some(1), Some(1), Some(1))
    );
    for id in [&all_read, &ops, &mine] {
        assert!(!text.contains(id.as_str()), "amy 쓰임에 {id}");
    }

    // 팀 밖 오너: 다른 팀 기억의 횟수는 없다
    let u = usage(eve);
    let text = u.to_string();
    assert!(!text.contains(&dev), "eve 쓰임에 개발 팀 기억: {text}");
    assert!(!text.contains("숨은질의dan"));
    assert!(used(&u, "ops", &ops).is_some());
    assert_eq!(u["layers"]["list"].as_array().unwrap().len(), 1);

    // 구성원: 계층 쓰임이 없다
    assert!(usage(dan).get("layers").is_none());
    assert!(usage(kim).get("layers").is_none());

    // 연장: 개인 기억은 본인이 바로
    let before = due_of(&mine);
    let out = ok(store::extend(
        &db::conn(),
        who(dan),
        &json!({ "id": &mine, "reason": "맞음", "review_due": after(30) }),
        today(),
    ));
    assert_eq!(out["review_due"], after(30));
    assert_ne!(before, due_of(&mine));
    // 남의 개인 기억과 속하지 않은 팀 기억은 없는 기억
    refused(store::extend(
        &db::conn(),
        who(amy),
        &json!({ "id": &mine, "reason": "x" }),
        today(),
    ));
    refused(store::extend(
        &db::conn(),
        who(eve),
        &json!({ "id": &dev, "reason": "x" }),
        today(),
    ));

    // 구성원의 팀 기억 연장은 제안이고 기한은 그대로
    let before = due_of(&dev);
    let p = ok(store::extend(
        &db::conn(),
        who(dan),
        &json!({ "id": &dev, "reason": "아직 맞음" }),
        today(),
    ));
    assert_eq!(p["status"], "pending");
    assert_eq!(p["action"], "extend");
    assert_eq!(p["changed"], json!([]));
    let pid = p["proposal"].as_str().unwrap().to_string();
    assert_eq!(due_of(&dev), before);
    // 같은 기억의 연장 제안은 계정을 가리지 않고 하나만
    let again = ok(store::extend(
        &db::conn(),
        who(kim),
        &json!({ "id": &dev, "reason": "맞음" }),
        today(),
    ));
    assert_eq!(again["proposal"], pid.as_str());
    let n = db::get(
        &db::conn(),
        "SELECT COUNT(*) AS n FROM pv_proposals WHERE entry_id = ? AND action = 'extend'",
        params![&dev],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "n"))
    .unwrap();
    assert_eq!(n, 1);
    // 구성원과 팀 밖 오너, 전체 오너는 승인하지 못한다
    for u in [dan, kim, eve, boss] {
        refused(store::approve(&db::conn(), u, &pid, None, today()));
    }
    assert_eq!(due_of(&dev), before);
    let detail = sure(store::screen_proposal(&db::conn(), amy, &pid, today())).unwrap();
    assert_eq!(detail["can_approve"], true);
    assert_eq!(detail["review_due"], Value::Null);
    // 팀 오너가 승인하면 기본 날수로 늘고 이력은 제안한 계정
    ok(store::approve(&db::conn(), amy, &pid, None, today()));
    assert_eq!(due_of(&dev), after(180));
    let by = db::get(
        &db::conn(),
        "SELECT by_id FROM pv_history WHERE entry_id = ? AND action = 'extend'",
        params![&dev],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "by_id"));
    assert_eq!(by, Some(dan));

    // 기한을 적은 제안은 그 날로. 승인 전에 오너가 내리면 승인할 수 없다
    let p = ok(store::extend(
        &db::conn(),
        who(kim),
        &json!({ "id": &dev, "reason": "더", "review_due": after(60) }),
        today(),
    ));
    let pid2 = p["proposal"].as_str().unwrap().to_string();
    assert_ne!(pid2, pid);
    let detail = sure(store::screen_proposal(&db::conn(), amy, &pid2, today())).unwrap();
    assert_eq!(detail["review_due"], after(60));
    ok(store::retire(
        &db::conn(),
        who(amy),
        &json!({ "id": &dev, "reason": "그만" }),
        today(),
    ));
    let detail = sure(store::screen_proposal(&db::conn(), amy, &pid2, today())).unwrap();
    assert_eq!(detail["can_approve"], false);
    refused(store::approve(&db::conn(), amy, &pid2, None, today()));

    // 전체 기억: 일반 계정은 제안, 전체 오너는 바로
    let p = ok(store::extend(
        &db::conn(),
        who(eve),
        &json!({ "id": &all_read, "reason": "맞음" }),
        today(),
    ));
    assert_eq!(p["status"], "pending");
    refused(store::approve(
        &db::conn(),
        eve,
        p["proposal"].as_str().unwrap(),
        None,
        today(),
    ));
    let out = ok(store::extend(
        &db::conn(),
        who(boss),
        &json!({ "id": &all_read, "reason": "맞음", "review_due": after(90) }),
        today(),
    ));
    assert_eq!(out["review_due"], after(90));

    let _ = std::fs::remove_dir_all(&dir);
}
