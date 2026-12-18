//! Pensieve 기한: 기한 지남은 모든 계정에 보이고, 사실은 기한 뒤 30일이 더 지나면 만료(찾기 뒤로,
//! 시작 묶음과 떠올리기에서 빠짐)되며, 사용자가 정한 선호 규칙은 만료되지 않고 쓴 계정에만 묻는다.
//! 기다리는 연장 제안은 계정마다 쌓이지 않고 그동안 만료로 넘기지 않는다
use chrono::{Days, NaiveDate};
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

fn who(user: i64) -> Who {
    Who { user, key: None }
}

fn after(days: u64) -> NaiveDate {
    today().checked_add_days(Days::new(days)).unwrap()
}

fn day(d: NaiveDate) -> String {
    d.format("%Y-%m-%d").to_string()
}

/// 기억 하나를 쓰고 id 를 돌려준다. `extra` 의 칸이 기본 칸을 덮는다
fn write(user: i64, kind: &str, title: &str, extra: Value) -> String {
    let mut args = json!({
        "kind": kind,
        "subtype": if kind == "rule" { "default" } else { "fix" },
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 본문")] }],
        "areas": ["tools"],
        "keys": ["기한시험", "due", "시험"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    if kind == "project" {
        args.as_object_mut().unwrap().remove("subtype");
    }
    for (k, v) in extra.as_object().unwrap() {
        args[k] = v.clone();
    }
    ok(store::write(&db::conn(), who(user), &args, today()))["id"]
        .as_str()
        .unwrap()
        .to_string()
}

fn status(user: i64, id: &str, on: NaiveDate) -> Value {
    ok(store::get(&db::conn(), who(user), &json!({ "id": id }), on))["status"].clone()
}

fn bundle(user: i64, cwd: Option<&str>, on: NaiveDate) -> String {
    let c = db::conn();
    let house = store::house_rules(&c, who(user), on).ok().unwrap();
    let start = ok(store::start(&c, who(user), cwd, on));
    store::start_text(&house, &start, cwd, on)
}

fn due_ids(user: i64, on: NaiveDate) -> Vec<String> {
    ok(store::due(&db::conn(), who(user), &json!({}), on))["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap().to_string())
        .collect()
}

fn found(user: i64, query: &str, on: NaiveDate) -> Vec<(String, String)> {
    ok(store::search(
        &db::conn(),
        who(user),
        &json!({ "query": query }),
        on,
    ))["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| {
            (
                v["id"].as_str().unwrap().to_string(),
                v["status"].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn pending_extends(id: &str) -> i64 {
    db::get(
        &db::conn(),
        "SELECT COUNT(*) AS n FROM pv_proposals WHERE entry_id = ? AND action = 'extend' AND status = 'pending'",
        params![id],
    )
    .unwrap()
    .and_then(|r| db::int(&r, "n"))
    .unwrap()
}

#[tokio::test]
async fn pensieve_due() {
    let dir = std::env::temp_dir().join(format!("donote-pv-due-{}", std::process::id()));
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
    let alice = user("alice");
    let bob = user("bob");
    let all = json!({ "layer": "all" });

    // 전체 계층: 사례(사실), 사용자가 정한 선호 규칙, 사실 표시가 있는 사용자 규칙, AI 추론 규칙
    let case = write(boss, "case", "기한시험 전체 사례", json!({ "props": all }));
    let pref = write(boss, "rule", "기한시험 선호 규칙", json!({ "props": all }));
    let fact_rule = write(
        boss,
        "rule",
        "기한시험 값이 든 사용자 규칙",
        json!({ "props": { "layer": "all", "fact": true } }),
    );
    let ai_rule = write(
        boss,
        "rule",
        "기한시험 추론 규칙",
        json!({ "props": all, "basis": "ai" }),
    );

    // 사례 기한(90일) 뒤 10일: 모든 계정에 기한 지남이 보이고, 오너만 챙길 목록에 받는다
    let late = after(100);
    for u in [boss, alice] {
        assert_eq!(status(u, &case, late), "overdue", "계정 {u}");
    }
    let g = ok(store::get(
        &db::conn(),
        who(alice),
        &json!({ "id": case }),
        late,
    ));
    assert_eq!(g["status"], "overdue");
    assert_eq!(g["confirm"], "ai");
    let s = ok(store::search(
        &db::conn(),
        who(alice),
        &json!({ "query": "전체 사례" }),
        late,
    ));
    assert_eq!(s["results"][0]["confirm"], "ai", "{s}");
    assert!(due_ids(boss, late).contains(&case));
    assert!(
        !due_ids(alice, late).contains(&case),
        "남의 계층 사실은 근거로 쓸 때 확인한다"
    );
    let tb = bundle(boss, None, late);
    assert!(tb.contains("기한 지난 사실 1개"), "{tb}");
    let ta = bundle(alice, None, late);
    assert!(!ta.contains("기한 지난 사실"), "{ta}");

    // 기한 뒤 31일: 사실은 만료, 찾기에는 남되 시작 묶음과 떠올리기에서 빠진다
    let gone = after(121);
    assert_eq!(status(alice, &case, gone), "expired");
    assert!(
        found(alice, "전체 사례", gone)
            .iter()
            .any(|(id, st)| id == &case && st == "expired")
    );
    assert!(
        !store::recall_docs(&db::conn(), alice, gone)
            .ok()
            .unwrap()
            .iter()
            .any(|d| d.id == case)
    );
    let tb = bundle(boss, None, gone);
    assert!(tb.contains("(만료 1개는 묶음에서 빠짐)"), "{tb}");

    // 전체 규칙 기한(365일) 뒤 31일: AI 추론과 사실 표시 규칙은 만료, 선호 규칙은 기한 지남에 머문다
    let year = after(396);
    assert_eq!(status(alice, &ai_rule, year), "expired");
    assert_eq!(status(alice, &fact_rule, year), "expired");
    assert_eq!(status(alice, &pref, year), "overdue");
    // 2년 뒤에도 선호 규칙은 만료되지 않는다
    assert_eq!(status(alice, &pref, after(730)), "overdue");
    for (u, t) in [
        (boss, bundle(boss, None, year)),
        (alice, bundle(alice, None, year)),
    ] {
        assert!(
            !t.contains(&format!("({ai_rule})")),
            "만료는 싣지 않는다 {u}: {t}"
        );
        assert!(!t.contains(&format!("({fact_rule})")), "{u}: {t}");
        let l = t
            .lines()
            .find(|l| l.contains(&format!("({pref})")))
            .unwrap_or_else(|| panic!("선호 규칙은 실린다 {u}: {t}"));
        assert!(l.contains("기한 지남"), "{l}");
    }
    // 선호 규칙은 쓴 계정에만 묻는다
    let tb = bundle(boss, None, year);
    assert!(tb.contains("선호 규칙 1개는 첫 작업"), "{tb}");
    assert!(!bundle(alice, None, year).contains("선호 규칙 1개는"));
    let d = ok(store::due(&db::conn(), who(boss), &json!({}), year));
    let p = d["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["id"] == pref.as_str())
        .unwrap();
    assert_eq!(p["confirm"], "author");
    assert!(d["note"].is_string());
    assert!(!due_ids(alice, year).contains(&pref));
    // 떠올리기는 기한 지난 선호 규칙은 넣고 만료된 규칙은 뺀다
    let docs = store::recall_docs(&db::conn(), alice, year).ok().unwrap();
    assert!(docs.iter().any(|d| d.id == pref));
    assert!(!docs.iter().any(|d| d.id == ai_rule));

    // 찾기 순위(같은 점수일 때): 만료는 모두에게 뒤로, 기한 지남은 오너에게만 유효 뒤로
    let on = after(200);
    let fresh = write(
        boss,
        "case",
        "기한순서 셋째",
        json!({ "props": all, "review_due": day(after(300)) }),
    );
    let stale = write(
        boss,
        "case",
        "기한순서 첫째",
        json!({ "props": all, "review_due": day(after(90)) }),
    );
    let older = write(
        boss,
        "case",
        "기한순서 둘째",
        json!({ "props": all, "review_due": day(after(180)) }),
    );
    assert_eq!(
        found(boss, "기한순서", on),
        vec![
            (fresh.clone(), "valid".to_string()),
            (older.clone(), "overdue".to_string()),
            (stale.clone(), "expired".to_string()),
        ]
    );
    let order = found(alice, "기한순서", on);
    assert_eq!(
        order.last().unwrap(),
        &(stale.clone(), "expired".to_string())
    );
    let pos = |id: &str| order.iter().position(|(x, _)| x == id).unwrap();
    assert_eq!(
        order[pos(&older)].1,
        "overdue",
        "구성원에게도 기한 지남이 보인다"
    );

    // 연장: 오너 아닌 두 계정이 확인해도 제안은 하나만 기다리고, 그동안 만료로 넘기지 않는다
    let late = after(100);
    let p1 = ok(store::extend(
        &db::conn(),
        who(alice),
        &json!({ "id": case, "reason": "설정 파일로 확인함" }),
        late,
    ));
    let p2 = ok(store::extend(
        &db::conn(),
        who(bob),
        &json!({ "id": case, "reason": "문서로 확인함" }),
        late,
    ));
    assert_eq!(p1["proposal"], p2["proposal"], "{p1} {p2}");
    assert_eq!(pending_extends(&case), 1);
    assert_eq!(
        status(alice, &case, gone),
        "overdue",
        "기다리는 연장이 있으면 만료가 아니다"
    );
    let s = ok(store::search(
        &db::conn(),
        who(bob),
        &json!({ "query": "전체 사례" }),
        gone,
    ));
    assert_eq!(s["results"][0]["extend_waiting"], true, "{s}");
    let g = ok(store::get(
        &db::conn(),
        who(bob),
        &json!({ "id": case }),
        gone,
    ));
    assert_eq!(g["extend_waiting"], true, "{g}");
    assert!(
        store::recall_docs(&db::conn(), alice, gone)
            .ok()
            .unwrap()
            .iter()
            .any(|d| d.id == case),
        "만료가 아니라 떠올리기에 남는다"
    );
    // 오너가 승인하면 기한이 늘어 유효로 돌아온다
    let pid = p1["proposal"].as_str().unwrap();
    ok(store::approve(&db::conn(), boss, pid, None, gone));
    assert_eq!(status(alice, &case, gone), "valid");
    assert_eq!(pending_extends(&case), 0);

    // 만료된 개인 사실도 연장하면 되살아난다
    let mine = write(alice, "case", "기한시험 개인 사례", json!({}));
    assert_eq!(status(alice, &mine, gone), "expired");
    let v = ok(store::extend(
        &db::conn(),
        who(alice),
        &json!({ "id": mine, "reason": "코드로 확인함" }),
        gone,
    ));
    assert_eq!(v["status"], "valid");
    assert_eq!(status(alice, &mine, gone), "valid");

    // 프로젝트 절에서도 만료된 사례는 빠진다
    let proj = write(
        alice,
        "project",
        "기한시험 앱",
        json!({ "props": { "paths": ["~/workspace/duetest"] } }),
    );
    let pcase = write(
        alice,
        "case",
        "기한시험 앱 사례",
        json!({ "links": [{ "rel": "applies_to", "to": proj }] }),
    );
    let cwd = Some("~/workspace/duetest");
    assert!(bundle(alice, cwd, late).contains(&format!("({pcase})")));
    assert!(!bundle(alice, cwd, gone).contains(&format!("({pcase})")));
}
