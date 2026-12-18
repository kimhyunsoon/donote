//! Pensieve 찾기 결과의 see: 앞 3개 결과에 related 로 이어진 지금 기억을 덧붙이고, 결과 순서와 개수는 그대로다.
//! 남의 개인 기억은 붙지 않고, get 의 관계에는 첫 줄이 붙는다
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
        other => panic!("거절되어야 해요: {:?}", other.ok()),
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

fn rule(user: i64, title: &str, keys: &[&str], body: &str, sub: &str, layer: &str) -> String {
    let args = json!({
        "kind": "rule", "subtype": sub, "title": title,
        "body": [{ "t": "text", "c": [body] }, { "t": "bullet", "c": ["둘째 줄"] }],
        "areas": ["dev"], "keys": ([keys, &["시험", "test"]].concat()),
        "sources": [{ "kind": "conversation" }], "basis": "user",
        "props": { "layer": layer },
    });
    let v = ok(store::write(&db::conn(), who(user), &args, today()));
    v["id"].as_str().unwrap().to_string()
}

fn link(user: i64, from: &str, to: &str, note: Option<&str>) {
    let mut l = json!({ "rel": "related", "from": from, "to": to });
    if let Some(n) = note {
        l["props"] = json!({ "note": n });
    }
    ok(store::link(
        &db::conn(),
        who(user),
        &json!({ "add": [l], "reason": "시험" }),
        today(),
    ));
}

fn search(user: i64, q: &str) -> Value {
    ok(store::search(
        &db::conn(),
        who(user),
        &json!({ "query": q, "limit": 10 }),
        today(),
    ))
}

fn ids(v: &Value) -> Vec<String> {
    v["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|x| x["id"].as_str().unwrap().to_string())
        .collect()
}

fn see(v: &Value, i: usize) -> Vec<String> {
    v["results"][i]["see"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|x| x["id"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn pensieve_see() {
    let tmp =
        std::env::var("TMPDIR").map_or_else(|_| std::env::temp_dir(), std::path::PathBuf::from);
    let dir = tmp.join(format!("donote-pv-see-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", dir.join("data"));
        std::env::set_var("INITIAL_USERNAME", "boss");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("PENSIEVE_ALL_OWNER", "boss");
        std::env::set_var("PENSIEVE_SEED", "0");
        std::env::set_var("PENSIEVE_EMBED", "off");
        std::env::set_var("PENSIEVE_SEE", "on");
    }
    let _app = bootstrap::app().await.unwrap();
    let boss = id_of("boss");
    let amy = user("amy");

    // 찾기에 맞는 기억 넷과, 낱말이 맞지 않는 이웃 기억들
    let main = rule(
        boss,
        "깃허브 푸시: 개인 계정으로",
        &["푸시", "push", "깃허브"],
        "푸시는 개인 계정으로 한다",
        "default",
        "personal",
    );
    let second = rule(
        boss,
        "깃허브 푸시 전에 묻기",
        &["푸시", "push", "묻기"],
        "푸시 전에 묻는다",
        "default",
        "personal",
    );
    let third = rule(
        boss,
        "푸시 뒤 배포 확인",
        &["푸시", "push", "배포"],
        "배포를 확인한다",
        "default",
        "personal",
    );
    let fourth = rule(
        boss,
        "푸시 메시지",
        &["푸시", "push", "메시지"],
        "한 줄로 쓴다",
        "default",
        "personal",
    );
    let before = search(boss, "푸시 push");
    assert_eq!(ids(&before).len(), 4);
    assert!(before["results"][0].get("see").is_none());

    let exc = rule(
        boss,
        "회사 저장소 예외",
        &["회사", "company"],
        "회사 저장소는 회사 계정을 쓴다",
        "default",
        "personal",
    );
    let must = rule(
        boss,
        "계정 확인은 꼭",
        &["확인", "check"],
        "커밋 전에 계정을 확인한다",
        "must",
        "personal",
    );
    let plain = rule(
        boss,
        "토큰 위치",
        &["토큰", "token"],
        "토큰은 설정 폴더에 둔다",
        "default",
        "personal",
    );
    let extra = rule(
        boss,
        "원격 이름",
        &["원격", "remote"],
        "원격은 origin 이다",
        "default",
        "personal",
    );
    let gone = rule(
        boss,
        "옛 계정 규칙",
        &["옛", "old"],
        "옛 규칙",
        "default",
        "personal",
    );
    link(boss, &main, &plain, None);
    link(boss, &main, &extra, None);
    link(boss, &must, &main, None);
    link(boss, &main, &exc, Some("예외: 회사 저장소"));
    link(boss, &main, &gone, None);
    link(boss, &main, &fourth, None);
    link(boss, &fourth, &extra, None);
    ok(store::retire(
        &db::conn(),
        who(boss),
        &json!({ "id": gone, "reason": "시험" }),
        today(),
    ));

    let after = search(boss, "푸시 push");
    // 결과 순서와 개수는 그대로
    assert_eq!(ids(&before), ids(&after));
    let pos = |id: &str| ids(&after).iter().position(|x| x == id).unwrap();
    let s = see(&after, pos(&main));
    // note 가 있는 것, must, 최근 것 순서로 최대 3개. 내린 것과 이미 결과에 있는 것(fourth)은 뺀다
    assert!(pos(&main) < 3, "{:?}", ids(&after));
    {
        assert_eq!(s.len(), 3, "{s:?}");
        assert_eq!(s[0], exc);
        assert_eq!(s[1], must);
        assert!(!s.contains(&gone) && !s.contains(&fourth));
        let first = &after["results"][pos(&main)]["see"][0];
        assert_eq!(first["note"], "예외: 회사 저장소");
        assert_eq!(first["first"], "회사 저장소는 회사 계정을 쓴다");
    }
    // 4번째 결과에는 붙이지 않는다
    assert!(after["results"][3].get("see").is_none());
    // 앞 결과에 덧붙인 기억은 다음 결과에 다시 붙이지 않는다
    let all: Vec<String> = (0..3).flat_map(|i| see(&after, i)).collect();
    let mut uniq = all.clone();
    uniq.sort();
    uniq.dedup();
    assert_eq!(all.len(), uniq.len());
    let _ = third;

    // 할 일은 이어져 있어도 붙이지 않는다
    let chore = ok(store::write(
        &db::conn(),
        who(boss),
        &json!({
            "kind": "chore", "title": "계정 정리하기",
            "body": [{ "t": "text", "c": ["옛 계정을 정리한다"] }],
            "areas": ["dev"], "keys": ["정리", "cleanup", "계정"],
            "sources": [{ "kind": "conversation" }], "basis": "user",
        }),
        today(),
    ))["id"]
        .as_str()
        .unwrap()
        .to_string();
    link(boss, &chore, &second, Some("함께 할 일"));
    let with_chore = search(boss, "푸시 push");
    assert!((0..3).all(|i| !see(&with_chore, i).contains(&chore)));

    // PENSIEVE_SEE 가 on 이 아니면(기본) 붙이지 않는다
    // SAFETY: 이 파일의 시험은 하나이고 찾기 사이에 다른 스레드가 환경변수를 읽지 않는다
    unsafe { std::env::remove_var("PENSIEVE_SEE") };
    let off = search(boss, "푸시 push");
    unsafe { std::env::set_var("PENSIEVE_SEE", "on") };
    assert_eq!(ids(&off), ids(&before));
    assert!((0..3).all(|i| see(&off, i).is_empty()));

    // get 의 관계에 첫 줄
    let got = ok(store::get(
        &db::conn(),
        who(boss),
        &json!({ "id": main }),
        today(),
    ));
    let l = got["links"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["id"] == json!(exc))
        .unwrap();
    assert_eq!(l["first"], "회사 저장소는 회사 계정을 쓴다");

    // 남의 개인 기억은 전체 기억에 이어져 있어도 붙지 않는다
    let shared = rule(
        boss,
        "전체 배포 창구",
        &["창구", "window"],
        "배포는 창구로 한다",
        "default",
        "all",
    );
    let mine = rule(
        amy,
        "에이미 직접 배포",
        &["에이미", "amy"],
        "에이미는 직접 한다",
        "default",
        "personal",
    );
    link(amy, &mine, &shared, Some("예외"));
    let b = search(boss, "창구");
    assert_eq!(ids(&b), vec![shared.clone()]);
    assert!(see(&b, 0).is_empty());
    let a = search(amy, "창구");
    assert_eq!(see(&a, 0), vec![mine.clone()]);

    // 계층 기억에서 나가는 관계의 note 에는 연락처를 적지 못한다
    let other = rule(
        boss,
        "전체 창구 시간",
        &["창구", "hours"],
        "평일에 연다",
        "default",
        "all",
    );
    let m = refused(store::link(
        &db::conn(),
        who(boss),
        &json!({ "add": [{ "rel": "related", "from": shared, "to": other, "props": { "note": "문의 kim.minsu@hanmail.net" } }], "reason": "시험" }),
        today(),
    ));
    assert!(m.contains("note"), "{m}");

    let _ = std::fs::remove_dir_all(&dir);
}
