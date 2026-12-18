//! Pensieve 새 계정의 시작 묶음: 팀에 든 계정은 팀 기억이 없어도 소속 팀 한 줄을 받고, 처음 설정 전에는
//! 떠올리기 훅을 처음 설정 항목으로 함께 묻고, 하지 않기로 한 계정에는 훅을 묻지 않는다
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

fn user(name: &str) -> i64 {
    let c = db::conn();
    db::run(
        &c,
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![name, password::hash_sync("secret-pw"), name],
    )
    .unwrap();
    db::get(&c, "SELECT id FROM users WHERE username = ?", params![name])
        .unwrap()
        .and_then(|r| db::int(&r, "id"))
        .unwrap()
}

fn sql(q: &str, p: &[&dyn rusqlite::ToSql]) {
    db::conn().execute(q, p).unwrap();
}

fn member(team: &str, user: i64, role: &str) {
    sql(
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, '2026-12-18T00:00:00')",
        &[&team, &user, &role],
    );
}

/// 시작 묶음 글. 잡은 연결은 돌려주기 전에 놓는다
fn bundle(user: i64, cwd: Option<&str>) -> String {
    let c = db::conn();
    let house = store::house_rules(&c, who(user), today()).ok().unwrap();
    let start = ok(store::start(&c, who(user), cwd, today()));
    store::start_text(&house, &start, cwd, today())
}

fn setup(user: i64, action: &str) -> Value {
    let c = db::conn();
    ok(store::setup(&c, who(user), &json!({ "action": action })))
}

const HOOK: &str = "## 이 기기 (Claude Code)";
const SETUP_HOOK: &str = "이 기기의 떠올리기 훅";
const TEAM_HEAD: &str = "이 계정이 속한 팀:";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_onboard() {
    let dir = std::env::temp_dir().join(format!("donote-pv-onboard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = user("boss2");
    let amy = user("amy");
    let dan = user("dan");
    let eve = user("eve");
    let joe = user("joe");
    sql(
        "INSERT INTO pv_layers (id, name, kind) VALUES ('dev', '개발', 'team'), ('ops', '운영', 'team')",
        &[],
    );
    member("dev", amy, "owner");
    member("dev", dan, "member");
    member("ops", eve, "member");
    let cwd = Some("~/workspace/x");

    // 처음 설정을 마친 팀 없는 계정: 팀 줄 없이 훅 안내는 그대로
    setup(boss, "apply");
    let text = bundle(boss, cwd);
    assert!(!text.contains(TEAM_HEAD), "{text}");
    assert!(text.contains(HOOK), "{text}");
    assert!(!text.contains("## 처음 설정"), "{text}");
    assert!(!bundle(boss, None).contains(HOOK));

    // 팀 없는 새 계정: 처음 설정 하나에 훅이 들고, 훅 절은 따로 없다
    let text = bundle(joe, cwd);
    assert!(!text.contains(TEAM_HEAD), "{text}");
    assert!(text.contains("## 처음 설정 (제안)"), "{text}");
    assert!(text.contains(SETUP_HOOK), "{text}");
    assert!(!text.contains(HOOK), "{text}");
    assert!(text.chars().count() <= store::START_HOOK_MAX);
    let pre = setup(joe, "preview");
    assert!(
        pre.get("teams").is_none() && pre.get("migrate_note").is_none(),
        "{pre}"
    );

    // 팀 기억이 없는 팀의 구성원도 자기 팀과 id 를 받는다(팀 기억 안내 줄은 없음)
    let text = bundle(eve, cwd);
    assert!(text.contains("이 계정이 속한 팀: 운영(ops)."), "{text}");
    assert!(!text.contains("팀 기억이다"), "{text}");
    assert!(bundle(eve, None).contains("운영(ops)"));
    // 오너는 표시가 붙는다
    assert!(bundle(amy, cwd).contains("개발(dev, 오너)"));
    let text = bundle(dan, cwd);
    assert!(text.contains("이 계정이 속한 팀: 개발(dev)."), "{text}");
    let pre = setup(dan, "preview");
    assert_eq!(
        pre["teams"],
        json!([{ "id": "dev", "name": "개발", "owner": false }])
    );
    assert!(
        pre["migrate_note"].as_str().unwrap().contains("계층 칸"),
        "{pre}"
    );

    // 팀 기억이 실리면 팀 줄과 팀 기억 안내가 함께, 묶음은 훅 글 한도 안
    let c = db::conn();
    let v = store::write(
        &c,
        who(amy),
        &json!({
            "kind": "rule", "subtype": "must", "title": "개발 팀 배포 규칙",
            "body": [{ "t": "text", "c": ["배포 전에 검토를 받는다."] }],
            "areas": ["dev"], "keys": ["배포", "deploy", "검토"],
            "sources": [{ "kind": "conversation" }], "basis": "user", "props": { "layer": "dev" },
        }),
        today(),
    );
    drop(c);
    assert!(v.is_ok());
    let text = bundle(dan, cwd);
    assert!(
        text.contains(TEAM_HEAD) && text.contains("팀 기억이다"),
        "{text}"
    );
    assert!(text.contains("[개발] 개발 팀 배포 규칙"), "{text}");
    assert!(text.chars().count() <= store::START_HOOK_MAX);

    // 기본 규칙과 must 가 넘치는 팀 구성원(처음 설정 전)도 머리까지 훅 글 한도 안에 든다
    let c = db::conn();
    for i in 0..120 {
        let sub = if i < 20 { "must" } else { "default" };
        let title =
            format!("온보딩 가득 규칙 {i:03} 배포와 커밋과 시험과 검토의 순서를 지키는 긴 제목");
        let v = store::write(
            &c,
            who(dan),
            &json!({
                "kind": "rule", "subtype": sub, "title": title,
                "body": [{ "t": "text", "c": [format!("{title}. 첫 줄도 길게 써서 묶음의 몫을 채운다.")] }],
                "areas": ["dev"], "keys": ["가득", "full", format!("k{i}")],
                "sources": [{ "kind": "conversation" }], "basis": "user",
            }),
            today(),
        );
        assert!(v.is_ok());
    }
    drop(c);
    for cwd in [cwd, None] {
        let text = bundle(dan, cwd);
        let n = text.chars().count();
        assert!(n > store::START_MAX && n <= store::START_HOOK_MAX, "{n}");
        assert!(
            text.contains(TEAM_HEAD) && text.contains(SETUP_HOOK),
            "{text}"
        );
    }

    // 하지 않기로 한 계정에는 훅도 묻지 않는다
    setup(eve, "decline");
    let text = bundle(eve, cwd);
    assert!(text.contains("하지 않기로 했다"), "{text}");
    assert!(!text.contains(HOOK) && !text.contains(SETUP_HOOK), "{text}");
    assert!(text.contains("운영(ops)"), "{text}");
}
