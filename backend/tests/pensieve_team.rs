//! Pensieve 팀 계층: 팀 기억은 그 팀의 구성원과 오너의 시작 묶음, 떠올리기, 화면에만 실리고, 그 팀의 오너만 바로 고친다.
//! 구성원의 쓰기, 고치기, 내리기는 제안이 되고 그 팀의 오너만 정한다. 팀 밖 계정은 찾기와 get 으로 읽기만 하고,
//! 관리자는 다른 팀에도 제안한다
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

/// 찾기와 get 으로 읽히는지(속하지 않은 팀의 기억 포함). 둘이 같아야 한다.
/// 내린 기억은 찾기에서 빠져도 id 로는 읽히므로 get 은 지금 기억일 때만 견준다
fn reads(user: i64, id: &str) -> bool {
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
    if valid(&c, id) {
        assert_eq!(found, got, "찾기와 get 이 다르다: {user} {id}");
    }
    found
}

fn valid(c: &rusqlite::Connection, id: &str) -> bool {
    db::get(c, "SELECT status FROM pv_entries WHERE id = ?", params![id])
        .unwrap()
        .is_some_and(|r| db::text(&r, "status") == Some("valid"))
}

/// 시작 묶음, 떠올리기, 화면의 내 기억 목록에 실리는지(속한 팀의 기억만). 모두 같아야 하고,
/// 실리는 지금 기억은 찾기로도 읽힌다. 화면의 하나 보기와 이력은 찾기처럼 속하지 않은 팀의 기억도 연다
fn sees(user: i64, id: &str) -> bool {
    let c = db::conn();
    let found = ok(store::screen_list(
        &c,
        user,
        "팀시험",
        None,
        None,
        "current",
        today(),
    ))
    .to_string()
    .contains(id);
    let start = ok(store::start(&c, who(user), None, today()))["global"]
        .to_string()
        .contains(id);
    let recall = sure(store::recall_docs(&c, user, today()))
        .iter()
        .any(|d| d.id == id);
    let entry = sure(store::screen_entry(&c, user, id, today())).is_some();
    let history = sure(store::screen_history(&c, user, id)).is_some();
    for (name, v) in [("시작 묶음", start), ("떠올리기", recall)] {
        assert_eq!(found, v, "화면 목록과 {name} 이 다르다: {user} {id}");
    }
    // 내린 기억은 목록에서 빠져도 id 로는 화면에 열린다. 열리는지는 읽을 수 있는지로만 정해진다
    let opens = anyone_reads(&c, user, id);
    for (name, v) in [("화면 하나", entry), ("화면 이력", history)] {
        assert_eq!(opens, v, "{name}: {user} {id}");
    }
    if valid(&c, id) {
        assert!(!found || opens, "목록에 실리면 열린다: {user} {id}");
    }
    drop(c);
    if found {
        assert!(
            reads(user, id),
            "실리는 기억은 찾기로도 읽힌다: {user} {id}"
        );
    }
    found
}

/// 소속으로 보이는지: 개인이면 그 계정, 계층이면 그 계층을 읽는 계정
fn member_reads(c: &rusqlite::Connection, user: i64, id: &str) -> bool {
    db::get(
        c,
        "SELECT 1 AS n FROM pv_entries e WHERE e.id = ?1 AND (e.user_id = ?2 OR e.layer = 'all' \
         OR e.layer IN (SELECT layer FROM pv_members WHERE user_id = ?2))",
        params![id, user],
    )
    .unwrap()
    .is_some()
}

/// 읽히는지: 소속으로 보이는 것과 남아 있는 팀의 기억
fn anyone_reads(c: &rusqlite::Connection, user: i64, id: &str) -> bool {
    member_reads(c, user, id)
        || db::get(
            c,
            "SELECT 1 AS n FROM pv_entries e JOIN pv_layers l ON l.id = e.layer \
             WHERE e.id = ? AND l.kind = 'team'",
            params![id],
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
    assert!(
        !sees(boss, &dev_rule),
        "팀 밖 계정의 묶음과 화면에 실리지 않는다"
    );
    assert!(
        reads(boss, &dev_rule),
        "팀 밖 계정도 찾기와 get 으로 읽는다"
    );
    assert!(sees(dan, &ops_rule));
    assert!(!sees(amy, &ops_rule) && !sees(boss, &ops_rule));
    assert!(reads(amy, &ops_rule) && reads(boss, &ops_rule));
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
    let zoe = user("zoe");
    let a = refused(write(zoe, rule("팀시험 남의 팀", Some("dev"))));
    let b = refused(write(zoe, rule("팀시험 없는 팀", Some("nope"))));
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
    assert!(reads(boss, &team_new));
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
    assert!(!reads(amy, &team_new) && !reads(boss, &team_new));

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
    assert!(m.contains("같은 팀 기억이나 회사 기억"), "{m}");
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

    other_team(boss, amy, dan, &dev_rule, &ops_rule);
    admin_proposes(boss, amy, dan, &dev_rule);
    personal_info(boss, amy, dan, &dev_rule);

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
    assert!(
        reads(dan, &dev_rule),
        "빠진 팀의 기억은 다른 팀 기억으로 읽힌다"
    );
    let m = refused(store::retire(
        &db::conn(),
        who(dan),
        &json!({ "id": dev_rule, "reason": "빠진 팀" }),
        today(),
    ));
    assert!(m.contains("읽기만"), "{m}");
    assert!(sure(store::screen_proposal(&db::conn(), dan, &p_up, today())).is_none());
    assert!(!listed(dan, &p_up));
    // 팀이 없어지면 아무에게도 보이지 않는다
    sql("DELETE FROM pv_layers WHERE id = 'ops'", &[]);
    assert!(!sees(dan, &ops_rule) && !reads(dan, &ops_rule) && !reads(boss, &ops_rule));
    sql("DELETE FROM pv_layers WHERE id = 'dev'", &[]);
    for u in [boss, amy, dan] {
        assert!(!sees(u, &dev_rule) && !reads(u, &dev_rule), "{u}");
    }

    screen_layers();
}

fn rev_of(user: i64, id: &str) -> i64 {
    ok(store::get(
        &db::conn(),
        who(user),
        &json!({ "id": id }),
        today(),
    ))["rev"]
        .as_i64()
        .unwrap()
}

fn search(user: i64, args: Value) -> Value {
    ok(store::search(&db::conn(), who(user), &args, today()))
}

fn result_of<'a>(out: &'a Value, id: &str) -> &'a Value {
    out["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == id)
        .unwrap_or_else(|| panic!("{id} 가 결과에 없다: {out}"))
}

/// 관리자는 속하지 않은 팀에도 제안하고, 승인은 그 팀의 오너만 한다. 승인돼도 관리자의 시작 묶음에는 실리지 않는다
fn admin_proposes(boss: i64, amy: i64, dan: i64, dev_rule: &str) {
    let screen = |u: i64, p: &str| sure(store::screen_proposal(&db::conn(), u, p, today()));
    let listed = |u: i64, p: &str| {
        ok(store::screen_proposals(&db::conn(), u))["proposals"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == p)
    };
    let mut args = rule("팀시험 관리자가 제안한 기술", Some("dev"));
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    let got = ok(write(boss, args));
    let p = got["proposal"].as_str().unwrap().to_string();
    assert_eq!(got["status"], "pending", "{got}");
    assert!(listed(boss, &p) && listed(amy, &p) && !listed(dan, &p));
    let mine = screen(boss, &p).unwrap();
    assert_eq!(
        (&mine["can_approve"], &mine["can_withdraw"]),
        (&json!(false), &json!(true))
    );
    assert!(screen(dan, &p).is_none());
    for u in [boss, dan] {
        refused(store::approve(&db::conn(), u, &p, None, today()));
    }
    let id = ok(store::approve(&db::conn(), amy, &p, None, today()))["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(sees(amy, &id) && sees(dan, &id) && !sees(boss, &id));
    let start = ok(store::start(&db::conn(), who(boss), None, today()));
    let text = store::start_text(&[], &start, None, today());
    assert!(!text.contains("관리자가 제안한 기술"), "{text}");
    assert!(
        text.contains("다른 팀: ") && text.contains("개발(dev)"),
        "{text}"
    );
    let start = ok(store::start(&db::conn(), who(dan), None, today()));
    assert_eq!(start["other_teams"], json!([]));

    // 고치기, 내리기, 기한 늘리기도 제안이 되고 기억은 그대로다. 거두면 끝난다
    let rev = rev_of(amy, &id);
    let c = db::conn();
    let args =
        json!({ "id": id, "rev": rev, "title": "팀시험 관리자가 고친 기술", "reason": "바뀜" });
    let edits = [
        ok(store::write(&c, who(boss), &args, today())),
        ok(store::retire(&c, who(boss), &args, today())),
        ok(store::extend(&c, who(boss), &args, today())),
    ];
    for e in &edits {
        ok(store::withdraw(&c, boss, e["proposal"].as_str().unwrap()));
    }
    drop(c);
    assert_eq!(rev_of(amy, &id), rev);
    ok(store::retire(
        &db::conn(),
        who(amy),
        &json!({ "id": id, "reason": "시험 끝" }),
        today(),
    ));
}

/// 속하지 않은 팀의 기억: 찾기와 get 으로 표시와 함께 읽고, 같은 점수 안에서 뒤에 서며, 쓰기와 제안은 받지 않는다.
/// 개인 기억에서는 가리킬 수 있고, 시작 묶음, 떠올리기, 프로젝트 고르기에는 실리지 않는다.
/// boss 는 어느 팀에도 속하지 않고, amy 는 dev 오너, dan 은 dev 구성원이자 ops 오너다
fn other_team(boss: i64, amy: i64, dan: i64, dev_rule: &str, ops_rule: &str) {
    let got = ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": dev_rule }),
        today(),
    ));
    assert_eq!(got["other_team"], true, "{got}");
    assert_eq!(got["layer_name"], "개발");
    assert!(got["other_team_note"].is_string(), "{got}");
    let out = search(boss, json!({ "query": "팀시험", "limit": 100 }));
    assert_eq!(result_of(&out, dev_rule)["other_team"], true);
    assert!(out["other_team_note"].is_string(), "{out}");
    // 속한 팀의 기억에는 표시가 없다
    let out = search(amy, json!({ "query": "팀시험", "limit": 100 }));
    assert!(
        result_of(&out, dev_rule).get("other_team").is_none(),
        "{out}"
    );
    assert_eq!(result_of(&out, ops_rule)["other_team"], true);
    let got = ok(store::get(
        &db::conn(),
        who(amy),
        &json!({ "id": dev_rule }),
        today(),
    ));
    assert!(got.get("other_team").is_none() && got.get("other_team_note").is_none());

    // 고치기, 내리기, 기한 늘리기, 관계의 출발은 거절하고 제안도 쌓지 않는다
    let proposals = || {
        db::get(
            &db::conn(),
            "SELECT COUNT(*) AS n FROM pv_proposals WHERE user_id = ?",
            params![amy],
        )
        .unwrap()
        .and_then(|r| db::int(&r, "n"))
        .unwrap()
    };
    let before = proposals();
    let rev = rev_of(dan, ops_rule);
    let tries: [&dyn Fn() -> store::Result<Value>; 4] = [
        &|| {
            write(
                amy,
                json!({ "id": ops_rule, "rev": rev, "title": "팀시험 남이 고침" }),
            )
        },
        &|| {
            store::retire(
                &db::conn(),
                who(amy),
                &json!({ "id": ops_rule, "reason": "남이 내림" }),
                today(),
            )
        },
        &|| {
            store::extend(
                &db::conn(),
                who(amy),
                &json!({ "id": ops_rule, "reason": "남이 확인함" }),
                today(),
            )
        },
        &|| {
            store::link(
                &db::conn(),
                who(amy),
                &json!({ "add": [{ "from": ops_rule, "rel": "related", "to": dev_rule }] }),
                today(),
            )
        },
    ];
    for t in tries {
        let m = refused(t());
        assert!(m.contains("읽기만") && m.contains("운영 팀 기억"), "{m}");
    }
    // 관계는 관리자도 다른 팀 기억에서 잇지 못한다
    refused(store::link(
        &db::conn(),
        who(boss),
        &json!({ "add": [{ "from": dev_rule, "rel": "related", "to": ops_rule }] }),
        today(),
    ));
    assert_eq!(proposals(), before);
    assert_eq!(rev_of(dan, ops_rule), rev);

    // 개인 기억에서는 속하지 않은 팀의 기억을 관계와 본문 memory 로 가리킨다
    let mut args = rule("팀시험 남의 팀 참고", None);
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    args["body"] = json!([{ "t": "text", "c": ["참고 ", { "memory": ops_rule }] }]);
    let note = ok(write(boss, args))["id"].as_str().unwrap().to_string();
    let got = ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": note }),
        today(),
    ));
    let link = got["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == dev_rule)
        .unwrap_or_else(|| panic!("{got}"));
    assert_eq!(link["other_team"], true);
    assert!(got["other_team_note"].is_string(), "{got}");
    // 화면 하나 보기도 속하지 않은 팀의 기억을 표시와 함께 관계로 보인다
    let screen = sure(store::screen_entry(&db::conn(), boss, &note, today())).unwrap();
    assert!(
        screen["links"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["id"] == dev_rule && l["other_team"] == true),
        "{screen}"
    );
    let add = json!({ "add": [{ "from": note, "rel": "related", "to": ops_rule }] });
    assert_eq!(
        ok(store::link(&db::conn(), who(boss), &add, today()))["added"],
        1
    );
    let close = json!({ "close": [{ "from": note, "rel": "related", "to": ops_rule }] });
    assert_eq!(
        ok(store::link(&db::conn(), who(boss), &close, today()))["closed"],
        1
    );
    // 전체 기억에서는 여전히 가리키지 못한다
    let mut args = rule("팀시험 전체에서 남의 팀", Some("all"));
    args["links"] = json!([{ "rel": "related", "to": dev_rule }]);
    let m = refused(write(boss, args));
    assert!(m.contains("팀 기억이라"), "{m}");

    // 같은 글이면 속한 계층의 기억이 먼저다. 다른 팀 기억을 더 늦게 고친 것으로 두어 쓴 순서로는 앞서게 한다
    let mut same = rule("팀시험 순위가같은글", None);
    same["keys"] = json!(["순위가같은글", "rank", "시험"]);
    let mine = ok(write(boss, same.clone()))["id"]
        .as_str()
        .unwrap()
        .to_string();
    same["props"] = json!({ "layer": "ops" });
    let theirs = ok(write(dan, same))["id"].as_str().unwrap().to_string();
    sql(
        "UPDATE pv_entries SET updated_at = '2000-01-01T00:00:00' WHERE id = ?",
        &[&mine],
    );
    for q in ["순위가같은글", "순위가같은글 없는낱말"] {
        let out = search(boss, json!({ "query": q }));
        let ids: Vec<&str> = out["results"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|r| r["id"].as_str())
            .collect();
        let (a, b) = (
            ids.iter().position(|x| *x == mine),
            ids.iter().position(|x| *x == theirs),
        );
        assert!(a.is_some() && b.is_some() && a < b, "{q}: {out}");
    }

    // 기한 지난 다른 팀 사실에는 확인할 사람(confirm)을 붙이지 않는다. 그 팀 오너에게는 붙는다
    let mut case = rule("팀시험 운영 사례 기한", Some("ops"));
    case["kind"] = json!("case");
    case["subtype"] = json!("fix");
    let old_case = ok(write(dan, case))["id"].as_str().unwrap().to_string();
    sql(
        "UPDATE pv_entries SET review_due = ? WHERE id = ?",
        &[
            &(today() - chrono::Duration::days(3)).to_string(),
            &old_case,
        ],
    );
    let theirs_due = search(boss, json!({ "query": "팀시험", "status": "overdue" }));
    let r = result_of(&theirs_due, &old_case);
    assert_eq!(r["status"], "overdue");
    assert!(r.get("confirm").is_none(), "{r}");
    let own_due = search(dan, json!({ "query": "팀시험", "status": "overdue" }));
    assert_eq!(result_of(&own_due, &old_case)["confirm"], "ai");

    // 다른 팀의 프로젝트와 그 must 는 작업 폴더가 맞아도 시작 묶음, 떠올리기, 프로젝트 목록에 실리지 않는다
    let project = ok(write(
        dan,
        json!({
            "kind": "project",
            "title": "팀시험 운영 프로젝트",
            "areas": ["ops"],
            "keys": ["팀시험", "project", "운영"],
            "sources": [{ "kind": "conversation" }],
            "basis": "user",
            "props": { "layer": "ops", "paths": ["~/work/opsproj"] },
        }),
    ))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mut must = rule("팀시험 운영 프로젝트 must", Some("ops"));
    must["subtype"] = json!("must");
    must["links"] = json!([{ "rel": "applies_to", "to": project }]);
    let must = ok(write(dan, must))["id"].as_str().unwrap().to_string();
    let cwd = Some("~/work/opsproj/src");
    let theirs_start = ok(store::start(&db::conn(), who(dan), cwd, today()));
    assert!(
        theirs_start["projects"].to_string().contains(&must),
        "{theirs_start}"
    );
    let start = ok(store::start(&db::conn(), who(boss), cwd, today()));
    assert_eq!(start["projects"], json!([]), "{start}");
    assert_eq!(start["current_teams"], json!([]), "{start}");
    let text = store::start_text(&[], &start, cwd, today());
    assert!(!text.contains("팀시험 운영"), "{text}");
    assert!(
        !sure(store::recall_docs(&db::conn(), boss, today()))
            .iter()
            .any(|d| d.id == must || d.id == ops_rule)
    );
    let listed = ok(store::projects(&db::conn(), who(boss), today()));
    assert!(!listed.to_string().contains(&project), "{listed}");
    // 다른 팀 프로젝트에 범위를 둔 개인 규칙은 전역 규칙으로 실리지 않는다
    let mut scoped = rule("팀시험 남의 프로젝트에 둔 개인 규칙", None);
    scoped["links"] = json!([{ "rel": "applies_to", "to": project }]);
    let scoped = ok(write(boss, scoped))["id"].as_str().unwrap().to_string();
    for cwd in [None, cwd] {
        let start = ok(store::start(&db::conn(), who(boss), cwd, today()));
        assert!(!start.to_string().contains(&scoped), "{start}");
    }
    // 찾기로는 읽힌다
    assert!(reads(boss, &must) && reads(boss, &project));
    let out = search(boss, json!({ "project": project }));
    assert!(out["results"].to_string().contains(&must), "{out}");
}

/// 계층 기억(전체, 팀)의 쓰기와 제안은 전화번호, 계좌번호, 이메일 주소를 거절하고, 개인 기억은 그대로 둔다
fn personal_info(boss: i64, amy: i64, dan: i64, dev_rule: &str) {
    let with = |title: &str, text: &str, layer: Option<&str>| {
        let mut v = rule(title, layer);
        v["body"] = json!([{ "t": "text", "c": [text] }]);
        v
    };
    for (text, what) in [
        ("담당 010-1234-5678 로 연락", "전화번호"),
        ("대표 02-123-4567", "전화번호"),
        ("+82 10 1234 5678", "전화번호"),
        ("입금 110-123-456789", "계좌번호"),
        ("담당 kim.lee@company.co.kr", "이메일 주소"),
    ] {
        let m = refused(write(amy, with("팀시험 연락처", text, Some("dev"))));
        assert!(m.contains(what), "{text}: {m}");
        // 개인 기억은 막지 않는다
        ok(write(amy, with("팀시험 개인 연락처", text, None)));
    }
    // 사람의 연락처가 아닌 모양은 받는다
    ok(write(
        amy,
        with(
            "팀시험 연락처 아님",
            "git@github.com:owner/repo 를 2026-12-18 에 1.2.3 으로, noreply@anthropic.com, user@example.com, 포트 8080, 커밋 7683be3, 출처 owner/cwiz-2.0@CLAUDE.md, donote@README.md",
            Some("dev"),
        ),
    ));
    // 구성원의 제안도 같은 검사를 받아 쌓이지 않는다
    let m = refused(write(
        dan,
        with("팀시험 제안 연락처", "dan@corp.io", Some("dev")),
    ));
    assert!(m.contains("이메일 주소"), "{m}");
    // 고치기는 그 기억의 계층으로 본다(전체 기억을 id 로 고칠 때도)
    let all = ok(write(boss, rule("팀시험 전체 규칙 연락처", Some("all"))))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let m = refused(write(
        boss,
        json!({ "id": all, "rev": 1, "title": "팀시험 전체 010-9876-5432" }),
    ));
    assert!(m.contains("전화번호"), "{m}");
    let rev = rev_of(amy, dev_rule);
    let m = refused(write(
        amy,
        json!({ "id": dev_rule, "rev": rev, "add_sources": [{ "kind": "conversation", "note": "a@corp.io 가 알림" }] }),
    ));
    assert!(m.contains("이메일 주소"), "{m}");
    let m = refused(write(
        amy,
        json!({ "id": dev_rule, "rev": rev, "title": "팀시험 개발 규칙 셋", "reason": "010-1111-2222 가 말함" }),
    ));
    assert!(m.contains("전화번호"), "{m}");
    assert_eq!(rev_of(amy, dev_rule), rev);
    let m = refused(write(
        amy,
        with("팀시험 경로 연락처", "담당/kim@corp.io", Some("dev")),
    ));
    assert!(m.contains("이메일 주소"), "{m}");
    // 계층 기억의 내리기, 연장, 관계의 이유도 같다(구성원의 제안 포함). 개인 기억은 받는다
    let m = refused(store::retire(
        &db::conn(),
        who(dan),
        &json!({ "id": dev_rule, "reason": "010-1111-2222 가 그만 쓰자고 함" }),
        today(),
    ));
    assert!(m.contains("전화번호"), "{m}");
    let m = refused(store::extend(
        &db::conn(),
        who(amy),
        &json!({ "id": dev_rule, "reason": "a@corp.io 에 확인" }),
        today(),
    ));
    assert!(m.contains("이메일 주소"), "{m}");
    let all2 = ok(write(boss, rule("팀시험 전체 규칙 둘", Some("all"))))["id"]
        .as_str()
        .unwrap()
        .to_string();
    let add =
        json!({ "add": [{ "from": all, "rel": "related", "to": all2 }], "reason": "02-123-4567" });
    let m = refused(store::link(&db::conn(), who(boss), &add, today()));
    assert!(m.contains("전화번호"), "{m}");
    let mine = ok(write(amy, rule("팀시험 개인 이유", None)))["id"]
        .as_str()
        .unwrap()
        .to_string();
    ok(store::retire(
        &db::conn(),
        who(amy),
        &json!({ "id": mine, "reason": "010-1111-2222 가 그만 쓰자고 함" }),
        today(),
    ));
    assert_eq!(rev_of(amy, dev_rule), rev);
}

/// 화면 목록을 계층으로 거르면 결과와 모든 개수가 그 계층의 것만 센다
fn screen_layers() {
    let eve = user("eve");
    let fay = user("fay");
    team("qa", "검수", &[(eve, "owner"), (fay, "member")]);
    team("doc", "문서", &[(eve, "member")]);
    team("far", "먼", &[(fay, "owner")]);
    let new = |by: i64, title: &str, layer: Option<&str>| {
        ok(write(by, rule(title, layer)))["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let live = new(eve, "계층시험 검수 유효", Some("qa"));
    let late = new(eve, "계층시험 검수 기한 지남", Some("qa"));
    let gone = new(eve, "계층시험 검수 내림", Some("qa"));
    let own = new(eve, "계층시험 개인", None);
    let far = new(fay, "계층시험 먼 팀", Some("far"));
    sql(
        "UPDATE pv_entries SET review_due = '2000-01-01' WHERE id = ?",
        &[&late],
    );
    ok(store::retire(
        &db::conn(),
        who(eve),
        &json!({ "id": gone, "reason": "시험" }),
        today(),
    ));

    let list = |by: i64, only: Option<&str>, which: &str| {
        ok(store::screen_list(
            &db::conn(),
            by,
            "",
            None,
            only,
            which,
            today(),
        ))
    };
    let ids = |v: &Value| -> Vec<String> {
        let mut x: Vec<String> = v["results"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect();
        x.sort();
        x
    };
    let sorted = |x: &[&String]| {
        let mut x: Vec<String> = x.iter().map(|s| s.to_string()).collect();
        x.sort();
        x
    };

    // 거르지 않으면 개인과 팀이 섞여 나오고, 고를 수 있는 팀은 속한 팀뿐이다
    let v = list(eve, None, "current");
    let all = ids(&v);
    assert!(all.contains(&live) && all.contains(&late) && all.contains(&own));
    assert!(!all.contains(&far));
    assert_eq!(
        v["teams"],
        json!([{ "id": "qa", "name": "검수" }, { "id": "doc", "name": "문서" }])
    );

    // 팀: 구성원에게도 같은 결과와 개수
    for by in [eve, fay] {
        let v = list(by, Some("qa"), "current");
        assert_eq!(ids(&v), sorted(&[&live, &late]), "{v}");
        assert_eq!(v["counts"]["rule"], 1, "{v}");
        assert_eq!(v["overdue"], 1, "{v}");
        assert_eq!(v["stored"], 3, "{v}");
        assert_eq!(ids(&list(by, Some("qa"), "overdue")), sorted(&[&late]));
        assert_eq!(ids(&list(by, Some("qa"), "retired")), sorted(&[&gone]));
    }

    // 개인과 전체
    let v = list(eve, Some("personal"), "current");
    assert_eq!(ids(&v), sorted(&[&own]));
    assert_eq!((&v["counts"]["rule"], &v["stored"]), (&json!(1), &json!(1)));
    let v = list(eve, Some("all"), "current");
    assert!(
        v["results"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["layer"] == "all"),
        "{v}"
    );
    assert!(!ids(&v).is_empty());

    // 기억 없는 팀은 비어 있고, 속하지 않은 팀은 고르면 읽기로 보인다
    let v = list(eve, Some("doc"), "current");
    assert!(ids(&v).is_empty());
    assert_eq!(v["stored"], 0);
    let v = list(eve, Some("far"), "current");
    assert_eq!(ids(&v), sorted(&[&far]), "{v}");
    assert_eq!(v["results"][0]["other_team"], true, "{v}");
    assert_eq!(v["stored"], 1, "{v}");
    assert_eq!(list(eve, Some("nope"), "current")["stored"], 0);
    assert!(v["others"].to_string().contains("\"far\""), "{v}");
    assert!(!v["others"].to_string().contains("\"qa\""), "{v}");

    // 모든 기억은 내 기억에 속하지 않은 팀의 기억을 더한다
    let every = list(eve, Some("every"), "current");
    let mut want = all.clone();
    want.push(far.clone());
    want.sort();
    assert_eq!(ids(&every), want, "{every}");
    assert_eq!(
        every["stored"].as_u64(),
        Some(
            v["stored"].as_u64().unwrap() + list(eve, None, "current")["stored"].as_u64().unwrap()
        )
    );

    // 속하지 않은 팀의 기억도 화면에서 열리고 관계도에 실린다
    let c = db::conn();
    assert!(sure(store::screen_entry(&c, eve, &far, today())).is_some());
    let g = ok(store::screen_graph(&c, eve, today()));
    assert!(g["memories"].to_string().contains(&far), "{g}");
}
