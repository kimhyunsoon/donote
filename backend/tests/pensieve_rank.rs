//! Pensieve 찾기 순서: 앞 5개는 낱말 그대로 맞춘 순서 그대로이고, 그 뒤만 드문 정도와 조사 떼기로 줄 세운다.
//! 결과의 why, 0건의 near, 새로 쓰는 전체 기억 제안의 similar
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

fn user(name: &str) -> i64 {
    db::run(
        &db::conn(),
        "INSERT INTO users (username, password_hash, name) VALUES (?, ?, ?)",
        params![name, password::hash_sync("secret-pw"), name],
    )
    .unwrap();
    id_of(name)
}

fn memo(title: &str, keys: &[&str], body: &str, layer: &str) -> Value {
    json!({
        "kind": "rule", "subtype": "default", "title": title,
        "body": [{ "t": "text", "c": [body] }],
        "areas": ["dev"], "keys": keys,
        "sources": [{ "kind": "conversation" }], "basis": "user",
        "props": { "layer": layer },
    })
}

fn write(user: i64, args: Value) -> Value {
    ok(store::write(&db::conn(), who(user), &args, today()))
}

fn search(user: i64, args: Value) -> Value {
    ok(store::search(&db::conn(), who(user), &args, today()))
}

fn ids(v: &Value) -> Vec<String> {
    v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_string())
        .collect()
}

fn set_mode(mode: Option<&str>) {
    // SAFETY: 이 파일의 시험은 하나이고 찾기 사이에 다른 스레드가 환경변수를 읽지 않는다
    unsafe {
        match mode {
            Some(m) => std::env::set_var("PENSIEVE_SEARCH", m),
            None => std::env::remove_var("PENSIEVE_SEARCH"),
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_rank() {
    let dir = std::env::temp_dir().join(format!("donote-pv-rank-{}", std::process::id()));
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

    // 흔한 낱말(배포)은 많은 기억에, 드문 낱말(롤백)은 몇 기억에만 있다
    for i in 0..14 {
        write(
            boss,
            memo(
                &format!("배포 기본 규칙 {i}"),
                &["배포", "deploy", &format!("규칙{i}")],
                "배포 전에 확인한다",
                "personal",
            ),
        );
    }
    let mut rare = vec![];
    for i in 0..3 {
        rare.push(
            write(
                boss,
                memo(
                    &format!("되돌리기 절차 {i}"),
                    &["롤백", "rollback", &format!("절차{i}")],
                    "이전 이미지로 돌린다",
                    "personal",
                ),
            )["id"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }

    // 앞 5개는 고치기 전 순서(plain)와 id 순서까지 같다
    for args in [
        json!({ "query": "배포 롤백", "limit": 100 }),
        json!({ "query": "배포", "limit": 100 }),
        json!({ "query": "규칙3 롤백 확인", "limit": 100 }),
        json!({ "query": "배포 롤백", "limit": 3 }),
        json!({ "kind": "rule", "limit": 100 }),
        json!({ "query": "없는낱말" }),
    ] {
        set_mode(Some("plain"));
        let before = search(boss, args.clone());
        set_mode(None);
        let after = search(boss, args.clone());
        let (b, a) = (ids(&before), ids(&after));
        assert_eq!(&b[..b.len().min(5)], &a[..a.len().min(5)], "{args}");
        assert_eq!(before["total"], after["total"], "{args}");
    }

    // 6번째부터는 드문 낱말이 맞은 것이 흔한 낱말만 맞은 것보다 먼저다
    let r = search(boss, json!({ "query": "배포 롤백", "limit": 100 }));
    let order = ids(&r);
    let pos = |id: &str| order.iter().position(|x| x == id).unwrap();
    let last_rare = rare.iter().map(|x| pos(x)).max().unwrap();
    assert!(last_rare < 8, "드문 낱말이 맞은 것은 앞쪽에: {order:?}");
    assert_eq!(r["results"][0]["why"]["keys"], json!(["배포"]));

    // 조사가 붙은 낱말은 떼어 맞추고 why 에 뗀 모양을 적는다
    let r = search(boss, json!({ "query": "롤백을" }));
    assert_eq!(r["total"], 3, "{r}");
    assert_eq!(r["results"][0]["why"]["keys"], json!(["롤백"]));
    assert!(r["results"][0].get("matched").is_none());
    set_mode(Some("plain"));
    assert_eq!(search(boss, json!({ "query": "롤백을" }))["total"], 0);
    set_mode(None);

    // 하나도 맞지 않으면 가까운 keys 를 준다
    let r = search(boss, json!({ "query": "rolback" }));
    assert_eq!(r["total"], 0);
    assert!(
        r["near"]
            .as_array()
            .unwrap()
            .iter()
            .any(|k| k == "rollback"),
        "{r}"
    );

    // 새로 쓰는 전체 기억 제안은 같은 주제의 전체 기억을 보이고, 오너의 개인 기억은 보이지 않는다
    let shared = write(
        boss,
        memo(
            "운영 롤백은 이미지 태그로 되돌린다",
            &["롤백", "rollback", "이미지태그"],
            "태그를 되돌린다",
            "all",
        ),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let mine = write(
        boss,
        memo(
            "운영 롤백 전에 이미지 태그를 적어 둔다",
            &["롤백", "rollback", "이미지태그"],
            "개인 메모",
            "personal",
        ),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let p = write(
        amy,
        memo(
            "운영 롤백은 이미지 태그 기준으로 한다",
            &["롤백", "rollback", "이미지태그"],
            "태그 기준",
            "all",
        ),
    );
    let near: Vec<&str> = p["similar"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap())
        .collect();
    assert_eq!(near, vec![shared.as_str()], "{p}");
    let pid = p["proposal"].as_str().unwrap();
    for viewer in [boss, amy] {
        let screen =
            ok(store::screen_proposal(&db::conn(), viewer, pid, today()).map(|v| v.unwrap()));
        let near: Vec<&str> = screen["similar"]
            .as_array()
            .unwrap()
            .iter()
            .map(|x| x["id"].as_str().unwrap())
            .collect();
        assert_eq!(near, vec![shared.as_str()]);
        assert!(!near.contains(&mine.as_str()));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
