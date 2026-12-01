use std::collections::HashSet;
use std::fs;
use std::path::Path;

use donote_backend::convert::{self, Converted, compare::compare};
use donote_backend::docs::check::Known;
use donote_backend::docs::paths;
use donote_backend::docs::repo::Tree;
use serde_json::{Value, json};

const FIX: &str = "/집/수리.md";
const DAYS: &str = "/집/수리 일정.cal.json";
const TODO: &str = "/할 일.md";
const MEET: &str = "/모임.cal.json";

fn known() -> Known {
    Known {
        files: HashSet::from(["f1".to_string(), "f2".to_string()]),
        users: HashSet::new(),
    }
}

fn walk(dir: &Path, prefix: &str, out: &mut Tree) {
    for e in fs::read_dir(dir).unwrap() {
        let e = e.unwrap();
        let path = format!("{prefix}/{}", e.file_name().to_str().unwrap());
        if e.path().is_dir() {
            walk(&e.path(), &path, out);
        } else {
            out.insert(path, Some(fs::read(e.path()).unwrap()));
        }
    }
}

fn old() -> Tree {
    let mut out = Tree::new();
    walk(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/old"),
        "",
        &mut out,
    );
    out
}

fn run(tree: &Tree) -> Result<Converted, Vec<String>> {
    convert::convert(&convert::read(tree)?, &known())
}

fn lines(new: &Converted, path: &str) -> Vec<Value> {
    new.docs[path]
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// id 를 뺀 블럭
fn blocks(new: &Converted, page: &str) -> Vec<Value> {
    lines(new, &paths::page(page))
        .into_iter()
        .skip(1)
        .map(|mut b| {
            b.as_object_mut().unwrap().shift_remove("id");
            b
        })
        .collect()
}

fn find(new: &Converted, title: &str) -> String {
    let hit = new.docs.iter().find(|(_, t)| {
        let head: Value = serde_json::from_str(t.lines().next().unwrap()).unwrap();
        head["title"] == title
    });
    paths::split(hit.unwrap().0).unwrap().1.to_string()
}

#[test]
fn everything_is_moved() {
    let tree = old();
    let new = run(&tree).unwrap();
    let report = compare(&tree, &new);
    assert_eq!(report.problems, Vec::<String>::new());
    assert_eq!(report.counts.len(), 4);
    // 폴더, 글 둘, 따로 있는 일정 페이지와 표 둘
    assert_eq!(new.docs.len(), 6);

    let house = find(&new, "집");
    let fix = new.pages[FIX].clone();
    assert_eq!(blocks(&new, &house), [json!({"t": "page", "page": fix})]);
    assert_eq!(lines(&new, &paths::page(&fix))[0]["parent"], house);

    // 일정은 링크하던 글의 그 자리에 들어간다
    let table = new.tables[DAYS].clone();
    assert_eq!(
        blocks(&new, &fix),
        [
            json!({"t": "text", "c": ["날짜는 수리 일정에 있다."]}),
            json!({"t": "table", "view": "table", "table": table}),
            json!({"t": "heading", "level": 1, "c": ["첫째 날"]}),
            json!({"t": "heading", "level": 2, "c": ["벽"]}),
            json!({"t": "number", "c": ["벽지 떼기"]}),
            json!({"t": "number", "c": ["퍼티 바르기 (이틀)"]}),
            json!({"t": "bullet", "c": ["장갑과 ", {"file": "f2"}, " 챙기기"]}),
            json!({"t": "bullet", "c": ["3. 은 하지 않는다"]}),
            json!({"t": "text", "c": ["비가 오면 하루 미룬다"]}),
            json!({"t": "heading", "level": 3, "c": ["남은 것"]}),
            json!({"t": "text", "c": ["나눠 적은 두 줄은 한 문단이다"]}),
            json!({"t": "text", "c": ["첫 줄\n둘째 줄"]}),
        ]
    );
    assert_eq!(
        blocks(&new, &new.pages[TODO]),
        [
            json!({"t": "check", "on": true, "c": ["관리비 내기"]}),
            json!({"t": "check", "on": false, "c": ["화분 옮기기"]}),
            json!({"t": "heading", "level": 1, "c": ["메모"]}),
            json!({"t": "text", "c": ["급한 것부터 한다. 자세한 것은 ", {"page": fix}, "와 https://example.com/a 를 본다."]}),
            json!({"t": "file", "file": "f1", "as": "file"}),
        ]
    );

    let t = lines(&new, &paths::table(&table));
    let names: Vec<&str> = t[0]["cols"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["alias"].as_str().or(c["name"].as_str()).unwrap())
        .collect();
    assert_eq!(
        names,
        ["상태", "일시", "끝", "진행", "내용", "장소", "메모"]
    );
    assert_eq!(
        t[2],
        json!({"id": "r_a2", "c_done": true, "c_start": "2026-03-03T10:00", "c_end": "2026-03-03T12:00", "c_title": ["전기 기사"], "c_memo": ["전화 먼저\n차 자리 비우기"]})
    );
    assert_eq!(t[3]["c_status"], "k_3");

    // 아무도 링크하지 않은 일정은 제 페이지를 갖고, 쓰지 않은 열은 만들지 않는다
    let meet = new.tables[MEET].clone();
    assert_eq!(
        blocks(&new, &new.pages[MEET]),
        [json!({"t": "table", "view": "table", "table": meet})]
    );
    let cols = lines(&new, &paths::table(&meet))[0]["cols"].clone();
    assert_eq!(cols.as_array().unwrap().len(), 3);

    // 언제 바꿔도 같은 결과다
    assert_eq!(run(&tree).unwrap().docs, new.docs);
}

#[test]
fn a_page_of_its_own_when_linked_twice() {
    let mut tree = old();
    let todo = String::from_utf8(tree[TODO].clone().unwrap()).unwrap();
    let todo = format!("{todo}\n[수리 일정](</집/수리 일정.cal.json>)\n");
    tree.insert(TODO.into(), Some(todo.into_bytes()));
    let new = run(&tree).unwrap();
    assert!(compare(&tree, &new).problems.is_empty());
    let days = new.pages[DAYS].clone();
    assert_ne!(days, new.pages[FIX]);
    assert_eq!(
        blocks(&new, &new.pages[FIX])[0],
        json!({"t": "text", "c": ["날짜는 ", {"page": days}, "에 있다."]})
    );
    // 폴더 안의 순서는 이름순이다
    assert_eq!(
        blocks(&new, &find(&new, "집")),
        [
            json!({"t": "page", "page": days}),
            json!({"t": "page", "page": new.pages[FIX]}),
        ]
    );
}

/// 바꾼 쪽에서 무엇이든 빠지거나 달라지면 알아챈다
#[test]
fn differences_are_noticed() {
    let tree = old();
    let edits: [(&str, &str, &str); 11] = [
        (FIX, "퍼티 바르기 (이틀)", "퍼티 바르기"),
        (FIX, "\"level\":2", "\"level\":1"),
        (FIX, "\"t\":\"bullet\"", "\"t\":\"text\""),
        (FIX, "{\"file\":\"f2\"}", "\"\""),
        (FIX, "첫 줄\\n둘째 줄", "첫 줄 둘째 줄"),
        (FIX, "\"title\":\"집 수리\"", "\"title\":\"수리\""),
        (TODO, "\"on\":true", "\"on\":false"),
        (TODO, "https://example.com/a", "https://example.com/b"),
        (DAYS, "2026-03-03T12:00", "2026-03-03T13:00"),
        (DAYS, "\"c_place\":[\"거실\"]", "\"c_place\":[]"),
        (DAYS, "\"c_done\":true", "\"c_done\":false"),
    ];
    for (path, from, to) in edits {
        let mut new = run(&tree).unwrap();
        let at = match new.tables.get(path) {
            Some(t) => paths::table(t),
            None => paths::page(&new.pages[path]),
        };
        let text = &new.docs[&at];
        assert!(text.contains(from), "{from}");
        let text = text.replacen(from, to, 1);
        new.docs.insert(at, text);
        assert!(!compare(&tree, &new).problems.is_empty(), "{from}");
    }
    // 블럭 하나, 행 하나가 통째로 빠진 것
    for (path, word) in [(FIX, "둘째 줄"), (TODO, "관리비"), (DAYS, "청소")] {
        let mut new = run(&tree).unwrap();
        let at = match new.tables.get(path) {
            Some(t) => paths::table(t),
            None => paths::page(&new.pages[path]),
        };
        let text: String = new.docs[&at]
            .lines()
            .filter(|l| !l.contains(word))
            .map(|l| format!("{l}\n"))
            .collect();
        new.docs.insert(at, text);
        assert!(!compare(&tree, &new).problems.is_empty(), "{word}");
    }
    let mut new = run(&tree).unwrap();
    new.pages.remove(TODO);
    assert_eq!(compare(&tree, &new).problems.len(), 1);
}

/// 옮길 자리가 없는 것은 버리지 않고 거부한다
#[test]
fn unknown_shapes_are_refused() {
    let cases: [(&str, &str); 24] = [
        ("", "첫 줄"),
        ("글\n", "첫 줄"),
        ("# a\n\n| 가 | 나 |\n|---|---|\n| 1 | 2 |\n", "마크다운 표"),
        ("# a\n\n```\ncode\n```\n", "코드 블록"),
        ("# a\n\n    code\n", "코드 블록"),
        ("# a\n\n글 `code`\n", "코드 글자"),
        ("# a\n\n**굵게**\n", "굵게나 기울임"),
        ("# a\n\n*기울임*\n", "굵게나 기울임"),
        ("# a\n\n---\n", "가로줄"),
        ("# a\n\n<div>x</div>\n", "HTML"),
        ("# a\n\n글 <b>x</b>\n", "HTML"),
        ("# a\n\n- 가\n  - 나\n", "안에 든 목록"),
        ("# a\n\n> - 가\n", "안에 든 목록"),
        ("# a\n\n- 가\n\n  나\n", "문단이 여럿"),
        ("# a\n\n- > 가\n", "목록 안의 인용"),
        ("# a\n\n> ## 가\n", "인용이나 목록 안의 제목"),
        ("# a\n\n3. 가\n", "1 부터 시작하지 않는"),
        ("# a\n\n1. [ ] 가\n", "번호 목록의 할 일"),
        ("# a\n\n# 둘\n", "이 단계의 제목"),
        ("# a\n\n##### 다섯\n", "이 단계의 제목"),
        (
            "# a\n\n[레시피](https://example.com)\n",
            "글자가 다른 바깥 링크",
        ),
        ("# a\n\n[x](javascript:alert(1))\n", "알 수 없는 링크"),
        ("# a\n\n![](https://example.com/a.png)\n", "바깥 그림"),
        ("# a\n\n- [ ] 가\\\n  나\n", "줄바꿈"),
    ];
    for (text, want) in cases {
        let tree = Tree::from([("/a.md".to_string(), Some(text.as_bytes().to_vec()))]);
        let errors = run(&tree).err().unwrap_or_default();
        assert!(
            errors.iter().any(|e| e.contains(want)),
            "{text:?} {want} {errors:?}"
        );
    }
    for (path, text, want) in [
        ("/a.table.json", "{}", "바꿀 수 있는 문서가"),
        ("/a.txt", "a", "바꿀 수 있는 문서가"),
        ("/a.md", "# a\n[나](/나.md)\n", "없는 문서"),
        ("/a.md", "# a\n[나](file:nope)\n", "없는 파일"),
        ("/a.cal.json", "{", "JSON"),
        ("/a.cal.json", r#"{"events": []}"#, "title"),
        ("/a.cal.json", r#"{"title": "a"}"#, "events"),
        (
            "/a.cal.json",
            r#"{"title": "a", "events": [{"id": "e_1", "title": "b"}]}"#,
            "start",
        ),
        (
            "/a.cal.json",
            r#"{"title": "a", "events": [{"id": "e_1", "title": "b", "start": "내일"}]}"#,
            "실제 날짜",
        ),
        (
            "/a.cal.json",
            r#"{"title": "a", "events": [{"id": "e_1", "title": "b", "start": "2026-01-01", "x": 1}]}"#,
            "정의에 없는 키",
        ),
    ] {
        let tree = Tree::from([(path.to_string(), Some(text.as_bytes().to_vec()))]);
        let errors = run(&tree).err().unwrap_or_default();
        assert!(errors.iter().any(|e| e.contains(want)), "{text} {errors:?}");
    }
    let tree = Tree::from([("/a.md".to_string(), None)]);
    assert!(run(&tree).is_err());
}
