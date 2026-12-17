//! Pensieve 시작 묶음의 프로젝트 고르기: 원격 저장소(repo)로 맞은 것 먼저, paths 로만 맞은 것은 뒤에.
//! 경로가 다른 계정도 같은 팀 프로젝트를 고르고, 팀 밖 계정에는 안 보인다
use donote_backend::bootstrap;
use donote_backend::core::{db, password};
use donote_backend::params;
use donote_backend::pensieve::store::{self, Error, Who, repo_key};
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

fn member(layer: &str, user: i64, role: &str) {
    db::run(
        &db::conn(),
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, '2026-12-17T00:00:00')",
        params![layer, user, role],
    )
    .unwrap();
}

/// 프로젝트 기억 하나를 바로 쓰고 id 를 돌려준다
fn project(user: i64, title: &str, props: Value) -> String {
    let v = json!({
        "kind": "project",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title} 프로젝트.")] }],
        "areas": ["dev"],
        "keys": ["저장소시험", "repo", "project"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
        "props": props,
    });
    let v = ok(store::write(&db::conn(), who(user), &v, today()));
    assert!(v.get("proposal").is_none(), "{v}");
    v["id"].as_str().unwrap().to_string()
}

/// 팀 규칙. project 가 있으면 그 프로젝트에만
fn team_rule(user: i64, title: &str, project: Option<&str>) -> String {
    let mut v = json!({
        "kind": "rule",
        "subtype": "default",
        "title": title,
        "body": [{ "t": "text", "c": [format!("{title}.")] }],
        "areas": ["dev"],
        "keys": ["저장소시험", "repo", "project"],
        "sources": [{ "kind": "conversation" }],
        "basis": "user",
        "props": { "layer": "dev" },
    });
    if let Some(p) = project {
        v["links"] = json!([{ "rel": "applies_to", "to": p }]);
    }
    let v = ok(store::write(&db::conn(), who(user), &v, today()));
    assert!(v.get("proposal").is_none(), "{v}");
    v["id"].as_str().unwrap().to_string()
}

fn start(user: i64, cwd: &str) -> Value {
    ok(store::start(&db::conn(), who(user), Some(cwd), today()))
}

fn picked(v: &Value) -> Vec<String> {
    v["projects"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["id"].as_str().unwrap().to_string())
        .collect()
}

fn text(user: i64, cwd: &str) -> String {
    let c = db::conn();
    let house = ok(store::house_rules(&c, who(user), today()).map(Value::from));
    let start = ok(store::start(&c, who(user), Some(cwd), today()));
    store::start_text(house.as_array().unwrap(), &start, Some(cwd), today())
}

fn remember(user: i64, dir: &str, repo: &str) {
    let c = db::conn();
    if let Err(Error::Db(e)) = store::remember_dir(&c, user, dir, repo) {
        panic!("{e}");
    }
}

#[test]
fn repo_keys() {
    for (raw, want) in [
        ("kimhyunsoon/donote", Some("kimhyunsoon/donote")),
        ("git@github.com:Acme/TeamApp.git", Some("acme/teamapp")),
        ("https://github.com/acme/teamapp/", Some("acme/teamapp")),
        ("ssh://git@host:22/acme/teamapp.git", Some("acme/teamapp")),
        ("github.com/acme/teamapp", Some("acme/teamapp")),
        ("github kimhyunsoon/<앱>", None),
        ("github 조직 kl-homecheck", None),
        ("원격 없는 로컬 저장소(회사 계정 커밋)", None),
        ("kl-homecheck", None),
        ("../x", None),
        ("", None),
    ] {
        assert_eq!(repo_key(raw).as_deref(), want, "{raw}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_repo() {
    let dir = std::env::temp_dir().join(format!("donote-pv-repo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 비동기 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = id_of(&db::conn(), "boss");
    let amy = user("amy");
    let dan = user("dan");
    let kim = user("kim");
    let eve = user("eve");
    db::run(
        &db::conn(),
        "INSERT INTO pv_layers (id, name, kind) VALUES ('dev', '개발', 'team')",
        params![],
    )
    .unwrap();
    member("dev", amy, "owner");
    member("dev", dan, "member");
    member("dev", kim, "member");

    // 팀 프로젝트는 팀 주인의 경로만 적었다
    let app = project(
        amy,
        "팀앱",
        json!({ "layer": "dev", "paths": ["~/work/teamapp"], "repo": "acme/teamapp" }),
    );
    let rule = team_rule(amy, "팀앱 배포는 주인이 한다", Some(&app));
    let common = team_rule(amy, "개발 팀은 리뷰를 받고 합친다", None);

    // 팀 주인은 지금처럼 paths 로 맞는다
    let v = start(amy, "~/work/teamapp/backend");
    assert_eq!(picked(&v), vec![app.clone()]);
    assert_eq!(v["current_teams"], json!(["dev"]));

    // 경로가 다른 구성원: 훅이 알린 원격 저장소로 같은 팀 프로젝트를 고른다
    let v = start(dan, "~/src/teamapp-dan");
    assert!(picked(&v).is_empty(), "{v}");
    remember(dan, "~/src/teamapp-dan", "git@github.com:Acme/TeamApp.git");
    let v = start(dan, "~/src/teamapp-dan/backend");
    assert_eq!(picked(&v), vec![app.clone()]);
    assert_eq!(v["current_teams"], json!(["dev"]));
    assert!(v["projects"][0]["items"].to_string().contains(&rule));
    let t = text(dan, "~/src/teamapp-dan/backend");
    assert!(t.contains("## 팀: 개발 (dev, 지금 프로젝트의 팀)"), "{t}");
    assert!(t.contains(&common) && t.contains(&rule), "{t}");
    // 훅이 알린 폴더 밖이나 이름만 비슷한 폴더는 아니다
    assert!(picked(&start(dan, "~/src/teamapp-dan2")).is_empty());
    // 원격이 없어지면 그 폴더를 잊는다
    remember(dan, "~/src/teamapp-dan", "");
    assert!(picked(&start(dan, "~/src/teamapp-dan")).is_empty());

    // 훅 없는 구성원: 개인 프로젝트 기억에 자기 경로와 같은 repo 를 두면 팀 프로젝트도 고른다
    let mine = project(
        kim,
        "팀앱(내 경로)",
        json!({ "paths": ["/home/kim/x/teamapp"], "repo": "https://github.com/acme/teamapp.git" }),
    );
    let v = start(kim, "/home/kim/x/teamapp");
    let got = picked(&v);
    assert_eq!(got.len(), 2, "{v}");
    assert!(got.contains(&app) && got.contains(&mine), "{v}");
    assert_eq!(v["current_teams"], json!(["dev"]));

    // 팀 밖 계정: 같은 repo 를 알려도, 같은 repo 의 개인 프로젝트가 있어도, 같은 경로여도 팀 프로젝트는 없다
    remember(eve, "~/work/teamapp", "acme/teamapp");
    let own = project(
        eve,
        "내 팀앱 사본",
        json!({ "paths": ["~/work/teamapp"], "repo": "acme/teamapp" }),
    );
    let v = start(eve, "~/work/teamapp");
    assert_eq!(picked(&v), vec![own.clone()]);
    assert_eq!(v["current_teams"], json!([]));
    let t = text(eve, "~/work/teamapp");
    assert!(
        !t.contains("## 팀:") && !t.contains(&app) && !t.contains(&rule) && !t.contains(&common),
        "{t}"
    );

    // repo 없는 기존 프로젝트는 지금처럼 paths 로, repo 로 맞은 것이 먼저이고 paths 로만 맞은 묶음은 뒤에
    let old = project(boss, "옛앱", json!({ "paths": ["~/old"] }));
    assert_eq!(picked(&start(boss, "~/old/a")), vec![old]);
    let bundle = project(
        boss,
        "가묶음",
        json!({ "paths": ["~/work"], "repo": "github 조직 acme" }),
    );
    let na = project(
        boss,
        "나앱",
        json!({ "paths": ["~/work/na"], "repo": "acme/na" }),
    );
    assert_eq!(
        picked(&start(boss, "~/work/na")),
        vec![na.clone(), bundle.clone()]
    );
    // 훅이 알린 repo 만 맞고 경로는 다른 폴더: repo 로 맞은 프로젝트만
    remember(boss, "~/elsewhere/na", "acme/na");
    assert_eq!(picked(&start(boss, "~/elsewhere/na/src")), vec![na.clone()]);
    // 가장 깊은 폴더의 repo 를 쓴다
    remember(boss, "~/elsewhere", "acme/other");
    assert_eq!(picked(&start(boss, "~/elsewhere/na/src")), vec![na]);
    // 남의 계정이 알린 폴더는 쓰지 않는다
    assert!(picked(&start(boss, "~/src/teamapp-dan")).is_empty());
}
