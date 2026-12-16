use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use donote_backend::docs::check::{
    Changes, Docs, Files, Known, check, check_changed, too_many_deletions,
};
use donote_backend::docs::library::Snapshot;
use donote_backend::docs::paths;
use donote_backend::docs::repo::{Author, Error, Repo};
use donote_backend::docs::scan::{check_dir, scan};
use serde_json::{Value, json};

const HOUSE: &str = "/pages/p_house.jsonl";
const WORK: &str = "/pages/p_work.jsonl";
const TRIP: &str = "/pages/p_trip.jsonl";
const BUY: &str = "/tables/t_buy.jsonl";
const HEAD: &str = "{\"v\":1,\"title\":\"새\",\"icon\":null,\"parent\":null}\n";

fn known() -> Known {
    Known {
        files: HashSet::from(["f1".to_string(), "f2".to_string()]),
        users: HashSet::from([1]),
    }
}

fn examples() -> Files {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/examples");
    let (files, errors) = scan(&dir, None).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    files
}

fn valid() -> Docs {
    check(&examples(), None, &known()).unwrap()
}

fn files_of(docs: &Docs) -> Files {
    docs.iter()
        .map(|(p, t)| (p.clone(), t.clone().into_bytes()))
        .collect()
}

/// 작업 사본 검사. `check(.., Some(base))` 에 건드리지 않은 문서를 되돌린 것과
/// `check_changed` 를 base 에 얹은 것이 같아야 한다. 새로 붙은 id 는 가리고 견준다
fn checked(files: &Files, base: &Docs) -> Result<Docs, Vec<String>> {
    let old = check(files, Some(base), &known()).map(|mut docs| {
        for (path, text) in docs.iter_mut() {
            if let (Some(now), Some(was)) = (files.get(path), base.get(path))
                && now == was.as_bytes()
            {
                *text = was.clone();
            }
        }
        docs
    });
    let snapshot = Snapshot::new(
        None,
        files_of(base)
            .into_iter()
            .map(|(p, b)| (p, Some(b)))
            .collect(),
    );
    let new = check_changed(files.clone(), &snapshot, &known()).map(|changes| {
        let mut docs = base.clone();
        for (path, text) in changes {
            match text {
                Some(t) => docs.insert(path, t),
                None => docs.remove(&path),
            };
        }
        docs
    });
    let sorted = |mut e: Vec<String>| {
        e.sort();
        e
    };
    match (&old, new) {
        (Ok(a), Ok(b)) => assert_eq!(masked(a, base), masked(&b, base)),
        (Err(a), Err(b)) => assert_eq!(sorted(a.clone()), sorted(b)),
        (a, b) => panic!("결과가 다름\n{a:?}\n{b:?}"),
    }
    old
}

/// base 에 없던 id 를 가린다
fn masked(docs: &Docs, base: &Docs) -> Docs {
    let all: String = base.values().cloned().collect();
    docs.iter()
        .map(|(p, text)| {
            let lines: Vec<String> = text
                .lines()
                .map(|l| {
                    let mut v: Value = serde_json::from_str(l).unwrap();
                    if let Some(id) = v.get("id").and_then(Value::as_str)
                        && !all.contains(&format!("\"{id}\""))
                    {
                        v["id"] = json!("새");
                    }
                    v.to_string()
                })
                .collect();
            (p.clone(), lines.join("\n"))
        })
        .collect()
}

fn page(lines: &str) -> Vec<u8> {
    format!("{HEAD}{lines}\n").into_bytes()
}

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("donote-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn examples_pass_and_keep_their_shape() {
    let docs = valid();
    assert_eq!(docs.len(), 4);
    assert_eq!(files_of(&docs), examples(), "예시는 저장 모양 그대로다");
    let again = checked(&files_of(&docs), &docs).unwrap();
    assert_eq!(again, docs);
}

#[test]
fn old_pages_read_as_they_were() {
    // 들여쓰기가 없던 문서는 글자 하나 바뀌지 않고, 0 단계는 적지 않는다
    let old = "{\"id\":\"b_o1\",\"t\":\"bullet\",\"c\":[\"가\"]}\n{\"id\":\"b_o2\",\"t\":\"number\",\"c\":[]}";
    let mut files = examples();
    files.insert("/pages/p_old.jsonl".into(), page(old));
    let docs = check(&files, None, &known()).unwrap();
    assert_eq!(docs["/pages/p_old.jsonl"].as_bytes(), page(old));
    let zero = "{\"id\":\"b_o1\",\"t\":\"text\",\"indent\":0,\"c\":[]}";
    files.insert("/pages/p_old.jsonl".into(), page(zero));
    let docs = check(&files, None, &known()).unwrap();
    assert!(!docs["/pages/p_old.jsonl"].contains("indent"));
    // 앞 블럭보다 깊어도 받는다. 화면이 줄여 그린다
    let deep = "{\"id\":\"b_o1\",\"t\":\"text\",\"indent\":3,\"c\":[]}";
    files.insert("/pages/p_old.jsonl".into(), page(deep));
    assert!(check(&files, None, &known()).is_ok());
}

/// 올바른 예시에서 한 군데만 바꾼 것. 기대한 이유 하나로만 거부돼야 한다
enum Bad {
    /// 있는 문서의 글자를 바꾼다
    Replace(&'static str, String, String),
    /// 새 파일
    Add(String, Vec<u8>),
    Remove(&'static str),
}
use Bad::{Add, Remove, Replace};

fn swap(path: &'static str, from: &str, to: &str) -> Bad {
    Replace(path, from.into(), to.into())
}

/// 새 페이지의 블럭 하나
fn block(s: &str) -> Bad {
    Add("/pages/p_new.jsonl".into(), page(s))
}

/// 새 페이지의 글 조각 하나
fn piece(s: &str) -> Bad {
    block(&format!(r#"{{"t":"text","c":[{s}]}}"#))
}

fn head(s: &str) -> Bad {
    Add("/pages/p_new.jsonl".into(), format!("{s}\n").into_bytes())
}

/// 표의 열 하나
fn col(from: &str, to: &str) -> Bad {
    swap(BUY, from, to)
}

fn cell(from: &str, to: &str) -> Bad {
    swap(BUY, from, to)
}

fn add(path: &str, bytes: &[u8]) -> Bad {
    Add(path.into(), bytes.to_vec())
}

#[test]
fn bad_documents_are_rejected() {
    let base = valid();
    let big = page(&format!(
        r#"{{"t":"text","c":["{}"]}}"#,
        "가".repeat(400_000)
    ));
    let only = HEAD.as_bytes();
    let table = |first: &str| {
        Add(
            "/tables/t_new.jsonl".into(),
            format!("{first}\n").into_bytes(),
        )
    };
    let cases: Vec<(Bad, &str)> = vec![
        // 파일 이름과 위치
        (add("/a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/p_.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/p_A.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/p_가.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/t_a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/p_a.json", only), "허용하지 않는 파일"),
        (add("/pages/p_a.md", only), "허용하지 않는 파일"),
        (add("/pages/p_a/p_b.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/../p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/../../p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages//p_a.jsonl", only), "허용하지 않는 파일"),
        (add("pages/p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/tables/p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/.git/p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/.p_a.jsonl", only), "허용하지 않는 파일"),
        (add("/pages/CLAUDE.md", only), "허용하지 않는 파일"),
        (add("/pages/p_a\n.jsonl", only), "허용하지 않는 파일"),
        (
            add("/pages/p_aaaaaaaaaaaaaaaaaaaaa.jsonl", only),
            "허용하지 않는 파일",
        ),
        (Add("/pages/p_big.jsonl".into(), big), "1MB"),
        (add("/pages/p_new.jsonl", b"\xff\xfe\n"), "UTF-8"),
        // 줄
        (add("/pages/p_new.jsonl", b""), "JSON 문법 오류"),
        (head("{"), "JSON 문법 오류"),
        (head("[]"), "한 줄은 객체"),
        (block(""), "JSON 문법 오류"),
        (
            block(r#"{"t":"text","c":[]} {"t":"text"}"#),
            "JSON 문법 오류",
        ),
        (block(r#"{"t":"text","t":"text"}"#), "두 번 나와요"),
        (
            block(r#"{"t":"text","c":[{"user":1,"user":1}]}"#),
            "두 번 나와요",
        ),
        // 머리
        (head(r#"{"v":2,"title":"a"}"#), "v 는 1"),
        (head(r#"{"title":"a"}"#), "v 는 1"),
        (head(r#"{"v":1}"#), "title 은"),
        (head(r#"{"v":1,"title":"가\n나"}"#), "title 은"),
        (
            head(&format!(r#"{{"v":1,"title":"{}"}}"#, "가".repeat(201))),
            "title 은",
        ),
        (head(r#"{"v":1,"title":"a","icon":"../a"}"#), "icon 은"),
        (head(r#"{"v":1,"title":"a","icon":3}"#), "icon 은"),
        (head(r#"{"v":1,"title":"a","parent":"t_a"}"#), "parent 는"),
        (
            head(r#"{"v":1,"title":"a","owner":1}"#),
            "정의에 없는 키 owner",
        ),
        // 블럭
        (block(r#"{"t":"quote","c":[]}"#), "t 는"),
        (block(r#"{"c":[]}"#), "t 는"),
        (block(r#"{"id":"b_w1","t":"text"}"#), "블럭 id b_w1 가"),
        (
            block("{\"id\":\"b_n\",\"t\":\"text\"}\n{\"id\":\"b_n\",\"t\":\"text\"}"),
            "id b_n 가 두 번",
        ),
        (block(r#"{"id":"r_1","t":"text"}"#), "id 모양이 아니에요"),
        (block(r#"{"id":"b_A","t":"text"}"#), "id 모양이 아니에요"),
        (block(r#"{"id":7,"t":"text"}"#), "id 모양이 아니에요"),
        (block(r#"{"t":"text","level":1}"#), "정의에 없는 키 level"),
        (block(r#"{"t":"text","__proto__":1}"#), "정의에 없는 키"),
        (block(r#"{"t":"heading"}"#), "level 은"),
        (block(r#"{"t":"heading","level":4}"#), "level 은"),
        (block(r#"{"t":"heading","level":"1"}"#), "level 은"),
        (block(r#"{"t":"text","indent":7}"#), "indent 는"),
        (block(r#"{"t":"text","indent":-1}"#), "indent 는"),
        (block(r#"{"t":"text","indent":"1"}"#), "indent 는"),
        (block(r#"{"t":"text","indent":1.5}"#), "indent 는"),
        (
            block(r#"{"t":"toggle","open":true}"#),
            "정의에 없는 키 open",
        ),
        (block(r#"{"t":"toggle","c":"글"}"#), "조각의 목록"),
        (
            block(r#"{"t":"heading","level":1,"c":["가\n나"]}"#),
            "줄바꿈",
        ),
        (
            block(r#"{"t":"check","on":false,"c":["가\n나"]}"#),
            "줄바꿈",
        ),
        (block(r#"{"t":"code","c":[{"user":1}]}"#), "코드에는 글자만"),
        (block(r#"{"t":"code","c":"글"}"#), "글자 조각의 목록"),
        (block(r#"{"t":"code","c":["a\u0001"]}"#), "제어 문자"),
        (block(r#"{"t":"code","lang":"C++","c":[]}"#), "lang 은"),
        (block(r#"{"t":"code","lang":"plain text"}"#), "lang 은"),
        (block(r#"{"t":"code","lang":3}"#), "lang 은"),
        (
            block(r#"{"t":"text","lang":"java","c":[]}"#),
            "정의에 없는 키 lang",
        ),
        (block(r#"{"t":"check","c":[]}"#), "on 은"),
        (block(r#"{"t":"check","on":1}"#), "on 은"),
        (block(r#"{"t":"remind","c":[]}"#), "at 은"),
        (block(r#"{"t":"remind","at":"2026-12-01"}"#), "at 은"),
        (block(r#"{"t":"remind","at":"2026-02-30T10:00"}"#), "at 은"),
        (block(r#"{"t":"remind","at":"2026-12-01T24:00"}"#), "at 은"),
        (block(r#"{"t":"remind","at":"2026-12-01T10:00Z"}"#), "at 은"),
        (
            block(r#"{"t":"remind","at":"2026-12-01T10:00","by":"1"}"#),
            "by 는",
        ),
        (
            block(r#"{"t":"remind","at":"2026-12-01T10:00","by":0}"#),
            "by 는",
        ),
        (block(r#"{"t":"text","by":1,"c":[]}"#), "정의에 없는 키 by"),
        (block(r#"{"t":"file","file":"f1"}"#), "as 는"),
        (block(r#"{"t":"file","as":"file"}"#), "file 은"),
        (
            block(r#"{"t":"file","file":"../a","as":"file"}"#),
            "file 은",
        ),
        (
            block(r#"{"t":"file","file":"f1","as":"file","w":100}"#),
            "w 는 thumb",
        ),
        (
            block(r#"{"t":"file","file":"f1","as":"thumb","w":1}"#),
            "w 는",
        ),
        (
            block(r#"{"t":"file","file":"f1","as":"thumb","w":1.5}"#),
            "w 는",
        ),
        (block(r#"{"t":"pageref","page":"b_a"}"#), "page 는"),
        (
            block(r#"{"t":"pageref","page":"p_trip","c":[]}"#),
            "정의에 없는 키 c",
        ),
        (
            block(r#"{"t":"table","view":"table","table":"p_a"}"#),
            "table 은",
        ),
        // 글 조각
        (block(r#"{"t":"text","c":"글"}"#), "조각의 목록"),
        (piece("3"), "글 조각이 아니에요"),
        (piece(r#"{"s":"가","b":1}"#), "서식 있는 글자"),
        (piece(r#"{"s":"가","i":true}"#), "서식 있는 글자"),
        (piece(r#"{"s":3,"b":true}"#), "서식 있는 글자"),
        (piece(r#"{"s":"가\u0000","b":true}"#), "제어 문자"),
        (piece("[]"), "글 조각이 아니에요"),
        (piece(r#""\u0000""#), "제어 문자"),
        (piece(r#""가\r나""#), "제어 문자"),
        (piece("{}"), "하나만 있는 객체"),
        (piece(r#"{"user":1,"page":"p_trip"}"#), "하나만 있는 객체"),
        (
            piece(r#"{"link":"https://example.com"}"#),
            "하나만 있는 객체",
        ),
        (piece(r#"{"user":"1"}"#), "user 는"),
        (piece(r#"{"page":"/pages/p_trip.jsonl"}"#), "page 는"),
        (piece(r#"{"file":""}"#), "file 은"),
        (piece(r#"{"remind":"2026-12-01"}"#), "remind 는"),
        (piece(r#"{"remind":"2026-12-01T10:00","by":-1}"#), "by 는"),
        (
            piece(r#"{"remind":"2026-12-01T10:00","by":1,"user":1}"#),
            "하나만 있는 객체",
        ),
        (piece(r#"{"user":1,"by":1}"#), "하나만 있는 객체"),
        (piece(r#"{"icon":"Lamp"}"#), "icon 은"),
        (piece(r#"{"icon":""}"#), "icon 은"),
        (piece(r#"{"icon":1}"#), "icon 은"),
        (piece(r#"{"icon":"lamp","user":1}"#), "하나만 있는 객체"),
        // 끊어진 참조
        (piece(r#"{"user":9}"#), "없는 사용자"),
        (piece(r#"{"page":"p_none"}"#), "없는 페이지"),
        (piece(r#"{"file":"nope"}"#), "없는 파일"),
        (block(r#"{"t":"pageref","page":"p_none"}"#), "없는 페이지"),
        (block(r#"{"t":"page","page":"p_none"}"#), "없는 페이지"),
        (
            block(r#"{"t":"file","file":"nope","as":"file"}"#),
            "없는 파일",
        ),
        (
            block(r#"{"t":"table","view":"table","table":"t_none"}"#),
            "없는 표",
        ),
        (
            swap(BUY, r#"{"file":"f2"}"#, r#"{"file":"nope"}"#),
            "없는 파일",
        ),
        (swap(BUY, r#"{"user":1}"#, r#"{"user":2}"#), "없는 사용자"),
        (
            swap(BUY, r#"{"user":1}"#, r#"{"page":"p_none"}"#),
            "없는 페이지",
        ),
        (Remove(TRIP), "없는 페이지"),
        (Remove(BUY), "없는 표"),
        // parent 와 page 블럭
        (Remove(HOUSE), "parent 가 없는 페이지"),
        (Remove(WORK), "없는 페이지"),
        (
            swap(
                HOUSE,
                "{\"id\":\"b_h2\",\"t\":\"page\",\"page\":\"p_work\"}\n",
                "",
            ),
            "page 블럭이나 이 페이지를 가진 표 칸이 없어요",
        ),
        (
            swap(WORK, r#""parent":"p_house""#, r#""parent":"p_none""#),
            "parent 가 없는 페이지",
        ),
        (
            swap(WORK, r#""parent":"p_house""#, r#""parent":null"#),
            "parent 가 이 페이지가 아니에요",
        ),
        (
            swap(TRIP, r#""parent":null"#, r#""parent":"p_house""#),
            "page 블럭이나 이 페이지를 가진 표 칸이 없어요",
        ),
        (
            swap(HOUSE, r#""t":"pageref""#, r#""t":"page""#),
            "parent 가 이 페이지가 아니에요",
        ),
        (
            swap(
                HOUSE,
                r#"{"id":"b_h3","t":"pageref","page":"p_trip"}"#,
                r#"{"id":"b_h3","t":"page","page":"p_work"}"#,
            ),
            "page 블럭이나 표 칸의 child 가 둘 이상",
        ),
        // 표를 가리키는 블럭
        (
            swap(
                WORK,
                "{\"id\":\"b_w7\",\"t\":\"table\",\"view\":\"calendar\",\"table\":\"t_buy\"}\n",
                "",
            ),
            "하나여야 해요 (지금 0개)",
        ),
        (
            block(r#"{"t":"table","view":"table","table":"t_buy"}"#),
            "하나여야 해요 (지금 2개)",
        ),
        (
            swap(
                WORK,
                r#"{"id":"b_w9","t":"number","c":["치수 확인"]}"#,
                r#"{"id":"b_w9","t":"table","view":"table","table":"t_buy"}"#,
            ),
            "하나여야 해요 (지금 2개)",
        ),
        (
            table(r#"{"v":1,"cols":[{"id":"c_1","t":"check","name":"상태"}]}"#),
            "하나여야 해요 (지금 0개)",
        ),
        (
            swap(WORK, r#""view":"calendar""#, r#""view":"board""#),
            "view 는",
        ),
        // 표의 열
        (
            col(r#"{"v":1,"cols""#, r#"{"v":1,"name":"a","cols""#),
            "정의에 없는 키 name",
        ),
        (col(r#"{"v":1,"#, r#"{"v":"1","#), "v 는 1"),
        (table(r#"{"v":1,"cols":[]}"#), "열이 하나 이상"),
        (table(r#"{"v":1}"#), "열이 하나 이상"),
        (col(r#""id":"c_cost""#, r#""id":"cost""#), "id 는 c_<id>"),
        (
            col(r#""id":"c_cost""#, r#""id":"c_name""#),
            "id c_name 가 두 번",
        ),
        (col(r#""t":"money""#, r#""t":"number""#), "t 는 money"),
        (col(r#""name":"금액""#, r#""name":"가격""#), "name 은 숫자"),
        (col(r#""name":"금액""#, r#""name":"금액1""#), "name 은 숫자"),
        (
            col(r#""name":"금액""#, r#""name":"금액02""#),
            "name 은 숫자",
        ),
        (
            col(
                r#""t":"datetime","name":"일시2""#,
                r#""t":"content","name":"내용""#,
            ),
            "이름 내용 이 두 번",
        ),
        (
            col(r#""alias":"받는 날""#, r#""alias":"가\n나""#),
            "alias 는",
        ),
        (
            col(r#""alias":"받는 날""#, r#""width":3"#),
            "정의에 없는 키 width",
        ),
        (
            col(r#""name":"상태""#, r#""name":"상태","kinds":[]"#),
            "kinds 는 kind 열",
        ),
        (
            col(
                r#","kinds":[{"id":"k_1","name":"조명","color":1},{"id":"k_2","name":"목재","color":2}]"#,
                "",
            ),
            "kinds 목록",
        ),
        (col(r#"{"id":"k_2""#, r#"{"id":"k_1""#), "id k_1 가 두 번"),
        (col(r#"{"id":"k_2""#, r#"{"id":"2""#), "id 는 k_<id>"),
        (
            col(r#""name":"목재""#, r#""name":"조명""#),
            "이름 조명 이 두 번",
        ),
        (col(r#""name":"목재""#, r#""name":"""#), "name 은 비어"),
        (col(r#""color":2"#, r#""color":0"#), "color 는"),
        (col(r#""color":2"#, r#""color":13"#), "color 는"),
        (col(r#""color":2"#, r##""color":"#fff""##), "color 는"),
        // 표의 행
        (cell(r#"{"id":"r_2""#, r#"{"id":"r_1""#), "id r_1 가 두 번"),
        (
            cell(r#"{"id":"r_2""#, r#"{"id":"b_2""#),
            "id 모양이 아니에요",
        ),
        (
            cell(r#""c_cost":184000"#, r#""c_none":1"#),
            "정의에 없는 키 c_none",
        ),
        (cell("184000", "\"184000\""), "수여야"),
        (cell("184000", "1.1234567"), "수여야"),
        (cell("184000", "9007199254740993"), "수여야"),
        (
            cell(r#""c_done":true"#, r#""c_done":"true""#),
            "true 또는 false",
        ),
        (
            cell(r#""c_kind":"k_1""#, r#""c_kind":"조명""#),
            "kinds 에 있는 id",
        ),
        (
            cell(r#""c_kind":"k_1""#, r#""c_kind":"k_9""#),
            "kinds 에 있는 id",
        ),
        (cell("2026-12-03T10:00", "2026-12-03 10:00"), "실제 날짜"),
        (cell("2026-12-03T10:00", "2026-13-03"), "실제 날짜"),
        (
            cell(r#""c_name":["낡은 책상 판매"]"#, r#""c_name":"낡은 책상""#),
            "조각의 목록",
        ),
    ];
    for (bad, want) in cases {
        let mut files = examples();
        let what = match &bad {
            Replace(path, from, to) => {
                let text = String::from_utf8(files[*path].clone()).unwrap();
                assert!(text.contains(from.as_str()), "예시에 없다: {from}");
                files.insert(path.to_string(), text.replacen(from, to, 1).into_bytes());
                format!("{path} {from} → {to}")
            }
            Add(path, bytes) => {
                files.insert(path.clone(), bytes.clone());
                let text = String::from_utf8_lossy(bytes);
                format!("{path} {}", text.chars().take(160).collect::<String>())
            }
            Remove(path) => {
                files.remove(*path);
                format!("지움 {path}")
            }
        };
        let errors = check(&files, None, &known()).expect_err(&what);
        assert!(
            checked(&files, &base).is_err(),
            "{what}: 작업 사본 검사가 통과함"
        );
        assert!(
            errors.iter().any(|e| e.contains(want)),
            "{what}\n기대: {want}\n{errors:?}"
        );
    }
}

/// 다른 이유가 함께 나오지 않아야 하는 것
#[test]
fn one_mistake_is_one_error() {
    for (path, from, to) in [
        (WORK, r#""level":2"#, r#""level":9"#),
        (BUY, "184000", "\"x\""),
        (
            HOUSE,
            r#""t":"pageref","page":"p_trip""#,
            r#""t":"pageref","page":"p_none""#,
        ),
    ] {
        let mut files = examples();
        let text = String::from_utf8(files[path].clone()).unwrap();
        files.insert(path.into(), text.replacen(from, to, 1).into_bytes());
        let errors = check(&files, None, &known()).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].starts_with(path), "{errors:?}");
    }
    // 여러 곳이 틀리면 모두 알린다
    let mut files = examples();
    files.insert(
        "/pages/p_new.jsonl".into(),
        page("{\"t\":\"x\"}\n{\"t\":\"heading\"}\n{"),
    );
    let errors = check(&files, None, &known()).unwrap_err();
    assert_eq!(errors.len(), 3, "{errors:?}");
    assert!(errors.iter().any(|e| e.contains("2번째 줄")));
    assert!(errors.iter().any(|e| e.contains("4번째 줄")));
}

#[test]
fn parents_do_not_loop() {
    let mut files = examples();
    let one = |id: &str, up: &str, b: &str| {
        (
            paths::page(id),
            format!(
                "{{\"v\":1,\"title\":\"{id}\",\"icon\":null,\"parent\":\"{up}\"}}\n{{\"id\":\"{b}\",\"t\":\"page\",\"page\":\"{up}\"}}\n"
            )
            .into_bytes(),
        )
    };
    files.extend([one("p_a", "p_b", "b_1a"), one("p_b", "p_a", "b_1b")]);
    let errors = check(&files, None, &known()).unwrap_err();
    assert!(
        errors.iter().all(|e| e.contains("처음으로 돌아와요")),
        "{errors:?}"
    );
    let mut files = examples();
    files.extend([one("p_a", "p_a", "b_1a")]);
    let errors = check(&files, None, &known()).unwrap_err();
    assert!(errors[0].contains("처음으로 돌아와요"), "{errors:?}");
}

#[test]
fn calendars_need_a_date_column() {
    let mut files = examples();
    let text = String::from_utf8(files[BUY].clone()).unwrap();
    let text = text
        .replace(
            r#"{"id":"c_when","t":"datetime","name":"일시2","alias":"받는 날"},"#,
            "",
        )
        .replace(r#","c_when":"2026-12-03T10:00""#, "")
        .replace(r#","c_when":"2026-12-05""#, "");
    files.insert(BUY.into(), text.into_bytes());
    let errors = check(&files, None, &known()).unwrap_err();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].contains("일시 열이 없는 표"), "{errors:?}");
}

#[test]
fn changed_ids_are_rejected() {
    let base = valid();
    let edit = |path: &str, from: &str, to: &str| {
        let mut files = files_of(&base);
        assert!(base[path].contains(from), "{from}");
        files.insert(path.into(), base[path].replacen(from, to, 1).into_bytes());
        checked(&files, &base)
    };
    for (path, from, to, want) in [
        (WORK, "\"b_w2\"", "\"b_zz\"", "원래 없던 id"),
        (BUY, "\"r_3\"", "\"r_9\"", "원래 없던 id"),
        (WORK, "\"id\":\"b_w2\",", "", "id b_w2 가 빠졌어요"),
        (BUY, "\"id\":\"r_3\",", "", "id r_3 가 빠졌어요"),
    ] {
        let errors = edit(path, from, to).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains(want), "{errors:?}");
    }
    // 지우는 것과 다른 페이지로 옮기는 것은 된다
    let line = "{\"id\":\"b_w2\",\"t\":\"check\",\"on\":true,\"c\":[\"벽 치수 재기\"]}\n";
    assert!(edit(WORK, line, "").is_ok());
    let mut files = files_of(&base);
    files.insert(WORK.into(), base[WORK].replacen(line, "", 1).into_bytes());
    files.insert(TRIP.into(), format!("{}{line}", base[TRIP]).into_bytes());
    assert!(checked(&files, &base).is_ok());
}

#[test]
fn only_changed_documents_are_checked_by_the_same_rules() {
    let base = valid();
    // 건드리지 않은 문서가 작업이 지운 문서를 가리킨다
    let mut files = files_of(&base);
    files.remove(TRIP);
    let errors = checked(&files, &base).unwrap_err();
    assert!(
        errors
            .iter()
            .any(|e| e.starts_with(WORK) && e.contains("없는 페이지")),
        "{errors:?}"
    );
    // 건드리지 않은 문서의 블럭 id 를 바뀐 문서에 적었다
    let mut files = files_of(&base);
    let line = base[HOUSE].lines().nth(1).unwrap();
    files.insert(TRIP.into(), format!("{}{line}\n", base[TRIP]).into_bytes());
    let errors = checked(&files, &base).unwrap_err();
    assert!(errors.iter().any(|e| e.contains("b_h1")), "{errors:?}");
    // 모양만 바꾼 문서는 바뀐 것이 없다
    let mut files = files_of(&base);
    files.insert(
        TRIP.into(),
        base[TRIP].replacen("\"t\":", "\"t\": ", 1).into_bytes(),
    );
    assert_eq!(checked(&files, &base).unwrap(), base);
    // 지우고 같은 글로 새 경로에
    let mut base = base;
    base.insert(
        "/pages/p_solo.jsonl".into(),
        format!("{HEAD}{{\"id\":\"b_s1\",\"t\":\"text\",\"c\":[\"혼자\"]}}\n"),
    );
    let mut files = files_of(&base);
    let text = files.remove("/pages/p_solo.jsonl").unwrap();
    files.insert("/pages/p_solo2.jsonl".into(), text);
    let docs = checked(&files, &base).unwrap();
    assert!(docs.contains_key("/pages/p_solo2.jsonl") && !docs.contains_key("/pages/p_solo.jsonl"));
}

#[test]
fn new_items_get_ids_and_documents_are_rewritten() {
    let base = valid();
    let mut files = files_of(&base);
    files.insert(
        "/pages/p_new.jsonl".into(),
        "{\"title\":\" 새 글 \",\"v\":1}\r\n{\"c\":[\"가\",\"\",\"나\",{\"page\":\"p_trip\"}], \"t\":\"text\"}\r\n{\"t\":\"table\",\"table\":\"t_new\",\"view\":\"table\",\"id\":null}"
            .into(),
    );
    files.insert(
        "/tables/t_new.jsonl".into(),
        "{\"cols\":[{\"name\":\"내용\",\"t\":\"content\",\"id\":\"c_1\",\"alias\":\"\"},{\"id\":\"c_2\",\"t\":\"check\",\"name\":\"상태\"}],\"v\":1}\n{\"c_2\":false,\"c_1\":[\"첫째\"]}\n{\"c_1\":[],\"c_2\":true}\n"
            .into(),
    );
    let docs = checked(&files, &base).unwrap();
    let ids = |text: &str| -> Vec<String> {
        text.lines()
            .skip(1)
            .map(|l| {
                let v: Value = serde_json::from_str(l).unwrap();
                v["id"].as_str().unwrap().to_string()
            })
            .collect()
    };
    let (p, t) = (&docs["/pages/p_new.jsonl"], &docs["/tables/t_new.jsonl"]);
    let (b, r) = (ids(p), ids(t));
    assert!(b[0] != b[1] && r[0] != r[1] && b[0].starts_with("b_") && r[0].starts_with("r_"));
    assert_eq!(
        *p,
        format!(
            "{{\"v\":1,\"title\":\"새 글\",\"icon\":null,\"parent\":null}}\n{{\"id\":\"{}\",\"t\":\"text\",\"c\":[\"가나\",{{\"page\":\"p_trip\"}}]}}\n{{\"id\":\"{}\",\"t\":\"table\",\"view\":\"table\",\"table\":\"t_new\"}}\n",
            b[0], b[1]
        )
    );
    assert_eq!(
        *t,
        format!(
            "{{\"v\":1,\"cols\":[{{\"id\":\"c_1\",\"t\":\"content\",\"name\":\"내용\"}},{{\"id\":\"c_2\",\"t\":\"check\",\"name\":\"상태\"}}]}}\n{{\"id\":\"{}\",\"c_1\":[\"첫째\"]}}\n{{\"id\":\"{}\",\"c_2\":true}}\n",
            r[0], r[1]
        )
    );
}

#[test]
fn special_files_are_rejected() {
    let case = |name: &str, want: &str, make: &dyn Fn(&Path)| {
        let t = Temp::new(name);
        fs::create_dir(t.0.join("pages")).unwrap();
        fs::write(t.0.join("pages/p_a.jsonl"), HEAD).unwrap();
        make(&t.0);
        let errors = check_dir(&t.0, None, &known()).unwrap().unwrap_err();
        assert!(
            errors.iter().all(|e| e.contains(want)),
            "{name}: {errors:?}"
        );
    };
    case("symlink", "심볼릭 링크", &|d| {
        std::os::unix::fs::symlink("/etc/passwd", d.join("pages/p_b.jsonl")).unwrap()
    });
    case("symlink-dir", "심볼릭 링크", &|d| {
        std::os::unix::fs::symlink("/etc", d.join("tables")).unwrap()
    });
    case("hardlink", "하드 링크", &|d| {
        fs::hard_link(d.join("pages/p_a.jsonl"), d.join("pages/p_b.jsonl")).unwrap()
    });
    case("fifo", "일반 파일이 아니에요", &|d| {
        let ok = Command::new("mkfifo")
            .arg(d.join("pages/p_b.jsonl"))
            .status();
        assert!(ok.unwrap().success());
    });
    case("socket", "일반 파일이 아니에요", &|d| {
        std::os::unix::net::UnixListener::bind(d.join("pages/p_b.jsonl")).unwrap();
    });
    case("dotdir", "허용하지 않는 폴더", &|d| {
        fs::create_dir(d.join(".claude")).unwrap();
        fs::write(d.join(".claude/settings.json"), "{}").unwrap();
    });
    case("otherdir", "허용하지 않는 폴더", &|d| {
        fs::create_dir(d.join("files")).unwrap();
    });
    case("deep", "허용하지 않는 폴더", &|d| {
        fs::create_dir_all(d.join("pages/pages")).unwrap();
    });
    case("claude", "허용하지 않는 파일", &|d| {
        fs::write(d.join("CLAUDE.md"), "a").unwrap()
    });
    case("ext", "허용하지 않는 파일", &|d| {
        fs::write(d.join("pages/run.sh"), "").unwrap()
    });
    case("big", "1MB", &|d| {
        fs::write(d.join("pages/p_b.jsonl"), vec![b'a'; 1024 * 1024 + 1]).unwrap()
    });
    case("many", "너무 많거나", &|d| {
        for i in 0..5000 {
            fs::write(d.join(format!("pages/p_{i}.jsonl")), HEAD).unwrap();
        }
    });
}

#[test]
fn many_deletions_are_stopped() {
    let base = Snapshot::new(
        None,
        (0..12)
            .map(|i| {
                (
                    paths::page(&format!("p_{i}")),
                    Some(format!("{i}").into_bytes()),
                )
            })
            .collect(),
    );
    let gone = |n: usize| -> Changes {
        base.docs
            .keys()
            .take(n)
            .map(|p| (p.clone(), None))
            .collect()
    };
    assert!(too_many_deletions(&base, &gone(10)).is_none());
    assert!(too_many_deletions(&base, &gone(11)).is_some());
    // 내용 그대로 다른 경로로 옮긴 것은 지운 것으로 세지 않는다
    let mut moved = gone(11);
    let first = base.docs.values().next().unwrap();
    moved.insert(paths::page("p_moved"), Some(first.text.clone()));
    assert!(too_many_deletions(&base, &moved).is_none());
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(["-c", "user.name=t", "-c", "user.email=t@t"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn repo_commits_and_reads() {
    let t = Temp::new("repo");
    let dir = t.0.join("docs");
    let repo = Repo::open(&dir).unwrap();
    assert_eq!(repo.head().unwrap(), None);
    assert_eq!(repo.snapshot().unwrap().tree(&[])["nodes"], json!([]));

    let mut docs = valid();
    docs.insert("/pages/p_new.jsonl".into(), HEAD.into());
    let first = repo
        .commit(None, &docs, Author::Manual, "처음")
        .unwrap()
        .unwrap();
    let s = repo.snapshot().unwrap();
    assert_eq!(s.commit.as_deref(), Some(first.as_str()));
    assert_eq!(s.to_docs(), docs);
    // 작업 폴더도 커밋과 같다
    let (on_disk, _) = scan(&dir, None).unwrap_or_default();
    assert_eq!(
        on_disk.keys().collect::<Vec<_>>(),
        files_of(&docs).keys().collect::<Vec<_>>()
    );

    // 같은 내용은 커밋하지 않고, 낡은 base 는 거절한다
    let same = repo.commit(Some(&first), &docs, Author::Manual, "x");
    assert_eq!(same.unwrap(), None);
    docs.remove("/pages/p_new.jsonl");
    assert!(matches!(
        repo.commit(None, &docs, Author::Manual, "x"),
        Err(Error::Stale)
    ));
    let second = repo
        .commit(Some(&first), &docs, Author::Manual, "지움")
        .unwrap()
        .unwrap();
    assert_ne!(first, second);
    assert!(!dir.join("pages/p_new.jsonl").exists());
    assert_eq!(
        git(&dir, &["log", "--format=%an/%cn/%s", "main"]),
        "manual/manual/지움\nmanual/manual/처음\n"
    );

    // 다시 열어도 그대로다
    let again = Repo::open(&dir).unwrap().snapshot().unwrap();
    assert_eq!(again.to_docs(), docs);

    // 형식이 깨진 페이지는 내용 없이 보인다
    fs::write(dir.join("pages/p_bad.jsonl"), "{").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "x"]);
    let s = repo.snapshot().unwrap();
    assert!(s.docs["/pages/p_bad.jsonl"].parsed.is_err());
    let nodes = s.tree(&[])["nodes"].clone();
    assert_eq!(
        (&nodes[0]["id"], &nodes[0]["broken"]),
        (&json!("p_bad"), &json!(true))
    );
    assert_eq!(s.view("p_bad").unwrap().page["blocks"], Value::Null);

    // 문서가 아닌 파일이 있으면 그것을 지우는 커밋을 하지 않는다
    for make in [
        &(|| fs::write(dir.join("글.md"), "# a\n").unwrap()) as &dyn Fn(),
        &|| std::os::unix::fs::symlink("/etc/passwd", dir.join("pages/p_l.jsonl")).unwrap(),
    ] {
        let clean = git(&dir, &["rev-parse", "HEAD"]);
        make();
        git(&dir, &["add", "-A"]);
        git(&dir, &["commit", "-qm", "x"]);
        let s = repo.snapshot().unwrap();
        assert_eq!(s.other.len(), 1);
        assert!(matches!(
            repo.commit(s.commit.as_deref(), &docs, Author::Manual, "x"),
            Err(Error::Foreign(_))
        ));
        git(&dir, &["reset", "-q", "--hard", clean.trim()]);
    }
}

fn snapshot() -> Snapshot {
    let tree = files_of(&valid())
        .into_iter()
        .map(|(p, b)| (p, Some(b)))
        .collect();
    Snapshot::new(None, tree)
}

#[test]
fn styled_text_is_stored_in_one_shape() {
    let base = valid();
    let mut files = files_of(&base);
    files.insert(
        "/pages/p_new.jsonl".into(),
        page(r#"{"t":"text","c":[{"code":true,"s":"a","b":false},{"s":"b","code":true},{"s":"c"},"d",{"s":"","b":true},{"b":true,"s":"e","code":true}]}
{"t":"code","c":[{"s":"x","b":true},"y"]}"#),
    );
    let docs = checked(&files, &base).unwrap();
    let blocks: Vec<Value> = docs["/pages/p_new.jsonl"]
        .lines()
        .skip(1)
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(
        blocks[0]["c"],
        json!([{"s": "ab", "code": true}, "cd", {"s": "e", "b": true, "code": true}])
    );
    assert_eq!(
        serde_json::to_string(&blocks[0]["c"][2]).unwrap(),
        r#"{"s":"e","b":true,"code":true}"#
    );
    assert_eq!(blocks[1]["c"], json!(["xy"]));
}

#[test]
fn search_finds_file_names() {
    let s = snapshot();
    let names = HashMap::from([("f1".to_string(), "자작나무 도면.png".to_string())]);
    let found: Vec<String> = s
        .search("견적서", &names)
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(found, ["p_work"]);
    assert!(s.search("자작나무", &Default::default()).is_empty());
    // 같은 시점의 문서라도 파일 이름 목록이 바뀌면 다시 펼친다
    assert_eq!(s.search("자작나무", &names).len(), 1);
    let renamed = HashMap::from([("f1".to_string(), "참나무.png".to_string())]);
    assert!(s.search("자작나무", &renamed).is_empty());
    assert_eq!(s.search("참나무", &renamed).len(), 1);
}

#[test]
fn matching_lists_every_page_without_limit() {
    let s = snapshot();
    let all = s.matching("제주", &Default::default());
    assert_eq!(all, ["p_trip", "p_work"]);
    assert!(s.matching("  ", &Default::default()).is_empty());
    let names = HashMap::from([("f1".to_string(), "자작나무 도면.png".to_string())]);
    assert_eq!(s.matching("도면", &names), ["p_work"]);
}

#[test]
fn snapshot_answers_the_screens() {
    let s = snapshot();
    let tree = s.tree(&[]);
    let titles = |v: &Value| -> Vec<String> {
        v.as_array()
            .unwrap()
            .iter()
            .map(|n| n["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(titles(&tree["nodes"]), ["제주 답사", "집"]);
    assert_eq!(
        titles(&tree["nodes"][1]["children"]),
        ["작업실 새로 꾸미기"]
    );
    // 맨 위는 정한 순서를 따르고 거기 없는 것은 뒤에 온다
    let ordered = s.tree(&["p_house".to_string(), "p_gone".to_string()]);
    assert_eq!(titles(&ordered["nodes"]), ["집", "제주 답사"]);
    assert_eq!(s.roots(), ["p_trip", "p_house"]);

    let v = s.view("p_work").unwrap();
    assert_eq!(
        v.page["path"][0],
        json!({"id": "p_house", "title": "집", "icon": "house"})
    );
    assert_eq!(v.page["blocks"][1]["on"], true);
    assert_eq!(v.page["blocks"][1]["rev"].as_str().unwrap().len(), 16);
    assert_eq!(v.page["tables"]["t_buy"]["rows"][2]["c_cost"], -90000);
    assert_eq!(v.page["pages"]["p_trip"]["title"], "제주 답사");
    assert_eq!(v.files.into_iter().collect::<Vec<_>>(), ["f1", "f2"]);
    assert_eq!(v.users.into_iter().collect::<Vec<_>>(), [1]);
    assert!(s.view("p_none").is_none());

    let found = |q: &str| -> Vec<String> {
        s.search(q, &Default::default())
            .iter()
            .map(|r| r["id"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(found("작업실"), ["p_work"]);
    // 제목에서 찾은 것이 먼저다
    assert_eq!(found("제주"), ["p_trip", "p_work"]);
    assert_eq!(found("상판"), ["p_work"]);
    assert_eq!(found("목재 창가"), ["p_work"]);
    let snippet = s.search("상판", &Default::default())[0]["snippet"].clone();
    let snippet = snippet.as_str().unwrap();
    assert!(snippet.starts_with("물푸레 상판 , 목재 "), "{snippet}");
    for none in ["f1", "b_w1", "2026-12", "없는낱말", "  "] {
        assert!(found(none).is_empty(), "{none}");
    }
    assert!(s.uses_file("f1") && s.uses_file("f2") && !s.uses_file("f3"));
}

#[test]
fn within_follows_the_page_tree() {
    let s = snapshot();
    assert!(s.within("p_house", "p_house"));
    assert!(s.within("p_house", "p_work"));
    assert!(!s.within("p_work", "p_house"));
    assert!(!s.within("p_house", "p_trip"));
    assert!(!s.within("p_house", "p_none"));

    // parent 만 적혀 있고 부모의 블럭이 가리키지 않으면 맨 위 페이지다
    let mut files = files_of(&valid());
    let house = String::from_utf8(files["/pages/p_house.jsonl"].clone()).unwrap();
    let kept: Vec<&str> = house
        .lines()
        .filter(|l| !l.contains("\"p_work\""))
        .collect();
    assert!(kept.len() < house.lines().count());
    files.insert(
        "/pages/p_house.jsonl".into(),
        format!("{}\n", kept.join("\n")).into_bytes(),
    );
    let loose = Snapshot::new(None, files.into_iter().map(|(p, b)| (p, Some(b))).collect());
    assert!(loose.roots().contains(&"p_work"));
    assert!(!loose.within("p_house", "p_work"));
}
