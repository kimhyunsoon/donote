//! Pensieve 시작 묶음의 권한과 몫: 전체 안의 규칙은 오너가 표시한 것만, 다른 계층은 안의 규칙이 아니다.
//! 기억이 많아도 묶음은 START_MAX 안이고 지금 프로젝트의 must 는 상한 안이면 빠지지 않는다
use donote_backend::bootstrap;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::pensieve::reads;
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

fn who(user: i64) -> Who {
    Who { user, key: None }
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

fn rule(title: &str, subtype: &str, keys: Value, props: Value) -> Value {
    json!({
        "kind": "rule",
        "subtype": subtype,
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 첫 줄")] }, { "t": "text", "c": [format!("{title} 둘째 줄")] }],
        "areas": ["tools"],
        "keys": keys,
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
        "props": props,
    })
}

fn write(user: i64, args: Value) -> Value {
    ok(store::write(&db::conn(), who(user), &args, today()))
}

fn house_ids(user: i64) -> Vec<String> {
    ok(store::house_rules(&db::conn(), who(user), today()).map(Value::from))
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

fn rev(id: &str) -> i64 {
    let boss = id_of("boss");
    ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": id }),
        today(),
    ))["rev"]
        .as_i64()
        .unwrap()
}

fn bundle(user: i64, cwd: Option<&str>) -> String {
    let c = db::conn();
    let house = ok(store::house_rules(&c, who(user), today()).map(Value::from));
    let start = ok(store::start(&c, who(user), cwd, today()));
    store::start_text(house.as_array().unwrap(), &start, cwd, today())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_house() {
    let dir = std::env::temp_dir().join(format!("donote-pv-house-{}", std::process::id()));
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
    let boss = id_of("boss");
    let amy = user("amy");
    let keys = json!(["pensieve", "펜시브", "안시험"]);

    // 표시 없이 key 만 있는 전체 규칙은 안의 규칙이 아니고 결과가 알린다
    let plain = write(
        boss,
        rule(
            "안시험 표시 없는 전체",
            "must",
            keys.clone(),
            json!({ "layer": "all" }),
        ),
    );
    assert!(plain["house_note"].is_string(), "{plain}");
    let plain = plain["id"].as_str().unwrap().to_string();
    assert!(!house_ids(amy).contains(&plain));

    // 오너가 표시한 전체 규칙은 모든 계정의 안의 규칙이다
    let marked = write(
        boss,
        rule(
            "안시험 표시한 전체",
            "must",
            keys.clone(),
            json!({ "layer": "all", "house": true }),
        ),
    );
    assert!(marked.get("house_note").is_none(), "{marked}");
    let marked = marked["id"].as_str().unwrap().to_string();
    assert!(house_ids(amy).contains(&marked) && house_ids(boss).contains(&marked));

    // 오너가 props 를 통째로 바꿔도 house 를 적지 않으면 표시가 남는다
    write(
        boss,
        json!({ "id": marked, "rev": rev(&marked), "props": { "phase": "write" } }),
    );
    assert!(house_ids(amy).contains(&marked));

    // 제안에 실은 표시는 떼어 쌓고, 승인해도 안의 규칙이 되지 않는다
    let p = write(
        amy,
        rule(
            "안시험 제안한 전체",
            "must",
            keys.clone(),
            json!({ "layer": "all", "house": true }),
        ),
    );
    let pid = p["proposal"].as_str().unwrap().to_string();
    let payload: Value = db::get(
        &db::conn(),
        "SELECT payload FROM pv_proposals WHERE id = ?",
        params![&pid],
    )
    .unwrap()
    .and_then(|r| db::text(&r, "payload").and_then(|t| serde_json::from_str(t).ok()))
    .unwrap();
    assert!(payload["props"].get("house").is_none(), "{payload}");
    let made = ok(store::approve(&db::conn(), boss, &pid, None, today()));
    let made = made["id"].as_str().unwrap().to_string();
    assert!(!house_ids(amy).contains(&made) && !house_ids(boss).contains(&made));

    // 표시된 규칙을 고치는 제안이 house 를 false 로 실어도 승인 뒤 표시가 남는다
    let p = write(
        amy,
        json!({ "id": marked, "rev": rev(&marked), "title": "안시험 표시한 전체 고침", "props": { "house": false } }),
    );
    let pid = p["proposal"].as_str().unwrap().to_string();
    ok(store::approve(&db::conn(), boss, &pid, None, today()));
    assert!(house_ids(amy).contains(&marked));

    // 팀 계층(개인도 전체도 아닌 계층)의 규칙은 key 가 있어도 안의 규칙이 아니다
    let team = write(amy, rule("안시험 팀 규칙", "must", keys.clone(), json!({})));
    assert!(team["house_note"].is_string(), "{team}");
    let team = team["id"].as_str().unwrap().to_string();
    assert!(
        !house_ids(amy).contains(&team),
        "개인 계층도 표시가 없으면 안의 규칙이 아니다"
    );
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET props = json_set(props, '$.house', json('true')) WHERE id = ?",
        params![&team],
    )
    .unwrap();
    assert!(
        house_ids(amy).contains(&team),
        "표시한 개인 규칙이면 안의 규칙이다"
    );
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET layer = 'team_x', user_id = NULL WHERE id = ?",
        params![&team],
    )
    .unwrap();
    assert!(!house_ids(amy).contains(&team));
    assert!(!bundle(amy, None).contains(&format!("({team})\n  ")));

    // 옮기기: 표시가 하나라도 있으면 아무것도 하지 않는다. 없으면 key pensieve 가 붙은 전체 규칙에 붙인다
    assert_eq!(store::mark_house(&db::conn()).ok(), Some(0));
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET props = json_remove(props, '$.house') WHERE layer = 'all'",
        params![],
    )
    .unwrap();
    assert!(!house_ids(amy).contains(&marked));
    assert_eq!(store::mark_house(&db::conn()).ok(), Some(3));
    assert!(house_ids(amy).contains(&marked) && house_ids(amy).contains(&plain));
    assert_eq!(store::mark_house(&db::conn()).ok(), Some(0));
    // 오너가 모두 끈(false) 뒤에도 다시 붙이지 않는다
    db::run(
        &db::conn(),
        "UPDATE pv_entries SET props = json_set(props, '$.house', json('false')) WHERE layer = 'all'",
        params![],
    )
    .unwrap();
    assert_eq!(store::mark_house(&db::conn()).ok(), Some(0));
    assert!(house_ids(amy).is_empty());

    // must 상한: 이 계정의 전역 must 가 상한을 넘으면 쓸 때 알린다
    let ben = user("ben");
    let kw = json!(["상한시험", "cap", "상한"]);
    for i in 0..store::MUST_MAX_PERSONAL {
        let v = write(
            ben,
            rule(&format!("상한시험 전역 {i}"), "must", kw.clone(), json!({})),
        );
        assert!(v.get("must_note").is_none(), "{i} {v}");
    }
    let v = write(
        ben,
        rule("상한시험 전역 넘침", "must", kw.clone(), json!({})),
    );
    assert!(v["must_note"].as_str().unwrap().contains("상한"), "{v}");

    // 프로젝트 must 상한도 프로젝트마다 센다
    let proj = write(
        ben,
        json!({
            "kind": "project", "title": "상한시험 앱", "body": [{ "t": "text", "c": ["앱"] }],
            "areas": ["dev"], "keys": ["상한시험", "app", "앱"], "sources": [{ "kind": "conversation" }],
            "basis": "user", "props": { "paths": ["~/work/capapp"] },
        }),
    );
    let proj = proj["id"].as_str().unwrap().to_string();
    let mut last = Value::Null;
    for i in 0..=store::MUST_MAX_PROJECT {
        let mut a = rule(
            &format!("상한시험 프로젝트 {i}"),
            "must",
            kw.clone(),
            json!({}),
        );
        a["links"] = json!([{ "rel": "applies_to", "to": proj }]);
        last = write(ben, a);
    }
    assert!(
        last["must_note"].as_str().unwrap().contains("상한시험 앱"),
        "{last}"
    );

    // 연결 기다림은 전체 계층의 오너의 쓰임에만 실린다
    reads::waited(
        &db::conn(),
        "pensieve_search",
        std::time::Duration::from_micros(1500),
        std::time::Duration::from_millis(3),
    );
    reads::waited(
        &db::conn(),
        "pensieve_write",
        std::time::Duration::from_millis(60),
        std::time::Duration::from_millis(5),
    );
    let u = ok(reads::usage(&db::conn(), who(boss), &json!({}), today()));
    assert_eq!(u["db_wait"]["read"]["n"], 1, "{u}");
    assert_eq!(u["db_wait"]["read"]["wait_p95_ms"], 1.5);
    assert_eq!(u["db_wait"]["write"]["wait_max_ms"], 60);
    assert_eq!(u["db_wait"]["write"]["slow_days"], 1);
    let u = ok(reads::usage(&db::conn(), who(amy), &json!({}), today()));
    assert!(u.get("db_wait").is_none());
}

/// 기억이 많은 계정: 묶음은 START_MAX 안이고, 상한 안의 프로젝트 must 는 하나도 빠지지 않고, 알림도 남는다
#[test]
fn start_budget_many() {
    let today = chrono::NaiveDate::from_ymd_opt(2026, 12, 17).unwrap();
    let long = "가".repeat(110);
    let house: Vec<Value> = (0..11)
        .map(|i| json!({ "id": format!("m_h{i}"), "title": format!("안의 규칙 {i} {}", "나".repeat(30)), "layer": "all", "text": format!("{long}\n{long}"), "phase": if i % 2 == 0 { "write" } else { "read" } }))
        .collect();
    let mut global = vec![];
    for i in 0..105 {
        global.push(json!({ "id": format!("m_gm{i}"), "kind": "rule", "subtype": "must", "title": format!("전역 지킬 것 {i} {}", "다".repeat(30)), "basis": "user", "status": "valid", "layer": "personal", "line": long, "keys": ["배포", "deploy"] }));
    }
    for i in 0..175 {
        global.push(json!({ "id": format!("m_gd{i}"), "kind": "rule", "subtype": "default", "title": format!("전역 기본 {i} {}", "라".repeat(30)), "basis": "user", "status": "valid", "layer": "personal", "keys": ["화면", "ui"] }));
    }
    let project = |p: &str, musts: usize| {
        let mut items = vec![];
        for i in 0..musts {
            items.push(json!({ "id": format!("m_{p}m{i}"), "kind": "rule", "subtype": "must", "title": format!("{p} 지킬 것 {i} {}", "마".repeat(30)), "basis": "user", "status": "valid", "line": long }));
        }
        for i in 0..20 {
            items.push(json!({ "id": format!("m_{p}d{i}"), "kind": "rule", "subtype": "default", "title": format!("{p} 기본 {i}"), "basis": "user", "status": "valid" }));
        }
        for i in 0..40 {
            items.push(json!({ "id": format!("m_{p}c{i}"), "kind": "case", "subtype": "fix", "title": format!("{p} 사례 {i}"), "basis": "ai", "status": "valid" }));
        }
        json!({ "id": format!("m_{p}"), "title": p, "items": items })
    };
    let start = json!({
        "global": global,
        "projects": [project("pa", store::MUST_MAX_PROJECT), project("pb", store::MUST_MAX_PROJECT)],
        "overdue": 4, "overdue_facts": 4, "improve": 2, "improve_ripe": [],
        "rejected": { "total": 3, "top": { "why": "keys 는 글자의 목록이어야 해요", "n": 2 } },
    });
    let text = store::start_text(&house, &start, Some("~/work/a"), today);
    assert!(
        text.chars().count() <= store::START_HOOK_MAX,
        "{}",
        text.chars().count()
    );
    // 몫을 넘어 더 실은 것은 개인과 전체의 기본 규칙과 그 정리 제안 줄뿐이다
    let rest = |text: &str| {
        text.lines()
            .filter(|l| !l.contains("(m_gd") && !l.starts_with("(기본 규칙 "))
            .map(|l| l.chars().count() + 1)
            .sum::<usize>()
    };
    assert!(rest(&text) <= store::START_MAX, "{}", rest(&text));
    assert!(text.contains("(m_gd0)") && text.contains("(기본 규칙 "));
    for p in ["pa", "pb"] {
        for i in 0..store::MUST_MAX_PROJECT {
            assert!(text.contains(&format!("(m_{p}m{i})")), "{p} {i}\n{text}");
        }
    }
    for i in 0..11 {
        assert!(text.contains(&format!("(m_h{i})")), "안의 규칙 {i}");
    }
    assert!(
        text.contains("기한 지난 사실 4개")
            && text.contains("개선 후보 2개")
            && text.contains("쓰기 거절 3번")
    );
    assert!(!text.contains("빠진 기억의 주제"), "{text}");
    assert!(text.contains("(사례와 할 일 40개는 길어서 뺐다"), "{text}");
    assert!(text.contains("must") && text.contains("를 뺐다"));
    // 상한 밖의 전역 must 는 첫 줄 없이 실린다
    assert!(!text.contains(&format!("(m_gm{}): ", store::MUST_MAX_PERSONAL)));

    // 제목이 가장 긴(80자) must 가 맞는 프로젝트 셋에 상한까지 있어도 하나도 빠지지 않는다
    let title80 = "바".repeat(80);
    let wide = |p: &str| {
        let items: Vec<Value> = (0..store::MUST_MAX_PROJECT)
            .map(|i| json!({ "id": format!("m_{p}w{i}"), "kind": "rule", "subtype": "must", "title": title80, "basis": "ai", "status": "overdue", "layer": "all", "line": long }))
            .collect();
        json!({ "id": format!("m_{p}"), "title": format!("{p} {}", "사".repeat(60)), "items": items })
    };
    let mut start3 = start.clone();
    start3["projects"] = json!([wide("qa"), wide("qb"), wide("qc")]);
    let text = store::start_text(&house, &start3, Some("~/work/a"), today);
    assert!(
        text.chars().count() <= store::START_HOOK_MAX,
        "{}",
        text.chars().count()
    );
    assert!(rest(&text) <= store::START_MAX, "{}", rest(&text));
    for p in ["qa", "qb", "qc"] {
        for i in 0..store::MUST_MAX_PROJECT {
            assert!(text.contains(&format!("(m_{p}w{i})")), "{p} {i}");
        }
    }
    assert!(text.contains("기한 지난 사실 4개") && text.contains("쓰기 거절 3번"));

    // manual 은 싣지 않고, always 는 같은 범위에서 먼저 싣는다
    let small = json!({
        "global": [
            { "id": "m_on", "kind": "rule", "subtype": "default", "title": "늘 싣는 것", "basis": "ai", "status": "valid", "load": "always" },
            { "id": "m_off", "kind": "rule", "subtype": "default", "title": "손으로만", "basis": "user", "status": "valid", "load": "manual" },
        ],
        "projects": [], "overdue": 0,
    });
    let text = store::start_text(&[], &small, None, today);
    assert!(text.contains("(m_on)") && !text.contains("(m_off)") && text.contains("기억 1개"));
}
