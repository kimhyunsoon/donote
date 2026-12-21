//! Pensieve 승격: 위 계층에 새로 쓰며 props.promote_from 에 원본을 적으면, 바로 쓰는 오너는 그 자리에서,
//! 제안이면 승인될 때 원본을 관계 없이 내린다. 원본은 자기 개인 기억이나(전체로는) 속한 팀의 기억만 된다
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

fn sql(q: &str, p: &[&dyn rusqlite::ToSql]) {
    db::conn().execute(q, p).unwrap();
}

fn count(q: &str, p: &[&dyn rusqlite::ToSql]) -> i64 {
    db::conn().query_row(q, p, |r| r.get(0)).unwrap()
}

fn team(id: &str, name: &str, members: &[(i64, &str)]) {
    sql(
        "INSERT INTO pv_layers (id, name, kind) VALUES (?, ?, 'team')",
        &[&id, &name],
    );
    for (u, role) in members {
        sql(
            "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, '2026-12-17T00:00:00')",
            &[&id, u, role],
        );
    }
}

fn rule(title: &str, layer: Option<&str>, from: Option<&str>) -> Value {
    let mut v = json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": ["승격시험", "promote", "시험"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    let mut props = serde_json::Map::new();
    if let Some(l) = layer {
        props.insert("layer".into(), json!(l));
    }
    if let Some(f) = from {
        props.insert("promote_from".into(), json!(f));
    }
    if !props.is_empty() {
        v["props"] = Value::Object(props);
    }
    v
}

fn write(user: i64, args: Value) -> store::Result<Value> {
    store::write(&db::conn(), who(user), &args, today())
}

fn mine(user: i64, title: &str) -> String {
    ok(write(user, rule(title, None, None)))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn approve(user: i64, pid: &str) -> Value {
    ok(store::approve(&db::conn(), user, pid, None, today()))
}

fn ok_opt(r: store::Result<Option<Value>>) -> Value {
    match r {
        Ok(Some(v)) => v,
        Ok(None) => panic!("보여야 한다"),
        Err(Error::Bad(m)) => panic!("{m}"),
        Err(Error::Changed(m, _)) => panic!("{m}"),
        Err(Error::Db(e)) => panic!("{e}"),
    }
}

fn status(id: &str) -> String {
    let c = db::conn();
    db::get(
        &c,
        "SELECT status FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .and_then(|r| db::text(&r, "status").map(String::from))
    .unwrap()
}

/// 기억 `id` 의 마지막 이력 줄의 (action, reason, by_id)
fn last_history(id: &str) -> (String, String, i64) {
    let c = db::conn();
    let r = db::get(
        &c,
        "SELECT action, reason, by_id FROM pv_history WHERE entry_id = ? ORDER BY id DESC LIMIT 1",
        params![id],
    )
    .unwrap()
    .unwrap();
    (
        db::text(&r, "action").unwrap_or("").to_string(),
        db::text(&r, "reason").unwrap_or("").to_string(),
        db::int(&r, "by_id").unwrap_or(0),
    )
}

fn links_between(a: &str, b: &str) -> i64 {
    count(
        "SELECT COUNT(*) FROM pv_links WHERE (src = ?1 AND dst = ?2) OR (src = ?2 AND dst = ?1)",
        &[&a, &b],
    )
}

fn pending(action: &str, entry: &str) -> i64 {
    count(
        "SELECT COUNT(*) FROM pv_proposals WHERE action = ? AND entry_id = ? AND status = 'pending'",
        &[&action, &entry],
    )
}

fn start_text(user: i64) -> String {
    let c = db::conn();
    let start = ok(store::start(&c, who(user), None, today()));
    store::start_text(&[], &start, None, today())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_promote() {
    let dir = std::env::temp_dir().join(format!("donote-pv-promote-{}", std::process::id()));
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
    let eve = user("eve");
    // 개발 팀: amy 오너, dan 구성원. 운영 팀: eve 오너. 빈 팀: dan 구성원만(오너 없음)
    team("dev", "개발", &[(amy, "owner"), (dan, "member")]);
    team("ops", "운영", &[(eve, "owner")]);
    team("bare", "빈", &[(dan, "member")]);
    // 운영 팀 기억(다른 팀의 원본 후보)과, 팀 승격 전의 팀 밖 계정(eve) 시작 묶음
    let ops_rule = ok(write(eve, rule("승격시험 운영 팀", Some("ops"), None)))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let outside = start_text(eve);

    // 팀 오너가 자기 개인 기억을 팀으로 올리면 바로 쓰이고 원본은 관계 없이 내려진다
    let p1 = mine(amy, "승격시험 오너 개인");
    let v = ok(write(amy, rule("승격시험 오너 팀", Some("dev"), Some(&p1))));
    assert!(v.get("proposal").is_none(), "{v}");
    let t1 = v["id"].as_str().unwrap().to_string();
    assert_eq!(v["promoted"]["status"], "retired", "{v}");
    assert!(v["changed"].to_string().contains(&p1), "{v}");
    assert_eq!(status(&p1), "retired");
    let (action, reason, by) = last_history(&p1);
    assert_eq!(action, "retire");
    assert!(reason.contains(&format!("승격: {t1}")), "{reason}");
    assert_eq!(by, amy);
    assert_eq!(links_between(&t1, &p1), 0, "대체 관계를 만들지 않는다");
    let got = ok(store::get(
        &db::conn(),
        who(amy),
        &json!({ "id": t1 }),
        today(),
    ));
    assert!(
        got["props"].get("promote_from").is_none(),
        "원본 칸은 기억에 남지 않는다: {got}"
    );

    // 구성원의 승격은 제안이 되고, 원본은 승인 전까지 그대로다. 같은 원본은 하나만 기다린다
    let p2 = mine(dan, "승격시험 구성원 개인");
    let v = ok(write(
        dan,
        rule("승격시험 구성원 팀", Some("dev"), Some(&p2)),
    ));
    let pid = v["proposal"].as_str().unwrap().to_string();
    assert!(v["note"].as_str().unwrap().contains(&p2), "{v}");
    assert_eq!(status(&p2), "valid");
    let again = ok(write(
        dan,
        rule("승격시험 구성원 팀 다시", Some("dev"), Some(&p2)),
    ));
    assert_eq!(again["proposal"], pid.as_str(), "{again}");
    assert!(again["note"].as_str().unwrap().contains("이미"), "{again}");
    assert_eq!(
        count(
            "SELECT COUNT(*) FROM pv_proposals WHERE json_extract(payload, '$.promote_from') = ?",
            &[&p2]
        ),
        1
    );
    // 승인 화면은 승격 제안도 반영된 모습과 함께 보이고 승인할 수 있다
    let sheet = ok_opt(store::screen_proposal(&db::conn(), amy, &pid, today()));
    assert!(!sheet["after"].is_null(), "{sheet}");
    assert_eq!(sheet["can_approve"], true, "{sheet}");
    assert!(
        ok(store::screen_proposals(&db::conn(), amy))["proposals"]
            .to_string()
            .contains(&pid)
    );
    // 팀 오너가 승인하면 원본은 제안한 계정의 이력으로 내려진다
    let a = approve(amy, &pid);
    let t2 = a["id"].as_str().unwrap().to_string();
    let sheet = ok_opt(store::screen_proposal(&db::conn(), dan, &pid, today()));
    assert_eq!(sheet["status"], "approved", "{sheet}");
    assert_eq!(a["promoted"]["status"], "retired", "{a}");
    assert_eq!(status(&p2), "retired");
    let (action, reason, by) = last_history(&p2);
    assert_eq!(action, "retire");
    assert!(reason.contains(&t2), "{reason}");
    assert_eq!(by, dan);
    assert_eq!(links_between(&t2, &p2), 0);
    let author = count(
        "SELECT author_id FROM pv_entries WHERE id = ?",
        &[&t2.as_str()],
    );
    assert_eq!(author, dan);

    // 남의 개인 기억은 없는 기억과 같은 문장으로 거절하고 제안도 쌓지 않는다
    let p3 = mine(amy, "승격시험 남의 개인");
    let before = count("SELECT COUNT(*) FROM pv_proposals", &[]);
    let m1 = refused(write(dan, rule("승격시험 남의 것", Some("dev"), Some(&p3))));
    let m2 = refused(write(
        dan,
        rule("승격시험 남의 것", Some("dev"), Some("m_nothere")),
    ));
    assert_eq!(m1.replace(&p3, "X"), m2.replace("m_nothere", "X"));
    assert!(!m1.contains("승격시험 남의 개인"), "{m1}");
    // 속하지 않은 팀의 기억도 같다
    let m3 = refused(write(
        dan,
        rule("승격시험 남의 팀", Some("all"), Some(&ops_rule)),
    ));
    assert_eq!(m3.replace(&ops_rule, "X"), m2.replace("m_nothere", "X"));
    assert_eq!(count("SELECT COUNT(*) FROM pv_proposals", &[]), before);
    assert_eq!(status(&p3), "valid");

    // 계층 기억의 개인정보 거절은 승격에도 걸린다
    let p4 = mine(dan, "승격시험 연락처 개인");
    let mut args = rule("승격시험 연락처 팀", Some("dev"), Some(&p4));
    args["body"] = json!([{ "t": "text", "c": ["담당 010-1234-5678 로 묻는다"] }]);
    let m = refused(write(dan, args.clone()));
    assert!(m.contains("전화번호"), "{m}");
    // 바로 쓰는 오너의 승격도 같다
    let p6 = mine(amy, "승격시험 오너 연락처 개인");
    let m = refused(write(amy, {
        let mut a = args.clone();
        a["props"]["promote_from"] = json!(p6.clone());
        a
    }));
    assert!(m.contains("전화번호"), "{m}");
    assert_eq!(count("SELECT COUNT(*) FROM pv_proposals", &[]), before);
    assert_eq!(status(&p4), "valid");
    assert_eq!(status(&p6), "valid");

    // 모양이 맞지 않는 승격은 거절한다
    let m = refused(write(dan, rule("승격시험 계층 없음", None, Some(&p4))));
    assert!(m.contains("props.layer"), "{m}");
    let m = refused(write(dan, {
        let mut a = rule("승격시험 고치기", Some("dev"), Some(&p4));
        a["id"] = json!(t2.clone());
        a["rev"] = json!(1);
        a
    }));
    assert!(m.contains("새로 쓸 때만"), "{m}");
    let m = refused(write(dan, {
        let mut a = rule("승격시험 다른 종류", Some("dev"), Some(&p4));
        a["kind"] = json!("case");
        a["subtype"] = json!("fix");
        a
    }));
    assert!(m.contains("같은 종류"), "{m}");
    let m = refused(write(
        amy,
        rule("승격시험 팀에서 팀", Some("dev"), Some(&t1)),
    ));
    assert!(m.contains("팀 기억은 회사 기억으로만"), "{m}");
    let m = refused(write(
        amy,
        rule("승격시험 내린 원본", Some("dev"), Some(&p1)),
    ));
    assert!(m.contains("내린 기억"), "{m}");

    // 승인 전에 원본을 내렸으면 승인은 되고 원본은 그대로 둔다
    let p5 = mine(dan, "승격시험 먼저 내림");
    let pid = ok(write(
        dan,
        rule("승격시험 먼저 내림 팀", Some("dev"), Some(&p5)),
    ))["proposal"]
        .as_str()
        .unwrap()
        .to_string();
    ok(store::retire(
        &db::conn(),
        who(dan),
        &json!({ "id": p5, "reason": "시험" }),
        today(),
    ));
    let a = approve(amy, &pid);
    assert_eq!(a["promoted"]["status"], "skipped", "{a}");

    // 팀 밖 계정의 시작 묶음은 팀 승격 뒤에도 그대로다
    assert_eq!(start_text(eve), outside);

    // 팀에서 전체: 구성원이 올리면 전체 오너가 승인하고, 원본 팀 기억은 그 팀 오너에게 내리기 제안이 된다
    let v = ok(write(
        dan,
        rule("승격시험 팀에서 전체", Some("all"), Some(&t1)),
    ));
    let pid = v["proposal"].as_str().unwrap().to_string();
    let a = approve(boss, &pid);
    let all1 = a["id"].as_str().unwrap().to_string();
    assert_eq!(a["promoted"]["status"], "pending", "{a}");
    assert_eq!(status(&t1), "valid");
    assert_eq!(pending("retire", &t1), 1);
    let rp = a["promoted"]["proposal"].as_str().unwrap().to_string();
    let r = approve(amy, &rp);
    assert_eq!(r["id"], t1.as_str());
    assert_eq!(status(&t1), "retired");
    assert_eq!(links_between(&all1, &t1), 0);
    // 팀 오너가 올리면 승인 때 원본 팀 기억을 바로 내린다
    let v = ok(write(
        amy,
        rule("승격시험 팀 오너 전체", Some("all"), Some(&t2)),
    ));
    let a = approve(boss, v["proposal"].as_str().unwrap());
    assert_eq!(a["promoted"]["status"], "retired", "{a}");
    assert_eq!(status(&t2), "retired");
    // 다른 팀의 같은 기억은 건드리지 않는다
    assert_eq!(status(&ops_rule), "valid");

    // 전체 오너는 자기 개인 기억을 바로 전체로 올린다
    let b1 = mine(boss, "승격시험 전체 오너 개인");
    let v = ok(write(
        boss,
        rule("승격시험 전체 오너 전체", Some("all"), Some(&b1)),
    ));
    assert!(v.get("proposal").is_none(), "{v}");
    assert_eq!(v["promoted"]["status"], "retired");
    assert_eq!(status(&b1), "retired");
    // 전체 기억은 더 올릴 곳이 없다
    let all2 = v["id"].as_str().unwrap().to_string();
    let m = refused(write(
        boss,
        rule("승격시험 전체에서", Some("all"), Some(&all2)),
    ));
    assert!(m.contains("올릴 수 없어요"), "{m}");

    // 팀 밖 계정의 시작 묶음에는 팀 승격이 실리지 않는다(전체로 올린 것만 새로 실림)
    let after = start_text(eve);
    assert!(!after.contains("승격시험 구성원 팀"), "{after}");
    assert!(!after.contains("승격시험 오너 팀"), "{after}");
    assert!(after.contains("승격시험 전체 오너 전체"), "{after}");
    assert!(!outside.contains("승격시험 오너 팀"), "{outside}");
}
