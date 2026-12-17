//! Pensieve 팀 계층: 팀 기억은 그 팀의 구성원과 오너에게만 보이고, 그 팀의 오너만 바로 고친다.
//! 구성원의 쓰기, 고치기, 내리기는 제안이 되고 그 팀의 오너만 정한다. 팀 밖 계정에는 아무것도 보이지 않는다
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

fn sql(q: &str, p: &[&dyn rusqlite::ToSql]) {
    db::conn().execute(q, p).unwrap();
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

fn rule(title: &str, layer: Option<&str>) -> Value {
    let mut v = json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": ["팀시험", "team", "시험"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    if let Some(l) = layer {
        v["props"] = json!({ "layer": l });
    }
    v
}

fn write(user: i64, args: Value) -> store::Result<Value> {
    store::write(&db::conn(), who(user), &args, today())
}

/// 찾기, get, 시작 묶음, 떠올리기, 화면 목록과 하나 보기 모두에서 보이는지. 모두 같아야 한다
fn sees(user: i64, id: &str) -> bool {
    let c = db::conn();
    let found = ok(store::search(
        &c,
        who(user),
        &json!({ "query": "팀시험", "limit": 100 }),
        today(),
    ))["results"]
        .to_string()
        .contains(id);
    let got = store::get(&c, who(user), &json!({ "id": id }), today()).is_ok();
    let start = ok(store::start(&c, who(user), None, today()))["global"]
        .to_string()
        .contains(id);
    let recall = sure(store::recall_docs(&c, user, today()))
        .iter()
        .any(|d| d.id == id);
    let list = ok(store::screen_list(
        &c,
        user,
        "팀시험",
        None,
        "current",
        today(),
    ))
    .to_string()
    .contains(id);
    let entry = sure(store::screen_entry(&c, user, id, today())).is_some();
    let history = sure(store::screen_history(&c, user, id)).is_some();
    for (name, v) in [
        ("시작 묶음", start),
        ("떠올리기", recall),
        ("화면 목록", list),
    ] {
        assert_eq!(found, v, "찾기와 {name} 이 다르다: {user} {id}");
    }
    // 내린 기억은 찾기에서 빠져도 id 로는 읽힌다. 읽히는지는 계층 소속으로만 정해진다
    let valid = db::get(
        &c,
        "SELECT status FROM pv_entries WHERE id = ?",
        params![id],
    )
    .unwrap()
    .is_some_and(|r| db::text(&r, "status") == Some("valid"));
    for (name, v) in [("get", got), ("화면 하나", entry), ("화면 이력", history)] {
        if valid {
            assert_eq!(found, v, "찾기와 {name} 이 다르다: {user} {id}");
        } else {
            assert_eq!(reads(&c, user, id), v, "{name}: {user} {id}");
        }
    }
    found
}

/// id 로 읽히는지: 개인이면 그 계정, 계층이면 그 계층을 읽는 계정
fn reads(c: &rusqlite::Connection, user: i64, id: &str) -> bool {
    db::get(
        c,
        "SELECT 1 AS n FROM pv_entries e WHERE e.id = ?1 AND (e.user_id = ?2 OR e.layer = 'all' \
         OR e.layer IN (SELECT layer FROM pv_members WHERE user_id = ?2))",
        params![id, user],
    )
    .unwrap()
    .is_some()
}

fn notices(user: i64, pid: &str) -> usize {
    db::get(
        &db::conn(),
        "SELECT COUNT(*) AS n FROM notices WHERE user_id = ? AND place LIKE ?",
        params![user, format!("%{pid}%")],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "n"))
    .unwrap() as usize
}

fn listed(user: i64, pid: &str) -> bool {
    ok(store::screen_proposals(&db::conn(), user))["proposals"]
        .to_string()
        .contains(pid)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_team() {
    let dir = std::env::temp_dir().join(format!("donote-pv-team-{}", std::process::id()));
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
    // 개발 팀: amy 오너, dan 구성원. 운영 팀: dan 오너. 빈 팀: amy 구성원만(오너 없음)
    team("dev", "개발", &[(amy, "owner"), (dan, "member")]);
    team("ops", "운영", &[(dan, "owner")]);
    team("bare", "빈", &[(amy, "member")]);

    // 팀이 아무 기억도 없는 계정에는 시작 묶음에 팀 안내가 없다
    let start = ok(store::start(&db::conn(), who(boss), None, today()));
    let text = store::start_text(&[], &start, None, today());
    assert!(!text.contains("팀 기억이다"), "{text}");

    // 팀 오너는 바로 쓰고, 그 팀 구성원에게만 보인다
    let v = ok(write(amy, rule("팀시험 개발 규칙", Some("dev"))));
    assert!(v.get("proposal").is_none(), "{v}");
    let dev_rule = v["id"].as_str().unwrap().to_string();
    let v = ok(write(dan, rule("팀시험 운영 규칙", Some("ops"))));
    let ops_rule = v["id"].as_str().unwrap().to_string();
    assert!(sees(amy, &dev_rule) && sees(dan, &dev_rule));
    assert!(!sees(boss, &dev_rule), "팀 밖 계정에 새지 않는다");
    assert!(sees(dan, &ops_rule));
    assert!(!sees(amy, &ops_rule) && !sees(boss, &ops_rule));
    // 결과에 팀 id 와 이름, 시작 묶음 제목에 [팀 이름]
    let got = ok(store::get(
        &db::conn(),
        who(dan),
        &json!({ "id": dev_rule }),
        today(),
    ));
    assert_eq!(got["layer"], "dev");
    assert_eq!(got["layer_name"], "개발");
    let start = ok(store::start(&db::conn(), who(dan), None, today()));
    let text = store::start_text(&[], &start, None, today());
    assert!(text.contains("[개발] 팀시험 개발 규칙"), "{text}");
    assert!(text.contains("[운영] 팀시험 운영 규칙"), "{text}");
    assert!(text.contains("팀 기억이다"), "{text}");
    // 팀 규칙도 1년 기한
    let due = got["review_due"].as_str().unwrap().to_string();
    assert!(due.as_str() > "2027-12-01", "{due}");

    // 속하지 않은 팀은 없는 팀과 같은 문장으로 거절한다
    let a = refused(write(boss, rule("팀시험 남의 팀", Some("dev"))));
    let b = refused(write(boss, rule("팀시험 없는 팀", Some("nope"))));
    assert_eq!(a, b);
    assert!(!a.contains("개발"), "{a}");
    // 속한 계정에는 자기 팀 id 를 알려 준다
    let m = refused(write(amy, rule("팀시험 남의 팀", Some("ops"))));
    assert!(
        m.contains("dev(개발 팀)") && m.contains("bare(빈 팀)") && !m.contains("운영"),
        "{m}"
    );
    // 오너 없는 팀에는 쓸 수 없다
    let m = refused(write(amy, rule("팀시험 빈 팀 규칙", Some("bare"))));
    assert!(m.contains("오너가 정해지지 않아"), "{m}");

    // amy 의 개인 기억: 개발 팀 제안의 비슷한 기억(similar)에 섞이면 안 된다
    let mine = ok(write(amy, rule("팀시험 배포 순서 규칙", None)))["id"]
        .as_str()
        .unwrap()
        .to_string();

    // 구성원의 덧붙이기는 제안이 되고, 알림과 목록은 그 팀의 오너에게만 간다
    let v = ok(write(dan, rule("팀시험 배포 순서 규칙 팀", Some("dev"))));
    let p_new = v["proposal"].as_str().unwrap().to_string();
    assert!(v["note"].as_str().unwrap().contains("개발 팀 기억"), "{v}");
    assert!(v["note"].as_str().unwrap().contains("amy"), "{v}");
    assert!(
        !v.to_string().contains(&mine),
        "오너의 개인 기억이 새지 않는다: {v}"
    );
    assert_eq!(notices(amy, &p_new), 1);
    assert_eq!(notices(boss, &p_new), 0);
    assert!(listed(amy, &p_new) && listed(dan, &p_new));
    assert!(!listed(boss, &p_new));
    assert!(ok(store::screen_proposals(&db::conn(), amy))["owner"] == true);
    let detail = sure(store::screen_proposal(&db::conn(), amy, &p_new, today())).unwrap();
    assert!(!detail.to_string().contains(&mine), "{detail}");
    assert!(sure(store::screen_proposal(&db::conn(), boss, &p_new, today())).is_none());
    // 전체 오너도 남의 팀 제안은 정하지 못한다
    let m = refused(store::approve(&db::conn(), boss, &p_new, None, today()));
    assert!(m.contains("제안이 없어요"), "{m}");
    let m = refused(store::approve(&db::conn(), dan, &p_new, None, today()));
    assert!(m.contains("제안이 없어요"), "{m}");
    let v = ok(store::approve(&db::conn(), amy, &p_new, None, today()));
    let team_new = v["id"].as_str().unwrap().to_string();
    assert!(sees(amy, &team_new) && sees(dan, &team_new) && !sees(boss, &team_new));
    let author = db::get(
        &db::conn(),
        "SELECT author_id, user_id, layer FROM pv_entries WHERE id = ?",
        params![&team_new],
    )
    .unwrap()
    .unwrap();
    assert_eq!(db::int(&author, "author_id"), Some(dan));
    assert_eq!(db::int(&author, "user_id"), None);
    assert_eq!(db::text(&author, "layer"), Some("dev"));

    // 구성원의 고치기는 제안, 오너가 반려하면 그대로
    let rev = ok(store::get(
        &db::conn(),
        who(dan),
        &json!({ "id": dev_rule }),
        today(),
    ))["rev"]
        .as_i64()
        .unwrap();
    let v = ok(write(
        dan,
        json!({ "id": dev_rule, "rev": rev, "title": "팀시험 개발 규칙 고침" }),
    ));
    let p_up = v["proposal"].as_str().unwrap().to_string();
    ok(store::reject(&db::conn(), amy, &p_up, None));
    // 오너가 바로 고친 이력에는 팀 이름 칸이 섞이지 않는다
    ok(write(
        amy,
        json!({ "id": dev_rule, "rev": rev, "title": "팀시험 개발 규칙 둘" }),
    ));
    let before = db::get(
        &db::conn(),
        "SELECT before FROM pv_history WHERE entry_id = ? AND action = 'update'",
        params![&dev_rule],
    )
    .unwrap()
    .unwrap();
    let before = db::text(&before, "before").unwrap();
    assert!(!before.contains("layer_name"), "{before}");

    // 구성원의 내리기는 제안, 그 팀 오너가 승인하면 팀 모두에게서 빠진다
    let v = ok(store::retire(
        &db::conn(),
        who(dan),
        &json!({ "id": team_new, "reason": "팀에 맞지 않음" }),
        today(),
    ));
    let p_ret = v["proposal"].as_str().unwrap().to_string();
    assert!(
        v["note"]
            .as_str()
            .unwrap()
            .contains("그 팀의 모든 계정에서 내려져요"),
        "{v}"
    );
    assert!(sees(dan, &team_new));
    refused(store::approve(&db::conn(), boss, &p_ret, None, today()));
    ok(store::approve(&db::conn(), amy, &p_ret, None, today()));
    assert!(!sees(amy, &team_new) && !sees(dan, &team_new));

    // 팀 기억은 다른 팀 기억을 가리키지 못한다(오너의 바로 쓰기, 관계, 구성원의 제안 모두)
    let mut args = rule("팀시험 운영에서 개발로", Some("ops"));
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    let m = refused(write(dan, args));
    assert!(m.contains("팀 기억이라"), "{m}");
    let mut args = rule("팀시험 운영 본문", Some("ops"));
    args["body"] = json!([{ "t": "text", "c": ["본문 ", { "memory": dev_rule }] }]);
    let m = refused(write(dan, args));
    assert!(m.contains("팀 기억이라"), "{m}");
    let m = refused(store::link(
        &db::conn(),
        who(dan),
        &json!({ "add": [{ "from": ops_rule, "rel": "related", "to": dev_rule }] }),
        today(),
    ));
    assert!(m.contains("팀 기억이라"), "{m}");
    let mut args = rule("팀시험 개발 제안 관계", Some("dev"));
    args["links"] = json!([{ "rel": "related", "to": ops_rule }]);
    let m = refused(write(dan, args));
    assert!(m.contains("같은 팀이나 전체"), "{m}");
    // 개인 기억에서 팀 기억으로는 이을 수 있다
    let mut args = rule("팀시험 개인에서 팀으로", None);
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    let mine = ok(write(dan, args))["id"].as_str().unwrap().to_string();
    // 팀 기억은 개인 기억을 가리키지 못한다(오너의 바로 쓰기, 관계, 대체 모두)
    let mut args = rule("팀시험 운영에서 개인으로", Some("ops"));
    args["links"] = json!([{ "rel": "related", "to": mine }]);
    let m = refused(write(dan, args));
    assert!(m.contains("개인 기억이라"), "{m}");
    let mut args = rule("팀시험 운영 본문 개인", Some("ops"));
    args["body"] = json!([{ "t": "text", "c": ["본문 ", { "memory": mine }] }]);
    let m = refused(write(dan, args));
    assert!(m.contains("개인 기억이라"), "{m}");
    let m = refused(store::link(
        &db::conn(),
        who(dan),
        &json!({ "add": [{ "from": ops_rule, "rel": "related", "to": mine }] }),
        today(),
    ));
    assert!(m.contains("개인 기억이라"), "{m}");
    let m = refused(store::retire(
        &db::conn(),
        who(dan),
        &json!({ "id": mine, "superseded_by": ops_rule, "reason": "팀으로 옮김" }),
        today(),
    ));
    assert!(m.contains("개인 기억이라"), "{m}");
    assert!(sees(dan, &mine));

    // 백업: 팀 기억은 team-<id> 폴더에만 있고 계정 폴더와 섞이지 않는다
    let files = sure(store::export(&db::conn()));
    assert!(files["team-dev/entries.jsonl"].contains(&dev_rule));
    assert!(files["team-ops/entries.jsonl"].contains(&ops_rule));
    assert!(files.contains_key("team-dev/members.jsonl"));
    for (path, text) in &files {
        if path.starts_with('u') && path.ends_with("/entries.jsonl") {
            assert!(!text.contains(&format!("\"id\":\"{dev_rule}\"")), "{path}");
        }
    }

    // 전체 오너도 팀에 들면 보이지만, 전체 기억에서 팀 기억은 가리키지 못한다
    sql(
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES ('dev', ?, 'member', '2026-12-17T00:00:00')",
        &[&boss],
    );
    assert!(sees(boss, &dev_rule));
    let mut args = rule("팀시험 전체에서 팀으로", Some("all"));
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    let m = refused(write(boss, args));
    assert!(m.contains("팀 기억이라"), "{m}");

    // 팀에서 빠지면 바로 안 보이고, 그 팀에 올린 자기 제안도 보지 않는다
    sql(
        "DELETE FROM pv_members WHERE layer = 'dev' AND user_id = ?",
        &[&dan],
    );
    assert!(!sees(dan, &dev_rule));
    assert!(sure(store::screen_proposal(&db::conn(), dan, &p_up, today())).is_none());
    assert!(!listed(dan, &p_up));
    // 팀이 없어지면 아무에게도 보이지 않는다
    sql("DELETE FROM pv_layers WHERE id = 'ops'", &[]);
    assert!(!sees(dan, &ops_rule));
    sql("DELETE FROM pv_layers WHERE id = 'dev'", &[]);
    for u in [boss, amy, dan] {
        assert!(!sees(u, &dev_rule), "{u}");
    }
}
