use donote_backend::docs::edit::{Refused, attach, cell, checkbox, file_link};
use donote_backend::docs::parse;
use donote_backend::docs::paths::Kind;
use donote_backend::docs::{Body, markdown};
use donote_backend::files::{clean_name, disposition, sniff};
use serde_json::{Value, json};

const TASKS: &str = "# 할 일

- [ ] 하나
- [x] 둘 [ ] 글자
  - [ ] 안쪽
    이어진 줄 - [ ] 글자
- 그냥 줄
1. [X] 번호

> - [ ] 인용 안

```
- [ ] 코드
```

- - [ ] 겹친 목록
    - [ ] 들여쓴 줄

    - [ ] 코드가 아닌 들여쓰기

[ ] 목록이 아님
";

#[test]
fn only_the_task_line_changes() {
    let lines: Vec<&str> = TASKS.lines().collect();
    for (line, checked, want) in [
        (3, true, "- [x] 하나"),
        (4, false, "- [ ] 둘 [ ] 글자"),
        (5, true, "  - [x] 안쪽"),
        (8, false, "1. [ ] 번호"),
        (10, true, "> - [x] 인용 안"),
        (16, true, "- - [x] 겹친 목록"),
        (17, true, "    - [x] 들여쓴 줄"),
        (19, true, "    - [x] 코드가 아닌 들여쓰기"),
    ] {
        let out = checkbox(TASKS, line, checked).unwrap_or_else(|| panic!("{line}"));
        let mut expected = lines.clone();
        expected[line - 1] = want;
        assert_eq!(out, expected.join("\n") + "\n", "{line}");
    }
    for line in [0, 1, 2, 6, 7, 11, 13, 21, 22, 99] {
        assert_eq!(checkbox(TASKS, line, true), None, "{line}");
    }
    // 화면의 파서처럼 홀로 쓴 CR 도 줄바꿈이다
    let cr = checkbox("# a\n\n글\r- [ ] 둘\n", 4, true);
    assert_eq!(cr.as_deref(), Some("# a\n\n글\r- [x] 둘\n"));
}

fn data(kind: Kind, text: &str) -> Value {
    match parse(kind, text).unwrap().body {
        Body::Data(v) => v,
        Body::Markdown(_) => panic!(),
    }
}

#[test]
fn only_value_fields_change() {
    let table = data(
        Kind::Table,
        r#"{"title": "a", "columns": [
            {"key": "name", "label": "a", "type": "text"}, {"key": "n", "label": "a", "type": "number"},
            {"key": "d", "label": "a", "type": "date"}, {"key": "u", "label": "a", "type": "url"},
            {"key": "p", "label": "a", "type": "doc"}, {"key": "c", "label": "a", "type": "check"},
            {"key": "s", "label": "a", "type": "select", "options": ["가", "나"]},
            {"key": "m", "label": "a", "type": "multi", "options": ["가", "나"]},
            {"key": "f", "label": "a", "type": "file"}],
            "rows": [{"id": "r_1", "name": "행", "s": "가"}, {"id": "r_2"}]}"#,
    );
    let set = |id: &str, key: &str, v: Value| cell(Kind::Table, &table, id, key, &v);
    for (key, v) in [
        ("c", json!(true)),
        ("c", json!(false)),
        ("s", json!("나")),
        ("m", json!(["나", "가"])),
        ("f", json!(["file:a"])),
    ] {
        let out: Value = serde_json::from_str(&set("r_2", key, v.clone()).unwrap()).unwrap();
        assert_eq!(out["rows"][1][key], v);
        assert_eq!(out["rows"][0], table["rows"][0]);
    }
    for v in [json!(null), json!(""), json!([])] {
        let out: Value = serde_json::from_str(&set("r_1", "s", v).unwrap()).unwrap();
        assert_eq!(out["rows"][0], json!({ "id": "r_1", "name": "행" }));
    }
    for (key, v) in [
        ("name", json!("a")),
        ("n", json!(1)),
        ("d", json!("2026-12-01")),
        ("u", json!("https://a.b")),
        ("p", json!("/a.md")),
        ("id", json!("r_9")),
        ("name", json!(null)),
        ("없음", json!(1)),
    ] {
        assert_eq!(set("r_1", key, v), Err(Refused::Field), "{key}");
    }
    for (key, v) in [
        ("c", json!("true")),
        ("c", json!(1)),
        ("s", json!("다")),
        ("s", json!(["가"])),
        ("m", json!("가")),
        ("m", json!(["가", "가"])),
        ("m", json!(["다"])),
        ("f", json!(["a"])),
        ("f", json!(["file:a", "file:a"])),
        ("f", json!(["/a.md"])),
    ] {
        assert_eq!(set("r_1", key, v), Err(Refused::Value), "{key}");
    }
    assert_eq!(set("r_9", "c", json!(true)), Err(Refused::Item));

    let cal = data(
        Kind::Cal,
        r#"{"title": "a", "events": [{"id": "e_1", "title": "a", "start": "2026-12-01", "status": "예정"}]}"#,
    );
    let set = |key: &str, v: Value| cell(Kind::Cal, &cal, "e_1", key, &v);
    assert!(set("done", json!(true)).is_ok());
    assert!(set("status", json!("취소")).is_ok());
    let out: Value = serde_json::from_str(&set("status", json!(null)).unwrap()).unwrap();
    assert_eq!(out["events"][0].get("status"), None);
    for key in ["title", "start", "end", "place", "memo", "id"] {
        assert_eq!(set(key, json!(null)), Err(Refused::Field), "{key}");
    }
    assert_eq!(set("done", json!("x")), Err(Refused::Value));
    assert_eq!(set("status", json!("보류")), Err(Refused::Value));
    assert_eq!(
        cell(Kind::Cal, &cal, "e_2", "done", &json!(true)),
        Err(Refused::Item)
    );
}

#[test]
fn files_go_between_blocks() {
    let text = "# 제목\n\n첫 문단\n이어진 줄\n\n- 하나\n\n  이어진 문단\n- 둘\n\n\n끝\n";
    let links = vec!["![a](file:a)".to_string(), "[b](file:b)".to_string()];
    let put = |line| attach(text, line, &links);
    let both = "![a](file:a)\n\n[b](file:b)";
    assert_eq!(
        put(Some(1)).unwrap(),
        format!("# 제목\n\n{both}\n\n{}", &text["# 제목\n\n".len()..])
    );
    assert_eq!(
        put(Some(4)).unwrap(),
        text.replace("줄\n\n- 하나", &format!("줄\n\n{both}\n\n- 하나"))
    );
    assert_eq!(
        put(Some(9)).unwrap(),
        text.replace("둘\n\n\n끝", &format!("둘\n\n{both}\n\n끝"))
    );
    for end in [None, Some(12)] {
        assert_eq!(put(end).unwrap(), format!("{text}\n{both}\n"));
    }
    // 블록 가운데, 제목 앞, 문서 밖
    for line in [0, 3, 6, 7, 8, 13] {
        assert_eq!(put(Some(line)), None, "{line}");
    }
    // 닫히지 않은 코드 안이라 글자로만 보일 자리
    assert_eq!(attach("# a\n\n```\n코드\n", None, &links), None);
    assert_eq!(attach("# a\n\n```\n코드\n```\n", Some(3), &links), None);
    assert!(attach("# a\n\n```\n코드\n```\n", None, &links).is_some());
    assert_eq!(attach("# a\n\n<!-- 주석\n", None, &links), None);
    // 빈 목록이면 바꾸지 않는다
    assert_eq!(attach(text, None, &[]), None);
}

#[test]
fn file_names_stay_text() {
    for name in [
        "a].png",
        "](https://evil.example) [x",
        "<script>.pdf",
        "a*b_c`d`~e~.png",
        "&lt;.png",
        "![a](file:x)",
        "끝\\",
        "https://example.com",
    ] {
        for image in [true, false] {
            let text = format!("# a\n\n{}\n", file_link("abc", name, image));
            let links = markdown::links(&text);
            assert_eq!(links.len(), 1, "{name}");
            assert_eq!(links[0].raw, "file:abc");
            assert!(markdown::plain(&text).contains(name), "{name}");
        }
    }
    assert_eq!(clean_name("C:\\사진\\a.png"), "a.png");
    assert_eq!(clean_name("../../etc/passwd"), "passwd");
    assert_eq!(clean_name("a\u{202e}gnp.exe\n"), "agnp.exe");
    assert_eq!(clean_name("%22a%22.txt"), "\"a\".txt");
    assert_eq!(clean_name("\u{1100}\u{1161}.pdf"), "가.pdf");
    assert_eq!(clean_name(" / "), "파일");
    let long = clean_name(&format!("{}.pdf", "가".repeat(400)));
    assert!(long.chars().count() == 150 && long.ends_with(".pdf"));
    assert_eq!(
        disposition("영 \"a\".pdf", "application/pdf"),
        "inline; filename*=UTF-8''%EC%98%81%20%22a%22.pdf"
    );
}

#[test]
fn kinds_come_from_the_content() {
    for (bytes, want) in [
        (&b"\xff\xd8\xff\xe0abc"[..], "image/jpeg"),
        (b"\x89PNG\r\n\x1a\nabc", "image/png"),
        (b"GIF89a..", "image/gif"),
        (b"RIFF\0\0\0\0WEBPVP8 ", "image/webp"),
        (b"%PDF-1.7", "application/pdf"),
        (b"RIFF\0\0\0\0WAVE", "application/octet-stream"),
        (
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
            "application/octet-stream",
        ),
        (b"<!doctype html>", "application/octet-stream"),
        (b"", "application/octet-stream"),
    ] {
        assert_eq!(sniff(bytes), want);
    }
}
