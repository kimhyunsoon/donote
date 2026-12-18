//! Pensieve 시작 묶음의 계층 우선순위: 팀 규칙은 팀마다 절을 따로 두고 지금 프로젝트의 팀을 먼저 싣는다.
//! 몫이 모자라면 다른 팀 것부터 줄이고, must 는 빠지지 않는다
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

fn who(user: i64) -> Who {
    Who { user, key: None }
}

fn id_of(c: &rusqlite::Connection, name: &str) -> i64 {
    db::get(c, "SELECT id FROM users WHERE username = ?", params![name])
        .unwrap()
        .and_then(|r| db::int(&r, "id"))
        .unwrap()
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

fn team(id: &str, name: &str, owner: i64) {
    let c = db::conn();
    db::run(
        &c,
        "INSERT INTO pv_layers (id, name, kind) VALUES (?, ?, 'team')",
        params![id, name],
    )
    .unwrap();
    db::run(
        &c,
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, 'owner', '2026-12-17T00:00:00')",
        params![id, owner],
    )
    .unwrap();
}

/// 규칙 하나를 바로 쓰고 id 를 돌려준다
fn rule(user: i64, title: &str, sub: &str, layer: Option<&str>) -> String {
    let mut v = json!({
        "kind": "rule",
        "subtype": sub,
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 의 첫 줄은 이렇게 조금 길게 적어서 몫을 차지하게 한다.")] }],
        "areas": ["tools"],
        "keys": ["우선시험", "priority", format!("k{}", title.len())],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
    });
    if let Some(l) = layer {
        v["props"] = json!({ "layer": l });
    }
    let v = ok(store::write(&db::conn(), who(user), &v, today()));
    assert!(v.get("proposal").is_none(), "{v}");
    v["id"].as_str().unwrap().to_string()
}

/// 운영처럼 안의 규칙(시드)까지 실은 시작 묶음
fn text(user: i64, cwd: Option<&str>) -> String {
    let c = db::conn();
    let house = ok(store::house_rules(&c, who(user), today()).map(Value::from));
    let start = ok(store::start(&c, who(user), cwd, today()));
    store::start_text(house.as_array().unwrap(), &start, cwd, today())
}

/// 팀 절 `name` 에 실린 그 팀 default 의 수
fn shown_in(text: &str, name: &str, defaults: &[(&str, Vec<String>)]) -> usize {
    let lines = section(text, name);
    defaults
        .iter()
        .find(|d| d.0 == name)
        .unwrap()
        .1
        .iter()
        .filter(|id| lines.iter().any(|l| l.contains(id.as_str())))
        .count()
}

/// 팀 절 `name` 의 본문 줄들
fn section<'a>(text: &'a str, name: &str) -> Vec<&'a str> {
    text.lines()
        .skip_while(|l| !l.starts_with(&format!("## 팀: {name} (")))
        .skip(1)
        .take_while(|l| !l.is_empty() && !l.starts_with("## "))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_priority() {
    let dir = std::env::temp_dir().join(format!("donote-pv-priority-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = id_of(&db::conn(), "boss");
    let solo = user("solo");
    team("ga", "가팀", boss);
    team("na", "나팀", boss);
    team("da", "다팀", boss);

    // 운영과 비슷하게: 개인 must 8, 전체 must 3, 개인 default 10
    let mut musts = vec![];
    for i in 0..8 {
        musts.push(rule(
            boss,
            &format!("우선시험 개인 지킬 규칙 {i}"),
            "must",
            None,
        ));
    }
    let personal: Vec<String> = (0..10)
        .map(|i| {
            rule(
                boss,
                &format!("우선시험 개인 기본 규칙 {i}"),
                "default",
                None,
            )
        })
        .collect();
    for i in 0..3 {
        musts.push(rule(
            boss,
            &format!("우선시험 전체 지킬 규칙 {i}"),
            "must",
            Some("all"),
        ));
    }
    let mut defaults: Vec<(&str, Vec<String>)> = vec![];
    for (id, name) in [("ga", "가팀"), ("na", "나팀"), ("da", "다팀")] {
        for i in 0..4 {
            musts.push(rule(
                boss,
                &format!("우선시험 {name} 지킬 규칙 {i}"),
                "must",
                Some(id),
            ));
        }
        let list = (0..30)
            .map(|i| {
                rule(
                    boss,
                    &format!("우선시험 {name} 기본 규칙 {i} 길게 적은 제목"),
                    "default",
                    Some(id),
                )
            })
            .collect();
        defaults.push((name, list));
    }
    // 다팀의 프로젝트: 그 작업 폴더에서는 다팀이 지금 프로젝트의 팀이다
    let v = ok(store::write(
        &db::conn(),
        who(boss),
        &json!({
            "kind": "project", "title": "우선시험 앱", "body": [{ "t": "text", "c": ["앱"] }],
            "areas": ["dev"], "keys": ["우선시험", "app", "앱"], "sources": [{ "kind": "conversation" }],
            "basis": "user", "props": { "paths": ["~/work/pri"], "layer": "da" },
        }),
        today(),
    ));
    assert!(v.get("proposal").is_none(), "{v}");

    // 작업 폴더 없이: 팀 절은 이름순, 팀 규칙은 전역 규칙 절에 섞이지 않는다
    let t = text(boss, None);
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} 없음: {t}"));
    assert!(at("## 팀: 가팀 (ga)") < at("## 팀: 나팀 (na)"));
    assert!(at("## 팀: 나팀 (na)") < at("## 팀: 다팀 (da)"));
    let globals: Vec<&str> = t
        .lines()
        .skip_while(|l| !l.starts_with("## 전역 규칙 "))
        .skip(1)
        .take_while(|l| !l.is_empty())
        .collect();
    assert!(globals.iter().all(|l| !l.contains("팀 ")), "{t}");
    assert!(t.contains("두 팀의 규칙끼리 부딪히면"), "{t}");

    // 작업 폴더가 다팀 프로젝트면 다팀이 먼저이고, 몫이 모자라면 다른 팀 것부터 줄어든다
    let t = text(boss, Some("~/work/pri"));
    assert!(
        t.chars().count() <= store::START_MAX,
        "{}",
        t.chars().count()
    );
    let at = |s: &str| t.find(s).unwrap_or_else(|| panic!("{s} 없음: {t}"));
    assert!(at("## 팀: 다팀 (da, 지금 프로젝트의 팀)") < at("## 팀: 가팀 (ga)"));
    assert!(at("## 팀: 가팀 (ga)") < at("## 팀: 나팀 (na)"));
    for id in &musts {
        assert!(t.contains(id.as_str()), "빠진 must {id}: {t}");
    }
    assert!(!t.contains("(must "), "빠진 must 가 없어야 한다: {t}");
    let shown = |name: &str| {
        let lines = section(&t, name);
        defaults
            .iter()
            .find(|d| d.0 == name)
            .unwrap()
            .1
            .iter()
            .filter(|id| lines.iter().any(|l| l.contains(id.as_str())))
            .count()
    };
    let (da, ga, na) = (shown("다팀"), shown("가팀"), shown("나팀"));
    assert!(da >= ga && ga >= na, "다팀 {da}, 가팀 {ga}, 나팀 {na}");
    assert!(na < 30, "몫이 모자라 다른 팀 것이 줄어야 한다: {na}");
    // 개인 default 는 팀 default 보다 먼저 몫을 쓴다: 팀 default 가 빠질 때도 개인 default 는 남는다
    assert!(da < 30, "팀 default 가 빠지는 조건이어야 한다: {da}");
    for id in &personal {
        assert!(t.contains(id.as_str()), "개인 default {id} 가 빠졌다: {t}");
    }
    assert!(t.contains("길어서 기억"), "{t}");

    // 개인과 전체의 기본 규칙은 몫을 넘어도 묶음 상한 안이면 모두 싣고, 넘은 만큼은 팀 default 의 몫에서 빠진다
    let mut personal = personal;
    for i in 0..20 {
        personal.push(rule(
            boss,
            &format!("우선시험 개인 기본 규칙 더 {i} 제목을 길게 적어 기본 규칙 몫을 넘기게 한다"),
            "default",
            None,
        ));
    }
    let t = text(boss, Some("~/work/pri"));
    let n = t.chars().count();
    assert!(n > store::START_MAX && n <= store::START_HOOK_MAX, "{n}");
    for id in &personal {
        assert!(t.contains(id.as_str()), "개인 default {id} 가 빠졌다: {t}");
    }
    assert!(
        !t.contains("(기본 규칙 "),
        "상한 안이면 정리 제안 줄이 없다: {t}"
    );
    let rest: usize = t
        .lines()
        .filter(|l| !personal.iter().any(|id| l.contains(id.as_str())))
        .map(|l| l.chars().count() + 1)
        .sum();
    assert!(rest <= store::START_MAX, "{rest}");
    assert!(
        shown_in(&t, "다팀", &defaults) < 30,
        "팀 default 는 남는 몫만 쓴다"
    );
    for id in &musts {
        assert!(t.contains(id.as_str()), "빠진 must {id}: {t}");
    }

    // 팀 규칙은 key pensieve 가 있어도 안의 규칙이 될 수 없어 표시 안내를 받지 않는다
    let team_rule = &defaults[0].1[0];
    let got = ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": team_rule }),
        today(),
    ));
    let up = ok(store::write(
        &db::conn(),
        who(boss),
        &json!({ "id": team_rule, "rev": got["rev"], "add_keys": ["pensieve"], "reason": "시험" }),
        today(),
    ));
    assert!(
        up.get("proposal").is_none() && up.get("house_note").is_none(),
        "{up}"
    );

    // 팀이 없는 계정의 묶음에는 팀 절과 팀 안내가 없다
    rule(solo, "우선시험 혼자 규칙", "must", None);
    let t = text(solo, None);
    assert!(!t.contains("## 팀:") && !t.contains("팀 기억이다"), "{t}");
    assert!(t.contains("## 전역 규칙"), "{t}");
}
