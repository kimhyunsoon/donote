//! 관리 API 와 계정: 권한 거절, 이름 제한과 겹침, 옛 이름 바꾸기, 마지막 관리자와 팀 오너, 뺀 계정, 비밀번호
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::core::app::App;
use donote_backend::core::{db, password};
use donote_backend::pensieve::store::{self, Who};
use donote_backend::pensieve::today;
use donote_backend::{bootstrap, params, server};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const PW: &str = "secret-pw";

struct Got {
    status: u16,
    body: Value,
    cookie: Option<String>,
}

#[derive(Clone)]
struct Browser {
    app: Arc<App>,
    cookie: Option<String>,
}

impl Browser {
    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Got {
        let mut b = Request::builder().method(method).uri(path);
        if let Some(c) = &self.cookie {
            b = b.header(header::COOKIE, c);
        }
        let body = match body {
            Some(v) => {
                b = b.header(header::CONTENT_TYPE, "application/json");
                Body::from(v.to_string())
            }
            None => Body::empty(),
        };
        let (_stop, rx) = watch::channel(false);
        let res = server::router(self.app.clone(), rx)
            .oneshot(b.body(body).unwrap())
            .await
            .unwrap();
        let status = res.status().as_u16();
        let cookie = res
            .headers()
            .get(header::SET_COOKIE)
            .and_then(|v| v.to_str().ok()?.split(';').next().map(String::from));
        let bytes = axum::body::to_bytes(res.into_body(), 1 << 24)
            .await
            .unwrap();
        Got {
            status,
            body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
            cookie,
        }
    }
    async fn get(&self, path: &str) -> Got {
        self.call("GET", path, None).await
    }
    async fn post(&self, path: &str, body: Value) -> Got {
        self.call("POST", path, Some(body)).await
    }
    async fn login(&self, username: &str, password: &str) -> (Got, Browser) {
        let out = Browser {
            app: self.app.clone(),
            cookie: None,
        };
        let got = out
            .post(
                "/api/auth/login",
                json!({ "username": username, "password": password }),
            )
            .await;
        let cookie = got.cookie.clone();
        (got, Browser { cookie, ..out })
    }
    async fn account(&self, id: i64) -> Value {
        let got = self.get("/api/admin/accounts").await;
        let list = got.body["accounts"].as_array().unwrap().clone();
        list.into_iter().find(|a| a["id"] == id).unwrap()
    }
}

fn is(got: &Got, status: u16, error: &str) {
    assert_eq!(
        (got.status, got.body["error"].as_str()),
        (status, Some(error)),
        "{}",
        got.body
    );
}

fn ok(got: Got) -> Value {
    assert_eq!(got.status, 200, "{}", got.body);
    got.body
}

fn sql(sql: &str, args: &[db::P]) {
    db::run(&db::conn(), sql, args).unwrap();
}

fn count(sql: &str) -> i64 {
    let row = db::get(&db::conn(), &format!("SELECT ({sql}) AS n"), &[]);
    db::int(&row.unwrap().unwrap(), "n").unwrap()
}

fn user(name: &str) -> i64 {
    let hash = password::hash_sync(PW);
    let c = db::conn();
    let sql = "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)";
    db::run(&c, sql, params![name, hash, name])
        .unwrap()
        .last_insert_rowid
}

fn company() -> String {
    store::company(&db::conn()).ok().unwrap()
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn admin_api() {
    let dir = std::env::temp_dir().join(format!("donote-admin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", PW);
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        std::env::set_var("PENSIEVE_SEED", "0");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let nobody = Browser { app, cookie: None };
    let boss = count("SELECT id FROM users WHERE username = 'boss'");
    let (kim, lee) = (user("kim"), user("lee"));
    let (got, admin) = nobody.login("boss", PW).await;
    // 로그인 답에도 관리자인지와 회사 이름이 있다
    assert_eq!(
        (&got.body["admin"], &got.body["company"]),
        (&json!(true), &json!("회사"))
    );
    let (got, plain) = nobody.login("lee", PW).await;
    assert_eq!(got.body["admin"], false);

    refuses_others(&plain, &nobody, lee).await;
    old_name(boss);
    let (dev, ops) = names(&admin).await;
    teams_and_owners(&admin, kim, lee, &dev, &ops).await;
    last_admin(&admin, &nobody, boss, kim).await;
    made_accounts(&admin, &nobody, boss, &dev).await;
    own_password(&nobody, kim).await;

    // 비밀번호와 해시는 기록에 없다
    let secret = "SELECT COUNT(*) FROM admin_log WHERE ifnull(before, '') || ifnull(after, '') \
                  LIKE '%argon2%' OR ifnull(after, '') LIKE '%secret%'";
    assert_eq!(count(secret), 0);
    let _ = std::fs::remove_dir_all(&dir);
}

/// 관리자가 아니면 모든 관리 API 가 거절된다. 팀 오너도 같다
async fn refuses_others(plain: &Browser, nobody: &Browser, lee: i64) {
    sql(
        "INSERT INTO pv_layers (id, name, kind) VALUES ('t_x', '시험', 'team')",
        &[],
    );
    sql(
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES ('t_x', ?, 'owner', 'x')",
        params![lee],
    );
    let state = "SELECT group_concat(layer || user_id || role) FROM pv_members";
    let before = db::get(&db::conn(), state, &[]).unwrap();
    let users = count("SELECT COUNT(*) FROM users");
    for (who, status, error) in [(plain, 403, "forbidden"), (nobody, 401, "unauthorized")] {
        for path in ["/api/admin/accounts", "/api/admin/teams"] {
            is(&who.get(path).await, status, error);
        }
        let one = |what: &str| format!("/api/admin/accounts/{lee}/{what}");
        for (path, body) in [
            (
                "/api/admin/accounts".to_string(),
                json!({ "username": "sneak", "name": "몰래", "password": "12345678" }),
            ),
            (one("password"), json!({ "password": "12345678" })),
            (one("remove"), json!({ "sure": true })),
            (one("restore"), json!({})),
            (one("team"), json!({ "team": null, "sure": true })),
            (one("owner"), json!({ "owner": false, "sure": true })),
            (one("admin"), json!({ "admin": true })),
            ("/api/admin/teams".into(), json!({ "name": "몰래" })),
            ("/api/admin/teams/t_x".into(), json!({ "name": "몰래" })),
            ("/api/admin/company".into(), json!({ "name": "몰래" })),
        ] {
            is(&who.post(&path, body).await, status, error);
        }
    }
    assert_eq!(db::get(&db::conn(), state, &[]).unwrap(), before);
    assert_eq!(count("SELECT COUNT(*) FROM users"), users);
    assert_eq!(count("SELECT COUNT(*) FROM admin_log"), 0);
    assert_eq!(company(), "회사");
    sql("DELETE FROM pv_layers WHERE id = 't_x'", &[]);
}

/// 켜질 때 옛 이름만 새 기본값으로 바꾸고 정해 둔 이름은 그대로 둔다
fn old_name(boss: i64) {
    for (now, then) in [("전체", "회사"), ("시험 상사", "시험 상사")] {
        sql(
            "UPDATE pv_layers SET name = ? WHERE id = 'all'",
            params![now],
        );
        let owner = store::own_layer(&db::conn(), "lee").unwrap();
        assert_eq!(owner, Some(boss), "화면에서 정한 관리자를 따른다");
        assert_eq!(company(), then);
    }
    sql("UPDATE pv_layers SET name = '회사' WHERE id = 'all'", &[]);
}

/// 팀 이름과 회사 이름의 제한과 겹침. 만든 두 팀을 준다
async fn names(admin: &Browser) -> (String, String) {
    let at = "/api/admin/teams";
    let dev = ok(admin.post(at, json!({ "name": " 개발  팀 " })).await);
    assert_eq!(dev["name"], "개발 팀");
    let ops = ok(admin.post(at, json!({ "name": "Ops" })).await);
    let id = |v: &Value| v["id"].as_str().unwrap().to_string();
    let (dev, ops) = (id(&dev), id(&ops));
    for taken in ["개발 팀", "ops", "전체", "개인", " 회사 "] {
        is(
            &admin.post(at, json!({ "name": taken })).await,
            409,
            "name_taken",
        );
    }
    let long = "가".repeat(41);
    for bad in ["", "  ", "a\u{7}b", long.as_str()] {
        is(
            &admin.post(at, json!({ "name": bad })).await,
            400,
            "invalid_name",
        );
    }
    let path = format!("{at}/{ops}");
    for taken in ["개발 팀", "회사"] {
        is(
            &admin.post(&path, json!({ "name": taken })).await,
            409,
            "name_taken",
        );
    }
    ok(admin.post(&path, json!({ "name": "OPS" })).await);
    // 회사 이름은 팀 주소로 바꿀 수 없다
    is(
        &admin
            .post("/api/admin/teams/all", json!({ "name": "모두" }))
            .await,
        404,
        "not_found",
    );

    let at = "/api/admin/company";
    for taken in ["OPS", "전체", "개인"] {
        is(
            &admin.post(at, json!({ "name": taken })).await,
            409,
            "name_taken",
        );
    }
    let (fits, over) = ("가".repeat(20), "가".repeat(21));
    for bad in ["", " \n ", over.as_str()] {
        is(
            &admin.post(at, json!({ "name": bad })).await,
            400,
            "invalid_name",
        );
    }
    for name in [fits.as_str(), " 시험 \n 상사 "] {
        ok(admin.post(at, json!({ "name": name })).await);
    }
    assert_eq!(ok(admin.get("/api/auth/me").await)["company"], "시험 상사");
    is(
        &admin
            .post("/api/admin/teams", json!({ "name": "시험 상사" }))
            .await,
        409,
        "name_taken",
    );
    let logged = "SELECT COUNT(*) FROM admin_log WHERE action = 'company_rename'";
    assert_eq!(count(logged), 2);
    // AI 에게 가는 글에도 정한 이름이 붙는다
    let who = Who { user: 1, key: None };
    let c = db::conn();
    let start = store::start(&c, who, None, today()).ok().unwrap();
    let text = store::start_text(&[], &start, None, today());
    assert!(text.contains("[시험 상사] 는 모든 계정이"), "{text}");
    (dev, ops)
}

/// 한 계정 한 팀, 팀의 마지막 오너는 먼저 묻는다
async fn teams_and_owners(admin: &Browser, kim: i64, lee: i64, dev: &str, ops: &str) {
    let at = |id: i64, what: &str| format!("/api/admin/accounts/{id}/{what}");
    is(
        &admin
            .post(&at(kim, "owner"), json!({ "owner": true }))
            .await,
        409,
        "no_team",
    );
    for bad in ["all", "t_none"] {
        is(
            &admin.post(&at(kim, "team"), json!({ "team": bad })).await,
            404,
            "not_found",
        );
    }
    ok(admin.post(&at(kim, "team"), json!({ "team": dev })).await);
    ok(admin
        .post(&at(kim, "owner"), json!({ "owner": true }))
        .await);
    let row = admin.account(kim).await;
    assert_eq!(
        row,
        json!({ "id": kim, "username": "kim", "name": "kim", "emoji": null, "team": dev,
                "teams": 1, "team_owner": true, "admin": false, "left": false })
    );
    // 마지막 오너가 빠지는 세 길이 모두 묻고, 묻는 동안은 그대로다
    for (what, body) in [
        ("team", json!({ "team": ops })),
        ("owner", json!({ "owner": false })),
        ("remove", json!({})),
    ] {
        let got = admin.post(&at(kim, what), body).await;
        is(&got, 409, "last_owner");
        assert_eq!(got.body["teams"], json!(["개발 팀"]));
        assert_eq!(admin.account(kim).await, row);
    }
    // 같은 팀을 다시 골라도 오너 자리를 잃지 않는다
    ok(admin.post(&at(kim, "team"), json!({ "team": dev })).await);
    assert_eq!(admin.account(kim).await["team_owner"], true);
    // 확인하면 옮기고 새 팀에서는 구성원이다
    let sure = json!({ "team": ops, "sure": true });
    ok(admin.post(&at(kim, "team"), sure).await);
    let row = admin.account(kim).await;
    assert_eq!(
        (&row["team"], &row["team_owner"]),
        (&json!(ops), &json!(false))
    );
    // DB 에서 여러 팀에 넣어 둔 계정도 고르면 한 팀만 남고, 남는 팀의 오너 자리는 지킨다
    for (team, role) in [(dev, "member"), (ops, "owner")] {
        sql(
            "INSERT INTO pv_members (layer, user_id, role, at) VALUES (?, ?, ?, 'x')",
            params![team, lee, role],
        );
    }
    assert_eq!(admin.account(lee).await["teams"], 2);
    ok(admin.post(&at(lee, "team"), json!({ "team": ops })).await);
    let row = admin.account(lee).await;
    assert_eq!(
        (&row["teams"], &row["team_owner"]),
        (&json!(1), &json!(true))
    );
    let list = ok(admin.get("/api/admin/teams").await);
    assert_eq!(
        list["teams"],
        json!([
            { "id": ops, "name": "OPS", "members": 2, "owners": ["lee"] },
            { "id": dev, "name": "개발 팀", "members": 0, "owners": [] },
        ])
    );
}

/// 마지막 관리자는 빠지지 않는다. 빠진 사람은 바로 관리하지 못한다
async fn last_admin(admin: &Browser, nobody: &Browser, boss: i64, kim: i64) {
    let at = |id: i64| format!("/api/admin/accounts/{id}/admin");
    let owners = "SELECT COUNT(*) FROM pv_members WHERE layer = 'all' AND role = 'owner'";
    let off = json!({ "admin": false });
    is(&admin.post(&at(boss), off.clone()).await, 409, "last_admin");
    assert_eq!(count(owners), 1);
    assert_eq!(admin.account(boss).await["admin"], true);

    let (_, kims) = nobody.login("kim", PW).await;
    // 두 관리자가 서로를 동시에 빼도 한 명은 남는다
    for _ in 0..10 {
        sql(
            "INSERT OR IGNORE INTO pv_members (layer, user_id, role, at) \
             VALUES ('all', ?, 'owner', 'x'), ('all', ?, 'owner', 'x')",
            params![boss, kim],
        );
        let (to_kim, to_boss) = (at(kim), at(boss));
        let (a, b) = tokio::join!(
            admin.post(&to_kim, off.clone()),
            kims.post(&to_boss, off.clone())
        );
        let mut got = [a.status, b.status];
        got.sort();
        assert_eq!(got, [200, 403]);
        assert_eq!(count(owners), 1);
    }
    sql("DELETE FROM pv_members WHERE layer = 'all'", &[]);
    sql(
        "INSERT INTO pv_members (layer, user_id, role, at) VALUES ('all', ?, 'owner', 'x')",
        params![boss],
    );
    is(&kims.get("/api/admin/accounts").await, 403, "forbidden");
    assert_eq!(ok(kims.get("/api/auth/me").await)["admin"], false);
}

/// 만들기, 비밀번호 다시 정하기, 빼기, 다시 넣기
async fn made_accounts(admin: &Browser, nobody: &Browser, boss: i64, dev: &str) {
    let at = "/api/admin/accounts";
    let new = |u: &str, n: &str, p: &str| json!({ "username": u, "name": n, "password": p });
    for (body, status, error) in [
        (new("수진", "수진", "first-pass"), 400, "invalid_username"),
        (new("", "수진", "first-pass"), 400, "invalid_username"),
        (
            new("sujin", "@수진", "first-pass"),
            400,
            "invalid_account_name",
        ),
        (new("sujin", "수진", "short"), 400, "invalid_password"),
        (new("KIM", "수진", "first-pass"), 409, "username_taken"),
        (new("sujin", "Kim", "first-pass"), 409, "account_name_taken"),
    ] {
        is(&admin.post(at, body).await, status, error);
    }
    let made = ok(admin.post(at, new("sujin", " 수진 ", "first-pass")).await);
    let id = made["id"].as_i64().unwrap();
    let one = |what: &str| format!("{at}/{id}/{what}");
    let row = admin.account(id).await;
    assert_eq!(
        (&row["name"], &row["team"], &row["admin"]),
        (&json!("수진"), &Value::Null, &json!(false))
    );
    let (got, sujin) = nobody.login("sujin", "first-pass").await;
    assert_eq!(got.status, 200);

    // 비밀번호를 다시 정하면 그 계정의 세션이 끝난다. 다른 세션은 그대로다
    is(
        &admin
            .post(&one("password"), json!({ "password": "short" }))
            .await,
        400,
        "invalid_password",
    );
    ok(admin
        .post(&one("password"), json!({ "password": "second-pass" }))
        .await);
    assert_eq!(sujin.get("/api/auth/me").await.status, 401);
    assert_eq!(admin.get("/api/auth/me").await.status, 200);
    assert_eq!(nobody.login("sujin", "first-pass").await.0.status, 401);
    let (got, sujin) = nobody.login("sujin", "second-pass").await;
    assert_eq!(got.status, 200);

    // 빼면 세션, 키, 푸시, 팀, 관리자가 끊기고 부를 사람에서 빠진다
    let key = ok(sujin
        .post(
            "/api/mcp/keys",
            json!({ "name": "노트북", "scopes": ["pensieve:write"] }),
        )
        .await);
    let secret = key["secret"].as_str().unwrap();
    ok(admin.post(&one("team"), json!({ "team": dev })).await);
    ok(admin.post(&one("admin"), json!({ "admin": true })).await);
    sql(
        "INSERT INTO push_subscriptions (user_id, endpoint, p256dh, auth) VALUES (?, 'https://x', 'p', 'a')",
        params![id],
    );
    assert!(donote_backend::mcp::keys::find(secret).unwrap().is_some());
    ok(admin.post(&one("remove"), json!({})).await);
    assert_eq!(sujin.get("/api/auth/me").await.status, 401);
    is(
        &nobody.login("sujin", "second-pass").await.0,
        401,
        "invalid_credentials",
    );
    assert!(donote_backend::mcp::keys::find(secret).unwrap().is_none());
    for t in ["push_subscriptions", "pv_members"] {
        let left = format!("SELECT COUNT(*) FROM {t} WHERE user_id = {id}");
        assert_eq!(count(&left), 0, "{t}");
    }
    let shown = ok(admin.get("/api/users").await).to_string();
    assert!(!shown.contains("수진"), "{shown}");
    assert_eq!(admin.account(id).await["left"], true);
    // 뺀 계정의 세션은 저장되지 않는다
    sql(
        "INSERT INTO sessions (sid, sess, expires) VALUES ('late', json_object('userId', ?), 9e15)",
        params![id],
    );
    assert_eq!(count("SELECT COUNT(*) FROM sessions WHERE sid = 'late'"), 0);
    // 뺀 계정에는 아무것도 정할 수 없고, 아이디와 이름은 계속 그 계정의 것이다
    for (what, body) in [
        ("password", json!({ "password": "third-pass" })),
        ("team", json!({ "team": dev })),
        ("admin", json!({ "admin": true })),
        ("remove", json!({})),
    ] {
        is(&admin.post(&one(what), body).await, 404, "not_found");
    }
    is(
        &admin.post(at, new("sujin", "다른이", "first-pass")).await,
        409,
        "username_taken",
    );

    // 다시 넣으면 로그인하고, 팀과 관리자와 키는 돌아오지 않는다
    ok(admin.post(&one("restore"), json!({})).await);
    is(
        &admin.post(&one("restore"), json!({})).await,
        404,
        "not_found",
    );
    let (got, _) = nobody.login("sujin", "second-pass").await;
    assert_eq!((got.status, &got.body["admin"]), (200, &json!(false)));
    assert_eq!(admin.account(id).await["team"], Value::Null);
    assert!(donote_backend::mcp::keys::find(secret).unwrap().is_none());

    // 자기 계정은 여기서 빼거나 비밀번호를 정하지 못한다
    for (what, body) in [
        ("remove", json!({ "sure": true })),
        ("password", json!({ "password": "third-pass" })),
    ] {
        is(
            &admin.post(&format!("{at}/{boss}/{what}"), body).await,
            409,
            "self",
        );
    }
    for action in [
        "account_create",
        "password",
        "account_remove",
        "account_restore",
    ] {
        let n = format!(
            "SELECT COUNT(*) FROM admin_log WHERE by_user = {boss} AND user_id = {id} AND action = '{action}'"
        );
        assert_eq!(count(&n), 1, "{action}");
    }
}

/// 본인 비밀번호: 지금 비밀번호를 확인하고, 이 기기만 남기고 세션을 끝낸다
async fn own_password(nobody: &Browser, kim: i64) {
    let (_, here) = nobody.login("kim", PW).await;
    let (_, there) = nobody.login("kim", PW).await;
    let at = "/api/auth/password";
    let body = |current: &str, next: &str| json!({ "current": current, "next": next });
    is(
        &nobody.post(at, body(PW, "new-password")).await,
        401,
        "unauthorized",
    );
    is(
        &here.post(at, body("wrong", "new-password")).await,
        403,
        "wrong_password",
    );
    is(
        &here.post(at, body(PW, "short")).await,
        400,
        "invalid_password",
    );
    assert_eq!(there.get("/api/auth/me").await.status, 200);
    ok(here.post(at, body(PW, "new-password")).await);
    assert_eq!(ok(here.get("/api/auth/me").await)["id"], kim);
    assert_eq!(there.get("/api/auth/me").await.status, 401);
    assert_eq!(nobody.login("kim", PW).await.0.status, 401);
    assert_eq!(nobody.login("kim", "new-password").await.0.status, 200);
}
