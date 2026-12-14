//! 화면에서 온 표의 연산
use std::sync::Arc;

use axum::body::Body;
use axum::http::{Request, header};
use donote_backend::bootstrap;
use donote_backend::core::app::App;
use donote_backend::docs::repo::Author;
use donote_backend::{pending, server, store};
use serde_json::{Value, json};
use tokio::sync::watch;
use tower::ServiceExt;

const PAGE: &str = "{\"v\":1,\"title\":\"살 것\",\"icon\":null,\"parent\":null}
{\"id\":\"b_x\",\"t\":\"text\",\"c\":[\"위\"]}
{\"id\":\"b_t\",\"t\":\"table\",\"view\":\"table\",\"table\":\"t_1\"}
";
const OTHER: &str = "{\"v\":1,\"title\":\"다른 곳\",\"icon\":null,\"parent\":null}\n";
const TABLE: &str = "{\"v\":1,\"cols\":[{\"id\":\"c_name\",\"t\":\"content\",\"name\":\"내용\"},{\"id\":\"c_kind\",\"t\":\"kind\",\"name\":\"구분\",\"kinds\":[{\"id\":\"k_1\",\"name\":\"조명\",\"color\":1},{\"id\":\"k_2\",\"name\":\"목재\",\"color\":2}]},{\"id\":\"c_when\",\"t\":\"datetime\",\"name\":\"일시\"},{\"id\":\"c_done\",\"t\":\"check\",\"name\":\"상태\"},{\"id\":\"c_cost\",\"t\":\"money\",\"name\":\"금액\"}]}
{\"id\":\"r_1\",\"c_name\":[\"레일 조명\"],\"c_kind\":\"k_1\",\"c_when\":\"2026-12-03T10:00\",\"c_done\":true,\"c_cost\":184000}
{\"id\":\"r_2\",\"c_name\":[\"상판\"],\"c_kind\":\"k_2\",\"c_when\":\"2026-12-05\"}
{\"id\":\"r_3\",\"c_cost\":-90000}
";

struct Client {
    app: Arc<App>,
    cookie: String,
}

impl Client {
    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> (u16, Value) {
        let mut b = Request::builder()
            .method(method)
            .uri(path)
            .header(header::COOKIE, &self.cookie);
        let bytes = body.map(|v| v.to_string().into_bytes()).unwrap_or_default();
        if !bytes.is_empty() {
            b = b
                .header(header::CONTENT_TYPE, "application/json")
                .header(header::CONTENT_LENGTH, bytes.len());
        }
        let (_stop, rx) = watch::channel(false);
        let router = server::router(self.app.clone(), rx);
        let res = router.oneshot(b.body(Body::from(bytes)).unwrap()).await;
        let res = res.unwrap();
        let status = res.status().as_u16();
        let cookie = res.headers().get(header::SET_COOKIE).cloned();
        let body = axum::body::to_bytes(res.into_body(), 1 << 26).await;
        let mut v: Value = serde_json::from_slice(&body.unwrap()).unwrap_or(Value::Null);
        if let Some(c) = cookie {
            v["cookie"] = json!(c.to_str().unwrap().split(';').next());
        }
        (status, v)
    }

    async fn ops(&self, ops: Value) -> (u16, Value) {
        self.call(
            "POST",
            "/api/pages/p_buy/ops",
            Some(json!({ "ops": with_table(ops) })),
        )
        .await
    }

    async fn ok(&self, ops: Value) -> Value {
        let (status, v) = self.ops(ops.clone()).await;
        assert_eq!(status, 200, "{ops} {v}");
        v
    }

    /// 화면이 낡았다. 아무것도 바뀌지 않는다
    async fn stale(&self, ops: Value) {
        self.refused(409, "changed", ops).await;
    }

    async fn refused(&self, want: u16, why: &str, ops: Value) {
        let before = self.page().await;
        let (status, v) = self.ops(ops.clone()).await;
        assert_eq!((status, v["error"].as_str()), (want, Some(why)), "{ops}");
        assert_eq!(self.page().await, before, "{ops}");
    }

    async fn page(&self) -> Value {
        self.call("GET", "/api/pages/p_buy", None).await.1
    }

    async fn table(&self) -> Value {
        self.page().await["tables"]["t_1"].clone()
    }

    async fn row(&self, id: &str) -> Value {
        find(&self.table().await["rows"], id)
    }

    async fn col(&self, id: &str) -> Value {
        find(&self.table().await["cols"], id)
    }

    async fn order(&self, what: &str) -> Vec<String> {
        let t = self.table().await;
        let list = t[what].as_array().unwrap().iter();
        list.map(|i| i["id"].as_str().unwrap().to_string())
            .collect()
    }
}

fn find(list: &Value, id: &str) -> Value {
    let mut all = list.as_array().unwrap().iter();
    all.find(|i| i["id"] == id).cloned().unwrap_or(Value::Null)
}

/// 표를 적지 않은 연산은 시험하는 표의 것이다
fn with_table(mut ops: Value) -> Value {
    for o in ops.as_array_mut().unwrap() {
        let op = o["op"].as_str().unwrap_or("").to_string();
        if o.get("table").is_none() && (op == "cell" || op.contains('_')) {
            o["table"] = json!("t_1");
        }
    }
    ops
}

fn cell(row: &str, col: &str, was: Value, value: Value) -> Value {
    let t = match col {
        "c_name" => "content",
        "c_kind" => "kind",
        "c_when" => "datetime",
        "c_done" => "check",
        _ => "money",
    };
    json!({ "op": "cell", "row": row, "col": col, "t": t, "was": was, "value": value })
}

fn flush() {
    pending::flush(&store::write_lock()).unwrap();
}

/// 처음 모양으로
fn reset() {
    flush();
    let s = store::repo().snapshot().unwrap();
    let docs = [
        ("/pages/p_buy.jsonl", PAGE),
        ("/pages/p_other.jsonl", OTHER),
        ("/tables/t_1.jsonl", TABLE),
    ];
    let docs = docs
        .iter()
        .map(|(p, t)| (p.to_string(), t.to_string()))
        .collect();
    store::repo()
        .commit(s.commit.as_deref(), &docs, Author::Manual, "처음")
        .unwrap();
}

fn committed(path: &str) -> Option<String> {
    flush();
    let s = store::repo().snapshot().unwrap();
    s.docs.get(path).map(|d| d.text.clone())
}

// DB 연결이 프로세스에 하나라 이 파일의 시험은 함수 하나로 이어서 본다
#[tokio::test]
async fn tables_are_edited() {
    let dir = std::env::temp_dir().join(format!("donote-tables-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    // SAFETY: 다른 스레드가 환경변수를 읽기 전이다 (이 파일의 시험은 이것뿐)
    unsafe {
        std::env::set_var("DATA_DIR", &dir);
        std::env::set_var("INITIAL_USERNAME", "tester");
        std::env::set_var("INITIAL_PASSWORD", "secret-pw");
        std::env::set_var("COMMIT_SECONDS", "3600");
    }
    let app = Arc::new(bootstrap::app().await.unwrap());
    let mut c = Client {
        app,
        cookie: String::new(),
    };
    reset();
    let get = c.call("POST", "/api/pages/p_buy/ops", Some(json!({ "ops": [] })));
    assert_eq!(get.await.0, 401);
    let login = json!({ "username": "tester", "password": "secret-pw" });
    let (_, v) = c.call("POST", "/api/auth/login", Some(login)).await;
    c.cookie = v["cookie"].as_str().unwrap().to_string();

    cells(&c).await;
    wrong_cells(&c).await;
    rows(&c).await;
    cols(&c).await;
    kinds(&c).await;
    calendar(&c).await;
    batches(&c).await;
    revs(&c).await;
    moved_and_gone(&c).await;
    cell_pages(&c).await;
    let _ = std::fs::remove_dir_all(&dir);
}

async fn cells(c: &Client) {
    reset();
    // 다섯 종류
    c.ok(json!([
        cell(
            "r_2",
            "c_name",
            json!(["상판"]),
            json!(["물푸레 ", "상판\n두 장", "", { "page": "p_other" }])
        ),
        cell("r_2", "c_kind", json!("k_2"), json!("k_1")),
        cell(
            "r_2",
            "c_when",
            json!("2026-12-05"),
            json!("2026-12-05T18:30")
        ),
        cell("r_2", "c_done", json!(null), json!(true)),
        cell("r_2", "c_cost", json!(null), json!(-1000)),
    ]))
    .await;
    let want = json!({ "id": "r_2", "c_name": ["물푸레 상판\n두 장", { "page": "p_other" }], "c_kind": "k_1", "c_when": "2026-12-05T18:30", "c_done": true, "c_cost": -1000 });
    assert_eq!(c.row("r_2").await, want);
    let text = committed("/tables/t_1.jsonl").unwrap();
    assert!(text.contains(&format!("{want}\n")), "{text}");
    // 화면이 그릴 이름도 함께 온다
    assert_eq!(c.page().await["pages"]["p_other"]["title"], "다른 곳");

    // 비우기. 빈 칸을 적는 법은 여러 가지다
    for (col, was, empty) in [
        ("c_name", want["c_name"].clone(), json!([])),
        ("c_kind", json!("k_1"), json!(null)),
        ("c_when", json!("2026-12-05T18:30"), json!(null)),
        ("c_done", json!(true), json!(false)),
        ("c_cost", json!(-1000), json!(null)),
    ] {
        c.ok(json!([cell("r_2", col, was, empty)])).await;
    }
    assert_eq!(c.row("r_2").await, json!({ "id": "r_2" }));
    for empty in [json!(null), json!(false)] {
        c.ok(json!([cell("r_2", "c_done", empty.clone(), json!(true))]))
            .await;
        c.ok(json!([cell("r_2", "c_done", json!(true), empty)]))
            .await;
    }
    for empty in [json!(null), json!([]), json!([""])] {
        c.ok(json!([cell("r_2", "c_name", empty.clone(), json!(["ㄱ"]))]))
            .await;
        c.ok(json!([cell("r_2", "c_name", json!(["", "ㄱ"]), empty)]))
            .await;
    }

    // 숫자 칸은 소수 6자리까지 받는다
    c.ok(json!([cell("r_3", "c_cost", json!(-90000), json!(0.125))]))
        .await;
    c.ok(json!([cell("r_3", "c_cost", json!(0.125), json!(-90000))]))
        .await;

    // 보던 값이 아니면 거절한다
    c.ok(json!([cell("r_1", "c_cost", json!(184000), json!(200000))]))
        .await;
    c.stale(json!([cell("r_1", "c_cost", json!(184000), json!(1))]))
        .await;
    let (_, v) = c
        .ops(json!([cell("r_1", "c_cost", json!(184000), json!(1))]))
        .await;
    assert_eq!((&v["table"], &v["now"]), (&json!("t_1"), &json!(200000)));
    // 이미 그 값이면 된다. 다시 온 같은 연산도 된다
    c.ok(json!([cell("r_1", "c_cost", json!(184000), json!(200000))]))
        .await;
    // 같은 행의 다른 칸은 부딪치지 않는다
    c.ok(json!([cell(
        "r_1",
        "c_name",
        json!(["레일 조명"]),
        json!(["레일"])
    )]))
    .await;
    // 없는 행과 열
    c.stale(json!([cell("r_9", "c_cost", json!(null), json!(1))]))
        .await;
    c.stale(json!([cell("r_1", "c_gone", json!(null), json!(1))]))
        .await;
    // 그사이 종류가 바뀐 열
    let mut other = cell("r_1", "c_cost", json!(200000), json!(["글"]));
    other["t"] = json!("content");
    c.stale(json!([other])).await;
}

async fn wrong_cells(c: &Client) {
    reset();
    for (col, v) in [
        ("c_cost", json!("1000")),
        ("c_cost", json!(1.2345678)),
        ("c_cost", json!(1e16)),
        ("c_cost", json!(9_007_199_254_740_992i64)),
        ("c_cost", json!(true)),
        ("c_done", json!("true")),
        ("c_done", json!(1)),
        ("c_when", json!("2026-02-30")),
        ("c_when", json!("2026-12-01T24:00")),
        ("c_when", json!("26년12월01일")),
        ("c_kind", json!(1)),
        ("c_kind", json!(["k_1"])),
        ("c_name", json!("글")),
        ("c_name", json!([1])),
        ("c_name", json!([{ "up": "u_1" }])),
        ("c_name", json!([{ "file": "a", "as": "thumb" }])),
        ("c_name", json!(["\u{0}"])),
    ] {
        let was = c.row("r_1").await[col].clone();
        c.refused(
            400,
            "invalid_request",
            json!([cell("r_1", col, was, v.clone())]),
        )
        .await;
    }
    for key in ["row", "col", "t", "was", "value"] {
        let mut op = cell("r_1", "c_cost", json!(184000), json!(1));
        op.as_object_mut().unwrap().remove(key);
        c.refused(400, "invalid_request", json!([op])).await;
    }
    c.refused(
        400,
        "invalid_request",
        json!([{ "op": "cell", "table": 1 }]),
    )
    .await;
    // 없는 것을 가리키는 칸
    let file = cell(
        "r_1",
        "c_name",
        json!(["레일 조명"]),
        json!([{ "file": "gone" }]),
    );
    let (status, v) = c.ops(json!([file])).await;
    assert_eq!((status, &v["files"]), (422, &json!(["gone"])));
    for piece in [json!({ "page": "p_no" }), json!({ "user": 99 })] {
        let op = cell("r_1", "c_name", json!(["레일 조명"]), json!([piece]));
        c.refused(422, "invalid_documents", json!([op])).await;
    }
    // 없는 표
    let mut op = cell("r_1", "c_cost", json!(184000), json!(1));
    op["table"] = json!("t_no");
    c.stale(json!([op])).await;
}

fn row(after: Value, row: Value) -> Value {
    let types = json!({ "c_name": "content", "c_kind": "kind", "c_when": "datetime", "c_done": "check", "c_cost": "money" });
    json!({ "op": "row_insert", "after": after, "row": row, "types": types })
}

async fn rows(c: &Client) {
    reset();
    c.ok(json!([
        row(json!(null), json!({ "id": "r_a" })),
        row(
            json!("r_1"),
            json!({ "id": "r_b", "c_cost": 5, "c_name": ["새 줄"], "c_done": false })
        ),
    ]))
    .await;
    assert_eq!(c.order("rows").await, ["r_a", "r_1", "r_b", "r_2", "r_3"]);
    let want = json!({ "id": "r_b", "c_name": ["새 줄"], "c_cost": 5 });
    assert_eq!(c.row("r_b").await, want);
    let text = committed("/tables/t_1.jsonl").unwrap();
    assert!(text.contains(&format!("{want}\n")), "{text}");
    // 다시 온 같은 넣기는 한 번만
    c.ok(json!([row(
        json!("r_1"),
        json!({ "id": "r_b", "c_cost": 5, "c_name": ["새 줄"] })
    )]))
    .await;
    c.stale(json!([row(
        json!("r_1"),
        json!({ "id": "r_b", "c_cost": 6 })
    )]))
    .await;
    c.stale(json!([row(json!("r_no"), json!({ "id": "r_c" }))]))
        .await;
    c.stale(json!([row(
        json!(null),
        json!({ "id": "r_c", "c_kind": "k_9" })
    )]))
    .await;
    let mut gone = row(json!(null), json!({ "id": "r_c", "c_gone": 1 }));
    gone["types"]["c_gone"] = json!("money");
    c.stale(json!([gone])).await;
    for bad in [
        row(json!(null), json!({})),
        row(json!(null), json!({ "id": "x" })),
        row(json!(null), json!({ "id": "r_c", "c_cost": "1" })),
        row(json!(null), json!({ "id": "r_c", "c_none": 1 })),
        row(json!(1), json!({ "id": "r_c" })),
        json!({ "op": "row_insert", "row": { "id": "r_c" }, "types": {} }),
    ] {
        c.refused(400, "invalid_request", json!([bad])).await;
    }

    // 자리
    let shift = |id: &str, after: Value| json!([{ "op": "row_move", "id": id, "after": after }]);
    c.ok(shift("r_3", json!(null))).await;
    c.ok(shift("r_a", json!("r_2"))).await;
    assert_eq!(c.order("rows").await, ["r_3", "r_1", "r_b", "r_2", "r_a"]);
    c.ok(shift("r_a", json!("r_2"))).await;
    c.stale(shift("r_no", json!(null))).await;
    c.stale(shift("r_1", json!("r_no"))).await;
    c.refused(400, "invalid_request", shift("r_1", json!("r_1")))
        .await;

    // 지우기. 그사이 어느 칸이든 바뀌었으면 거절한다
    let remove =
        |id: &str, was: &Value| json!([{ "op": "row_remove", "id": id, "was": was.clone() }]);
    let was = c.row("r_2").await;
    c.ok(json!([cell("r_2", "c_done", json!(null), json!(true))]))
        .await;
    c.stale(remove("r_2", &was)).await;
    let mut was = c.row("r_2").await;
    c.refused(
        400,
        "invalid_request",
        json!([{ "op": "row_remove", "id": "r_2" }]),
    )
    .await;
    // 그사이 없어진 열은 보던 행에 남아 있어도 된다
    was["c_gone"] = json!(1);
    c.ok(remove("r_2", &was)).await;
    c.ok(remove("r_2", &was)).await;
    assert_eq!(c.row("r_2").await, Value::Null);
    // 빈 표도 된다
    for id in ["r_3", "r_1", "r_b", "r_a"] {
        let was = c.row(id).await;
        c.ok(remove(id, &was)).await;
    }
    assert_eq!(c.table().await["rows"], json!([]));
}

async fn cols(c: &Client) {
    reset();
    let add = |after: Value, col: Value, cells: Value| json!([{ "op": "col_insert", "after": after, "col": col, "cells": cells }]);
    let when2 = json!({ "id": "c_w2", "t": "datetime", "name": "일시2", "alias": "받는 날" });
    c.ok(add(json!("c_name"), when2.clone(), json!({}))).await;
    assert_eq!(
        c.order("cols").await,
        ["c_name", "c_w2", "c_kind", "c_when", "c_done", "c_cost"]
    );
    c.ok(add(json!("c_name"), when2.clone(), json!({}))).await;
    // 자동 이름은 하나뿐이다. 다른 기기가 먼저 만들었으면 다시 정한다
    c.stale(add(
        json!(null),
        json!({ "id": "c_w3", "t": "datetime", "name": "일시2" }),
        json!({}),
    ))
    .await;
    c.stale(add(
        json!(null),
        json!({ "id": "c_w2", "t": "money", "name": "금액2" }),
        json!({}),
    ))
    .await;
    c.stale(add(
        json!("c_no"),
        json!({ "id": "c_m2", "t": "money", "name": "금액2" }),
        json!({}),
    ))
    .await;
    c.stale(add(
        json!(null),
        json!({ "id": "c_m2", "t": "money", "name": "금액2" }),
        json!({ "r_no": 1 }),
    ))
    .await;
    for bad in [
        json!({ "id": "c_m2", "t": "money", "name": "원" }),
        json!({ "id": "c_m2", "t": "date", "name": "일시3" }),
        json!({ "id": "m2", "t": "money", "name": "금액2" }),
        json!({ "id": "c_m2", "t": "kind", "name": "구분2" }),
        json!({ "id": "c_m2", "t": "money", "name": "금액2", "kinds": [] }),
        json!({ "id": "c_m2", "t": "money", "name": "금액2", "x": 1 }),
    ] {
        c.refused(400, "invalid_request", add(json!(null), bad, json!({})))
            .await;
    }

    // 숫자 열의 자동 이름은 숫자이고, 예전 이름 금액도 받는다
    let number = json!({ "id": "c_n1", "t": "money", "name": "숫자" });
    c.ok(add(json!(null), number.clone(), json!({}))).await;
    c.refused(
        400,
        "invalid_request",
        add(
            json!(null),
            json!({ "id": "c_n2", "t": "content", "name": "숫자2" }),
            json!({}),
        ),
    )
    .await;
    c.ok(json!([{ "op": "col_remove", "id": "c_n1", "was": number, "cells": {} }]))
        .await;

    // 별칭
    let set =
        |was: &Value, col: Value| json!([{ "op": "col_set", "was": was.clone(), "col": col }]);
    let cost = c.col("c_cost").await;
    let named = json!({ "id": "c_cost", "t": "money", "name": "금액", "alias": "값" });
    c.ok(set(&cost, named.clone())).await;
    c.ok(set(&cost, named.clone())).await;
    c.stale(set(
        &cost,
        json!({ "id": "c_cost", "t": "money", "name": "금액", "alias": "돈" }),
    ))
    .await;
    // 빈 별칭은 없는 것이다
    c.ok(set(
        &named,
        json!({ "id": "c_cost", "t": "money", "name": "금액", "alias": "" }),
    ))
    .await;
    assert_eq!(c.col("c_cost").await, cost);
    for bad in [
        json!({ "id": "c_cost", "t": "content", "name": "내용2" }),
        json!({ "id": "c_cost", "t": "money", "name": "금액2" }),
        json!({ "id": "c_cost", "t": "money", "name": "금액", "alias": "두\n줄" }),
    ] {
        c.refused(400, "invalid_request", set(&cost, bad)).await;
    }
    c.stale(set(
        &when2,
        json!({ "id": "c_no", "t": "datetime", "name": "일시2" }),
    ))
    .await;

    // 자리. 행에 적힌 순서도 따라간다
    c.ok(json!([{ "op": "col_move", "id": "c_cost", "after": null }]))
        .await;
    assert_eq!(c.order("cols").await[0], "c_cost");
    let text = committed("/tables/t_1.jsonl").unwrap();
    assert!(
        text.contains("{\"id\":\"r_1\",\"c_cost\":184000,\"c_name\""),
        "{text}"
    );
    c.stale(json!([{ "op": "col_move", "id": "c_no", "after": null }]))
        .await;
    c.stale(json!([{ "op": "col_move", "id": "c_cost", "after": "c_no" }]))
        .await;

    // 지우기. 그 열의 칸이 바뀌었으면 거절한다
    let remove = |was: &Value, cells: Value| json!([{ "op": "col_remove", "id": was["id"], "was": was.clone(), "cells": cells }]);
    let cells = json!({ "r_1": 184000, "r_3": -90000 });
    c.stale(remove(&cost, json!({ "r_1": 184000 }))).await;
    c.ok(json!([cell("r_2", "c_cost", json!(null), json!(7))]))
        .await;
    c.stale(remove(&cost, cells)).await;
    c.stale(remove(
        &named,
        json!({ "r_1": 184000, "r_2": 7, "r_3": -90000 }),
    ))
    .await;
    let cells = json!({ "r_1": 184000, "r_2": 7, "r_3": -90000, "r_gone": 1 });
    c.ok(remove(&cost, cells.clone())).await;
    c.ok(remove(&cost, cells)).await;
    assert_eq!(c.row("r_3").await, json!({ "id": "r_3" }));
    // 되살리면 칸도 함께 온다
    let back = json!({ "r_1": 184000, "r_2": 7, "r_3": -90000 });
    c.ok(add(json!("c_done"), cost.clone(), back)).await;
    assert_eq!(c.row("r_3").await, json!({ "id": "r_3", "c_cost": -90000 }));
    c.refused(
        400,
        "invalid_request",
        add(
            json!(null),
            json!({ "id": "c_x", "t": "check", "name": "상태2" }),
            json!({ "r_1": 1 }),
        ),
    )
    .await;

    // 열 하나는 남는다
    for id in ["c_w2", "c_kind", "c_when", "c_done", "c_cost"] {
        let was = c.col(id).await;
        let t = c.table().await;
        let mut cells = json!({});
        for r in t["rows"].as_array().unwrap() {
            if let Some(v) = r.get(id) {
                cells[r["id"].as_str().unwrap()] = v.clone();
            }
        }
        c.ok(remove(&was, cells)).await;
    }
    let was = c.col("c_name").await;
    let cells = json!({ "r_1": ["레일 조명"], "r_2": ["상판"] });
    c.stale(remove(&was, cells)).await;
}

async fn kinds(c: &Client) {
    reset();
    let was = c.col("c_kind").await;
    let with = |kinds: Value| {
        let mut col = json!({ "id": "c_kind", "t": "kind", "name": "구분" });
        col["kinds"] = kinds;
        col
    };
    let set = |was: &Value, col: &Value| json!([{ "op": "col_set", "was": was, "col": col }]);
    let light = json!({ "id": "k_1", "name": "조명", "color": 1 });
    let wood = json!({ "id": "k_2", "name": "목재", "color": 2 });
    let paint = json!({ "id": "k_3", "name": "페인트", "color": 3 });
    let three = with(json!([paint, light, wood]));
    c.ok(set(&was, &three)).await;
    c.stale(set(&was, &with(json!([light])))).await;
    c.ok(json!([cell("r_3", "c_kind", json!(null), json!("k_3"))]))
        .await;
    // 지운 구분을 쓰던 칸은 같은 묶음에서 비워진다
    let two = with(json!([paint, wood]));
    c.ok(set(&three, &two)).await;
    assert_eq!(c.row("r_1").await.get("c_kind"), None);
    assert_eq!(c.row("r_2").await["c_kind"], "k_2");
    // 그사이 지워진 구분을 고르면 화면이 낡은 것이다
    c.stale(json!([cell("r_1", "c_kind", json!(null), json!("k_1"))]))
        .await;
    // 화면이 비운 것까지 함께 보내도 된다
    let one = with(json!([wood]));
    c.ok(json!([
        { "op": "col_set", "was": two, "col": one },
        cell("r_3", "c_kind", json!("k_3"), json!(null)),
    ]))
    .await;
    for bad in [
        json!([wood, { "id": "k_9", "name": "목재", "color": 3 }]),
        json!([wood, wood]),
        json!([{ "id": "k_9", "name": "", "color": 3 }]),
        json!([{ "id": "k_9", "name": "a", "color": 13 }]),
        json!([{ "id": "x", "name": "a", "color": 1 }]),
    ] {
        c.refused(400, "invalid_request", set(&one, &with(bad)))
            .await;
    }
}

async fn calendar(c: &Client) {
    reset();
    let view = |rev: &Value, v: &str| json!({ "op": "set", "rev": rev, "block": { "id": "b_t", "t": "table", "view": v, "table": "t_1" } });
    let block = |p: &Value| find(&p["blocks"], "b_t");
    let rev = block(&c.page().await)["rev"].clone();
    c.ok(json!([view(&rev, "calendar")])).await;
    let when = c.col("c_when").await;
    let cells = json!({ "r_1": "2026-12-03T10:00", "r_2": "2026-12-05" });
    let gone = json!({ "op": "col_remove", "id": "c_when", "was": when, "cells": cells });
    let back =
        json!({ "op": "col_insert", "after": "c_kind", "col": when, "cells": gone["cells"] });

    // 마지막 일시 열을 지우면 같은 묶음에서 표로 바뀐다
    c.ok(json!([gone])).await;
    let p = c.page().await;
    assert_eq!(block(&p)["view"], "table");
    flush();
    assert!(
        committed("/pages/p_buy.jsonl")
            .unwrap()
            .contains("\"view\":\"table\"")
    );
    // 그사이 일시 열이 없어졌으면 캘린더로 바꿀 수 없다
    c.stale(json!([view(&block(&p)["rev"], "calendar")])).await;
    // 일시 열을 되살리며 함께 바꾸는 것은 순서와 상관없이 된다
    let rev = block(&p)["rev"].clone();
    c.ok(json!([view(&rev, "calendar"), back])).await;
    let p = c.page().await;
    assert_eq!(block(&p)["view"], "calendar");
    assert_eq!(c.row("r_2").await["c_when"], "2026-12-05");
    // 화면이 보기를 함께 바꿔도 된다
    let rev = block(&p)["rev"].clone();
    c.ok(json!([gone, view(&rev, "table")])).await;
    assert_eq!(block(&c.page().await)["view"], "table");
    // 일시 열이 남아 있으면 그대로다
    let two = json!({ "op": "col_insert", "after": null, "col": { "id": "c_w2", "t": "datetime", "name": "일시2" }, "cells": {} });
    let rev = block(&c.page().await)["rev"].clone();
    c.ok(json!([back, two, view(&rev, "calendar")])).await;
    c.ok(json!([gone])).await;
    assert_eq!(block(&c.page().await)["view"], "calendar");
}

async fn batches(c: &Client) {
    reset();
    let name = || cell("r_1", "c_name", json!(["레일 조명"]), json!(["레일"]));
    let text = json!({ "op": "insert", "after": null, "block": { "id": "b_new", "t": "text", "c": ["글"] } });
    // 하나라도 안 되면 블럭도 표도 바뀌지 않는다
    c.stale(json!([
        name(),
        text,
        cell("r_1", "c_cost", json!(1), json!(2))
    ]))
    .await;
    c.refused(
        400,
        "invalid_request",
        json!([
            name(),
            text,
            cell("r_1", "c_cost", json!(184000), json!("x"))
        ]),
    )
    .await;
    let gone = cell("r_3", "c_name", json!(null), json!([{ "file": "gone" }]));
    let before = c.page().await;
    assert_eq!(c.ops(json!([name(), text, gone])).await.0, 422);
    assert_eq!(c.page().await, before);
    c.stale(json!([name(), { "op": "remove", "id": "b_x", "rev": "0" }]))
        .await;
    // 앞의 연산이 바꾼 것을 뒤의 연산이 본다
    c.ok(json!([
        name(),
        text,
        cell("r_1", "c_name", json!(["레일"]), json!(["레일 조명 4구"])),
        row(json!("r_1"), json!({ "id": "r_n" })),
        cell("r_n", "c_cost", json!(null), json!(3)),
        { "op": "row_move", "id": "r_n", "after": null },
    ]))
    .await;
    assert_eq!(c.order("rows").await, ["r_n", "r_1", "r_2", "r_3"]);
    assert_eq!(c.row("r_n").await, json!({ "id": "r_n", "c_cost": 3 }));
    // 쌓인 편집은 커밋 하나가 된다
    let count = || store::repo().snapshot().unwrap().commit.clone();
    let before = count();
    flush();
    assert_ne!(count(), before);
    let after = count();
    flush();
    assert_eq!(count(), after);
}

async fn revs(c: &Client) {
    reset();
    let p = c.page().await;
    let rev = p["tables"]["t_1"]["rev"].clone();
    assert!(rev.is_string());
    let v = c
        .ok(json!([cell("r_1", "c_cost", json!(184000), json!(1))]))
        .await;
    // 저장하기 전과 뒤의 표, 페이지 전체
    assert_eq!(v["tables"]["t_1"]["was"], rev);
    let now = c.page().await;
    assert_eq!(v["tables"]["t_1"]["rev"], now["tables"]["t_1"]["rev"]);
    assert_ne!(v["tables"]["t_1"]["rev"], rev);
    assert_eq!(v["rev"], now["rev"]);
    assert_ne!(now["rev"], p["rev"]);
    // 블럭의 해시는 표의 내용과 상관없다
    assert_eq!(p["blocks"], now["blocks"]);
    // 블럭만 바꾸면 표는 그대로다
    let text =
        json!({ "op": "insert", "after": null, "block": { "id": "b_n", "t": "text", "c": [] } });
    let v = c.ok(json!([text])).await;
    assert_eq!(v["tables"]["t_1"]["was"], v["tables"]["t_1"]["rev"]);
    // 도로 되돌리면 해시도 돌아온다
    let v = c
        .ok(json!([cell("r_1", "c_cost", json!(1), json!(184000))]))
        .await;
    assert_eq!(v["tables"]["t_1"]["rev"], rev);
    assert_eq!(committed("/tables/t_1.jsonl").unwrap(), TABLE);
}

async fn moved_and_gone(c: &Client) {
    reset();
    // 다른 페이지로 옮겨도 표는 그대로이고, 옮긴 줄 모르고 고친 칸도 저장된다
    c.ok(json!([{ "op": "send", "id": "b_t", "to": "p_other" }]))
        .await;
    assert_eq!(committed("/tables/t_1.jsonl").unwrap(), TABLE);
    let v = c
        .ok(json!([cell("r_1", "c_cost", json!(184000), json!(9))]))
        .await;
    assert_eq!(v["tables"], json!({}));
    let (_, other) = c.call("GET", "/api/pages/p_other", None).await;
    assert_eq!(other["tables"]["t_1"]["rows"][0]["c_cost"], 9);

    // 블럭을 지우면 표 파일도 같은 커밋에서 지워지고, 남은 편집은 받지 않는다
    let rev = find(&other["blocks"], "b_t")["rev"].clone();
    let ops = json!({ "ops": [{ "op": "remove", "id": "b_t", "rev": rev }] });
    let (status, _) = c
        .call("POST", "/api/pages/p_other/ops", Some(ops.clone()))
        .await;
    assert_eq!(status, 200);
    c.stale(json!([cell("r_1", "c_cost", json!(9), json!(10))]))
        .await;
    assert_eq!(committed("/tables/t_1.jsonl"), None);

    // 고치고 지우는 것을 한 묶음으로 보내도 된다
    reset();
    let rev = find(&c.page().await["blocks"], "b_t")["rev"].clone();
    c.ok(json!([
        cell("r_1", "c_cost", json!(184000), json!(9)),
        { "op": "remove", "id": "b_t", "rev": rev },
    ]))
    .await;
    assert_eq!(committed("/tables/t_1.jsonl"), None);
    // 표는 화면에서 만들 수 없다
    c.refused(
        400,
        "invalid_request",
        json!([{ "op": "insert", "after": null, "block": { "id": "b_t2", "t": "table", "view": "table", "table": "t_2" } }]),
    )
    .await;

    // 없는 페이지
    let ops = json!({ "ops": with_table(json!([cell("r_1", "c_cost", json!(1), json!(2))])) });
    let (status, _) = c.call("POST", "/api/pages/p_no/ops", Some(ops)).await;
    assert_eq!(status, 404);
}

/// 트리 어디에든 이 페이지가 있는지
fn in_tree(nodes: &Value, id: &str) -> bool {
    nodes
        .as_array()
        .unwrap()
        .iter()
        .any(|n| n["id"] == id || in_tree(&n["children"], id))
}

/// 표 칸이 가진 페이지. 칸에서 빠지면 함께 지워진다
async fn cell_pages(c: &Client) {
    reset();
    let born = json!({ "p_cell": { "title": "칸 페이지", "icon": null } });
    let mut op = cell(
        "r_2",
        "c_name",
        json!(["상판"]),
        json!(["상판 ", { "child": "p_cell" }]),
    );
    op["pages"] = born.clone();
    c.ok(json!([op.clone()])).await;
    let (code, v) = c.call("GET", "/api/pages/p_cell", None).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(v["parent"], "p_buy", "{v}");
    let (_, tree) = c.call("GET", "/api/pages", None).await;
    assert!(!in_tree(&tree["nodes"], "p_cell"), "{tree}");
    assert!(in_tree(&tree["nodes"], "p_buy"), "{tree}");
    // 같은 연산이 다시 와도 된다
    c.ok(json!([op])).await;

    // 다른 칸에 같은 페이지를 또 둘 수 없다
    c.refused(
        422,
        "invalid_documents",
        json!([cell(
            "r_1",
            "c_name",
            json!(["레일 조명"]),
            json!([{ "child": "p_cell" }])
        )]),
    )
    .await;
    // 페이지의 블럭 글에는 child 를 쓸 수 없다
    let (code, _) = c
        .ops(json!([{ "op": "insert", "after": "b_x", "block": { "t": "text", "c": [{ "child": "p_cell" }] } }]))
        .await;
    assert_eq!(code, 400);

    // 칸에서 빼면 페이지도 지워진다
    let now = json!(["상판 ", { "child": "p_cell" }]);
    c.ok(json!([cell("r_2", "c_name", now.clone(), json!(["상판"]))]))
        .await;
    assert_eq!(c.call("GET", "/api/pages/p_cell", None).await.0, 404);
    // 되돌려 다시 넣으면 빈 페이지로 되살아난다
    let mut back = cell("r_2", "c_name", json!(["상판"]), now.clone());
    back["pages"] = born;
    c.ok(json!([back])).await;
    assert_eq!(c.call("GET", "/api/pages/p_cell", None).await.0, 200);

    // 페이지를 지우면 칸에서도 빠진다
    let (code, v) = c.call("DELETE", "/api/pages/p_cell", None).await;
    assert!(code < 300, "{code} {v}");
    assert_eq!(c.row("r_2").await["c_name"], json!(["상판 "]));

    // page 블럭의 페이지를 칸으로 옮긴다. 같은 묶음에서 블럭을 지워도 페이지는 남는다
    let (_, v) = c
        .ops(json!([{ "op": "insert", "after": "b_x", "block": { "id": "b_kid", "t": "page", "page": "p_kid" }, "page": { "title": "옮길 것", "icon": null } }]))
        .await;
    let rev = v["revs"]["b_kid"].clone();
    c.ok(json!([
        cell("r_1", "c_name", json!(["레일 조명"]), json!([{ "child": "p_kid" }])),
        { "op": "remove", "id": "b_kid", "rev": rev },
    ]))
    .await;
    let (code, v) = c.call("GET", "/api/pages/p_kid", None).await;
    assert_eq!((code, &v["parent"]), (200, &json!("p_buy")), "{v}");

    // 행을 지우면 그 칸의 페이지도 지워진다
    let mut op = cell(
        "r_2",
        "c_name",
        json!(["상판 "]),
        json!([{ "child": "p_row" }]),
    );
    op["pages"] = json!({ "p_row": { "title": "", "icon": null } });
    c.ok(json!([op])).await;
    let was = c.row("r_2").await;
    c.ok(json!([{ "op": "row_remove", "id": "r_2", "was": was }]))
        .await;
    assert_eq!(c.call("GET", "/api/pages/p_row", None).await.0, 404);
}
