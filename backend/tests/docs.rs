use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use donote_backend::docs::check::{Docs, Files, check, too_many_deletions};
use donote_backend::docs::repo::{Author, Error, Repo};
use donote_backend::docs::scan::{check_dir, scan};

const TABLE: &str = "/살림/가전.table.json";
const CAL: &str = "/생일/12월 일정.cal.json";
const MD: &str = "/생일/계획.md";

fn has_file(id: &str) -> bool {
    id == "f1" || id == "f2"
}

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/examples")
}

fn examples() -> Files {
    let (files, errors) = scan(&examples_dir()).unwrap();
    assert!(errors.is_empty(), "{errors:?}");
    files
}

fn valid() -> Docs {
    check(&examples(), None, &has_file).unwrap()
}

fn files_of(docs: &Docs) -> Files {
    docs.iter()
        .map(|(p, t)| (p.clone(), t.clone().into_bytes()))
        .collect()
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
    assert_eq!(docs.len(), 5);
    assert_eq!(files_of(&docs), examples(), "예시는 저장 모양 그대로다");
    let again = check(&files_of(&docs), Some(&docs), &has_file).unwrap();
    assert_eq!(again, docs);
}

/// 올바른 예시에서 한 군데만 바꾼 것. 기대한 이유 하나로만 거부돼야 한다
enum Bad<'a> {
    /// 있는 문서의 글자를 바꾼다
    Replace(&'a str, &'a str, &'a str),
    /// 새 파일
    Add(&'a str, &'a [u8]),
    Remove(&'a str),
}
use Bad::{Add, Remove, Replace};

#[test]
fn bad_documents_are_rejected() {
    let big = format!("# 큼\n{}", "가".repeat(400_000));
    let big_json = format!(
        r#"{{"title": "a", "events": [{{"title": "{}", "start": "2026-12-01"}}]}}"#,
        "a".repeat(1_100_000)
    );
    let long_name = format!("/{}.md", "가".repeat(100));
    let md = |s: &'static str| Add("/새.md", s.as_bytes());
    let cases: Vec<(Bad, &str)> = vec![
        // 파일 이름과 위치
        (Add("/메모.txt", b"a"), "허용하지 않는 파일"),
        (Add("/자료.json", b"{}"), "허용하지 않는 파일"),
        (Add("/그림.svg", b"<svg/>"), "허용하지 않는 파일"),
        (Add("/대문자.MD", b"# a\n"), "허용하지 않는 파일"),
        (Add("/확장자없음", b"# a\n"), "허용하지 않는 파일"),
        (Add("/.숨김.md", b"# a\n"), "점(.)으로 시작"),
        (Add("/.claude/a.md", b"# a\n"), "점(.)으로 시작"),
        (Add("/.git/a.md", b"# a\n"), "점(.)으로 시작"),
        (Add("/.md", b"# a\n"), "점(.)으로 시작"),
        (Add("/CLAUDE.md", b"# a\n"), "이 이름은 쓸 수 없어요"),
        (Add("/생일/claude.MD", b"# a\n"), "이 이름은 쓸 수 없어요"),
        (Add("/Claude.Local.md", b"# a\n"), "이 이름은 쓸 수 없어요"),
        (Add("/agents.md", b"# a\n"), "이 이름은 쓸 수 없어요"),
        (Add("/CLAUDE.md/a.md", b"# a\n"), "이 이름은 쓸 수 없어요"),
        (Add("/../밖.md", b"# a\n"), "저장소 밖"),
        (Add("/생일/../../밖.md", b"# a\n"), "저장소 밖"),
        (Add("상대.md", b"# a\n"), "저장소 기준 경로"),
        (Add("//빈.md", b"# a\n"), "빈 이름"),
        (Add("/줄\n바꿈.md", b"# a\n"), "제어 문자"),
        (Add("/역\\슬래시.md", b"# a\n"), "제어 문자나 역슬래시"),
        (Add(&long_name, b"# a\n"), "이름이 너무 길어요"),
        (Add("/1/2/3/4/5/6/깊음.md", b"# a\n"), "너무 깊어요"),
        // NFD 로 적은 "생일/계획.md"
        (
            Add(
                "/\u{1109}\u{1162}\u{11bc}\u{110b}\u{1175}\u{11af}/계획.md",
                b"# a\n",
            ),
            "이름이 같은 파일",
        ),
        (Add("/할 일.md/안.md", b"# a\n"), "같은 이름의 폴더"),
        (Add("/큼.md", big.as_bytes()), "1MB"),
        (Add("/큼.cal.json", big_json.as_bytes()), "1MB"),
        (Add("/깨짐.md", b"# \xff\xfe\n"), "UTF-8"),
        // 마크다운
        (md(""), "첫 줄"),
        (md("제목 없음\n"), "첫 줄"),
        (md("\n# 둘째 줄 제목\n"), "첫 줄"),
        (md("## 작은 제목\n"), "첫 줄"),
        (md("#붙은 제목\n"), "첫 줄"),
        (md("# \n본문\n"), "첫 줄"),
        (md("# ![](file:f1)\n"), "첫 줄"),
        (md("---\ntitle: a\n---\n# a\n"), "첫 줄"),
        (md("# a\n[없음](/없음.md)\n"), "없는 문서"),
        (md("# a\n[대소문자](/살림/가전.TABLE.json)\n"), "없는 문서"),
        (md("# a\n[폴더](/살림)\n"), "없는 문서"),
        (md("# a\n[밖](/../etc/passwd)\n"), "없는 문서"),
        (md("# a\n[참조][x]\n\n[x]: /없음.md\n"), "없는 문서"),
        (md("# a\n[상대](계획.md)\n"), "쓸 수 없는 링크"),
        (md("# a\n[상대](./생일/계획.md)\n"), "쓸 수 없는 링크"),
        (
            md("# a\n[스크립트](javascript:alert(1))\n"),
            "쓸 수 없는 링크",
        ),
        (md("# a\n[자료](data:text/html,hi)\n"), "쓸 수 없는 링크"),
        (
            md("# a\n[다른 서버](//example.com/a.md)\n"),
            "쓸 수 없는 링크",
        ),
        (
            md("# a\n![자료](data:image/png;base64,AA)\n"),
            "쓸 수 없는 링크",
        ),
        (md("# a\n[없는 파일](file:nope)\n"), "없는 파일"),
        (md("# a\n![없는 그림](file:nope)\n"), "없는 파일"),
        (md("# a\n![문서](/생일/계획.md)\n"), "이미지 자리"),
        (Remove("/살림/메모/식기세척기.md"), "없는 문서"),
        (Remove(CAL), "없는 문서"),
        // 표
        (
            Replace(TABLE, "\"rows\": [", "\"rows\": [,"),
            "JSON 문법 오류",
        ),
        (
            Replace(
                TABLE,
                "\"title\": \"가전\"",
                "\"title\": \"가전\", \"title\": \"둘\"",
            ),
            "두 번 나와요",
        ),
        (
            Replace(
                TABLE,
                "\"price\": 890000",
                "\"price\": 890000, \"price\": 1",
            ),
            "두 번 나와요",
        ),
        (Add("/새.table.json", b"[]"), "객체"),
        (
            Add("/새.table.json", br#"{"title": "a", "rows": []}"#),
            "열이 하나 이상",
        ),
        (
            Add(
                "/새.table.json",
                br#"{"title": "a", "columns": [{"key": "a", "label": "a", "type": "text"}]}"#,
            ),
            "rows 가 필요해요",
        ),
        (
            Replace(TABLE, "\"title\": \"가전\"", "\"title\": \"\""),
            "title",
        ),
        (
            Replace(
                TABLE,
                "\"title\": \"가전\"",
                "\"title\": \"가전\", \"owner\": \"a\"",
            ),
            "정의에 없는 키 owner",
        ),
        (
            Replace(TABLE, "\"unit\": \"원\"", "\"width\": 3"),
            "정의에 없는 키 width",
        ),
        (
            Replace(
                TABLE,
                "\"kind\": \"table\"",
                "\"kind\": \"table\", \"sort\": \"a\"",
            ),
            "정의에 없는 키 sort",
        ),
        (
            Replace(TABLE, "\"price\": 650000", "\"cost\": 650000"),
            "정의에 없는 키 cost",
        ),
        (
            Replace(TABLE, "\"key\": \"name\"", "\"key\": \"id\""),
            "id 는 쓸 수 없어요",
        ),
        (
            Replace(TABLE, "\"key\": \"name\"", "\"key\": \"__proto__\""),
            "key 는",
        ),
        (
            Replace(TABLE, "\"key\": \"price\"", "\"key\": \"name\""),
            "key name 가 두 번",
        ),
        (
            Replace(TABLE, "\"label\": \"가격\"", "\"label\": \"\""),
            "label",
        ),
        (
            Replace(TABLE, "\"type\": \"number\"", "\"type\": \"formula\""),
            "type 은",
        ),
        (
            Replace(
                TABLE,
                "\"type\": \"check\"",
                "\"type\": \"check\", \"unit\": \"개\"",
            ),
            "unit 은 number",
        ),
        (
            Replace(
                TABLE,
                "\"type\": \"check\"",
                "\"type\": \"check\", \"options\": [\"a\"]",
            ),
            "options 는 select",
        ),
        (
            Replace(
                TABLE,
                ", \"options\": [\"알아보는 중\", \"주문\", \"완료\"]",
                "",
            ),
            "options 가 필요",
        ),
        (
            Replace(
                TABLE,
                "\"알아보는 중\", \"주문\", \"완료\"]",
                "\"알아보는 중\", \"주문\", \"완료\", \"완료\"]",
            ),
            "선택지 완료 가 두 번",
        ),
        (
            Replace(TABLE, "\"kind\": \"calendar\"", "\"kind\": \"board\""),
            "kind 는",
        ),
        (
            Replace(TABLE, "\"date\": \"buy_on\"", "\"date\": \"price\""),
            "date 열",
        ),
        (
            Replace(TABLE, "\"name\": \"로봇청소기\"", "\"name\": 3"),
            "글자여야",
        ),
        (
            Replace(TABLE, "\"price\": 650000", "\"price\": \"650000\""),
            "따옴표 없는 수",
        ),
        (
            Replace(TABLE, "\"price\": 650000", "\"price\": 90071992547409931"),
            "정밀도",
        ),
        (
            Replace(TABLE, "\"price\": 650000", "\"price\": 1e999"),
            "JSON 문법 오류",
        ),
        (
            Replace(TABLE, "\"status\": \"주문\"", "\"status\": \"배송\""),
            "선택지에 없어요",
        ),
        (
            Replace(TABLE, "\"status\": \"주문\"", "\"status\": [\"주문\"]"),
            "선택지 글자 하나",
        ),
        (
            Replace(TABLE, "[\"거실\", \"침실\"]", "[\"거실\", \"옥상\"]"),
            "선택지에 없어요",
        ),
        (
            Replace(TABLE, "[\"거실\", \"침실\"]", "[\"거실\", \"거실\"]"),
            "같은 선택지",
        ),
        (Replace(TABLE, "[\"거실\", \"침실\"]", "\"거실\""), "목록"),
        (
            Replace(TABLE, "\"2026-12-01\"", "\"2026-02-30\""),
            "실제 날짜",
        ),
        (
            Replace(TABLE, "\"2026-12-01\"", "\"2026-12-1\""),
            "실제 날짜",
        ),
        (
            Replace(TABLE, "\"2026-12-01\"", "\"2026/12/01\""),
            "실제 날짜",
        ),
        (Replace(TABLE, "T15:30", "T25:00"), "실제 날짜"),
        (Replace(TABLE, "T15:30", "T15:30:00"), "실제 날짜"),
        (Replace(TABLE, "T15:30", "T15:30+09:00"), "실제 날짜"),
        (Replace(TABLE, "T15:30", " 15:30"), "실제 날짜"),
        (
            Replace(TABLE, "\"done\": false", "\"done\": \"false\""),
            "true 또는 false",
        ),
        (
            Replace(
                TABLE,
                "https://example.com/dishwasher",
                "javascript:alert(1)",
            ),
            "http://",
        ),
        (
            Replace(TABLE, "https://example.com/dishwasher", "example.com"),
            "http://",
        ),
        (Replace(TABLE, "[\"file:f1\"]", "\"file:f1\""), "목록"),
        (Replace(TABLE, "[\"file:f1\"]", "[\"f1\"]"), "목록"),
        (
            Replace(TABLE, "[\"file:f1\"]", "[\"file:nope\"]"),
            "없는 파일",
        ),
        (
            Replace(TABLE, "\"/살림/메모/식기세척기.md\"", "\"식기세척기.md\""),
            "마크다운 문서 경로",
        ),
        (
            Replace(TABLE, "\"/살림/메모/식기세척기.md\"", "\"/살림/없음.md\""),
            "없는 문서",
        ),
        (
            Replace(
                TABLE,
                "\"/살림/메모/식기세척기.md\"",
                "\"/생일/12월 일정.cal.json\"",
            ),
            "마크다운 문서만",
        ),
        (
            Replace(TABLE, "\"id\": \"r_8fw2c\"", "\"id\": \"r_3kq9a\""),
            "id r_3kq9a 가 두 번",
        ),
        (
            Replace(TABLE, "\"id\": \"r_8fw2c\"", "\"id\": \"e_8fw2c\""),
            "id 모양",
        ),
        (
            Replace(TABLE, "\"id\": \"r_8fw2c\"", "\"id\": 7"),
            "id 모양",
        ),
        // 일정
        (
            Replace(CAL, "\"events\": [", "\"events\": {"),
            "JSON 문법 오류",
        ),
        (
            Replace(
                CAL,
                "\"title\": \"12월 일정\"",
                "\"title\": \"12월 일정\", \"items\": []",
            ),
            "정의에 없는 키 items",
        ),
        (
            Add("/새.cal.json", br#"{"title": "a"}"#),
            "events 목록이 필요",
        ),
        (
            Replace(CAL, "\"place\": \"강릉\"", "\"location\": \"강릉\""),
            "정의에 없는 키 location",
        ),
        (
            Replace(CAL, "\"place\": \"강릉\"", "\"repeat\": \"weekly\""),
            "정의에 없는 키 repeat",
        ),
        (
            Replace(CAL, "\"title\": \"영화\"", "\"title\": \"\""),
            "title 이(가) 필요",
        ),
        (
            Replace(CAL, "\"start\": \"2026-12-02\", ", ""),
            "start 이(가) 필요",
        ),
        (
            Replace(
                CAL,
                "\"start\": \"2026-12-02\"",
                "\"start\": \"2026-13-02\"",
            ),
            "실제 날짜",
        ),
        (
            Replace(CAL, "2026-12-04T13:00", "2026-12-04T13:00Z"),
            "실제 날짜",
        ),
        (
            Replace(CAL, "\"end\": \"2026-12-22\"", "\"end\": \"2026-12-18\""),
            "빨라요",
        ),
        (
            Replace(CAL, "2026-12-04T14:20", "2026-12-04T12:59"),
            "빨라요",
        ),
        (
            Replace(
                CAL,
                "\"end\": \"2026-12-22\"",
                "\"end\": \"2026-12-22T10:00\"",
            ),
            "둘 다",
        ),
        (
            Replace(CAL, "\"status\": \"취소\"", "\"status\": \"보류\""),
            "예정, 완료, 취소",
        ),
        (
            Replace(CAL, "\"done\": false", "\"done\": 0"),
            "true 또는 false",
        ),
        (
            Replace(CAL, "\"id\": \"e_12pq8\"", "\"id\": \"e_81xz4\""),
            "id e_81xz4 가 두 번",
        ),
        (
            Replace(CAL, "\"id\": \"e_12pq8\"", "\"id\": \"r_12pq8\""),
            "id 모양",
        ),
    ];
    for (i, (bad, want)) in cases.iter().enumerate() {
        let mut files = examples();
        match bad {
            Add(path, body) => {
                files.insert(path.to_string(), body.to_vec());
            }
            Remove(path) => {
                files.remove(*path).unwrap();
            }
            Replace(path, from, to) => {
                let text = String::from_utf8(files[*path].clone()).unwrap();
                assert!(text.contains(from), "{i}: 바꿀 글자가 없다 {from}");
                files.insert(path.to_string(), text.replacen(from, to, 1).into_bytes());
            }
        }
        let Err(errors) = check(&files, None, &has_file) else {
            panic!("{i}: 거부되지 않았다 (기대 {want})");
        };
        assert!(
            errors.iter().all(|e| e.contains(want)),
            "{i}: 기대 {want}, 실제 {errors:?}"
        );
    }
}

#[test]
fn changed_ids_are_rejected() {
    let base = valid();
    let edit = |path: &str, from: &str, to: &str| {
        let mut files = files_of(&base);
        assert!(base[path].contains(from), "{from}");
        files.insert(path.into(), base[path].replacen(from, to, 1).into_bytes());
        check(&files, Some(&base), &has_file)
    };
    for (path, from, to, want) in [
        (TABLE, "\"r_8fw2c\"", "\"r_zzzzz\"", "원래 없던 id"),
        (CAL, "\"e_12pq8\"", "\"e_zzzzz\"", "원래 없던 id"),
        (TABLE, "\"id\": \"r_8fw2c\", ", "", "id r_8fw2c 가 빠졌어요"),
        (CAL, "\"id\": \"e_12pq8\", ", "", "id e_12pq8 가 빠졌어요"),
    ] {
        let errors = edit(path, from, to).unwrap_err();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains(want), "{errors:?}");
    }

    // 문서를 옮기면서 바꾼 id 도 마찬가지다
    let mut files = files_of(&base);
    let text = base[CAL].replacen("e_12pq8", "e_zzzzz", 1);
    files.insert("/새 일정.cal.json".into(), text.into_bytes());
    let errors = check(&files, Some(&base), &has_file).unwrap_err();
    assert!(errors[0].contains("원래 없던 id"), "{errors:?}");

    // 행을 지우는 것과 다른 문서로 옮기는 것은 된다
    assert!(edit(CAL, "{\"id\": \"e_92ab1\", \"title\": \"부채살 해동\", \"start\": \"2026-12-02\", \"status\": \"예정\"},\n", "").is_ok());
}

#[test]
fn new_items_get_ids_and_documents_are_rewritten() {
    let base = valid();
    let mut files = files_of(&base);
    files.insert(
        "/새.table.json".into(),
        r#"{"rows":[{"note":"둘째\n줄","name":"가","price":null},{"name":"나","price":1,"tags":[]}],
            "columns":[{"type":"text","key":"name","label":"이름"},{"key":"price","label":"값","type":"number"},
            {"key":"note","label":"메모","type":"text"},{"key":"tags","label":"꼬리표","type":"multi","options":["a"]}],"title":" 새 표 "}"#
            .as_bytes()
            .to_vec(),
    );
    files.insert("/윈도.md".into(), b"# a\r\nb".to_vec());
    let docs = check(&files, Some(&base), &has_file).unwrap();
    assert_eq!(docs["/윈도.md"], "# a\nb\n");
    let text = &docs["/새.table.json"];
    let ids: Vec<&str> = text.split("\"id\": \"").skip(1).map(|s| &s[..7]).collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(ids[0], ids[1]);
    let want = format!(
        r#"{{
  "title": "새 표",
  "columns": [
    {{"key": "name", "label": "이름", "type": "text"}},
    {{"key": "price", "label": "값", "type": "number"}},
    {{"key": "note", "label": "메모", "type": "text"}},
    {{"key": "tags", "label": "꼬리표", "type": "multi", "options": ["a"]}}
  ],
  "rows": [
    {{"id": "{}", "name": "가", "note": "둘째\n줄"}},
    {{"id": "{}", "name": "나", "price": 1}}
  ]
}}
"#,
        ids[0], ids[1]
    );
    assert_eq!(text, &want);
}

#[test]
fn names_and_links_meet_in_nfc() {
    let mut files = examples();
    // NFD 로 적은 "가.md" 와 그것을 가리키는 NFC 링크, 퍼센트로 적은 링크
    files.insert("/\u{1100}\u{1161}.md".into(), "# 가\n".into());
    files.insert(
        "/링크.md".into(),
        "# 링크\n[가](/가.md) [나](/%EA%B0%80.md#절) [다](</생일/12월 일정.cal.json>) [라](/생일/12월%20일정.cal.json) <a@b.co> <https://example.com> ![](https://example.com/a.png) [마](#절)\n".into(),
    );
    let docs = check(&files, None, &has_file).unwrap();
    assert!(docs.contains_key("/가.md"));
}

#[test]
fn raw_html_is_kept_as_text() {
    let mut files = examples();
    files.insert("/글.md".into(), "# a\n<script>x</script>\n".into());
    assert!(check(&files, None, &has_file).is_ok());
}

#[test]
fn special_files_are_rejected() {
    let case = |name: &str, want: &str, make: &dyn Fn(&Path)| {
        let t = Temp::new(name);
        fs::write(t.0.join("글.md"), "# a\n").unwrap();
        make(&t.0);
        let errors = check_dir(&t.0, None, &has_file).unwrap().unwrap_err();
        assert!(
            errors.iter().all(|e| e.contains(want)),
            "{name}: {errors:?}"
        );
    };
    case("symlink", "심볼릭 링크", &|d| {
        std::os::unix::fs::symlink("/etc/passwd", d.join("비밀.md")).unwrap()
    });
    case("symlink-dir", "심볼릭 링크", &|d| {
        std::os::unix::fs::symlink("/etc", d.join("폴더")).unwrap()
    });
    case("hardlink", "하드 링크", &|d| {
        fs::hard_link(d.join("글.md"), d.join("또.md")).unwrap()
    });
    case("fifo", "일반 파일이 아니에요", &|d| {
        let ok = Command::new("mkfifo").arg(d.join("관.md")).status();
        assert!(ok.unwrap().success());
    });
    case("socket", "일반 파일이 아니에요", &|d| {
        std::os::unix::net::UnixListener::bind(d.join("s.md")).unwrap();
    });
    case("dotdir", "점(.)으로 시작", &|d| {
        fs::create_dir(d.join(".claude")).unwrap();
        fs::write(d.join(".claude/settings.json"), "{}").unwrap();
    });
    case("claude", "이 이름은", &|d| {
        fs::write(d.join("Claude.md"), "# a\n").unwrap()
    });
    case("big", "1MB", &|d| {
        fs::write(d.join("큼.md"), vec![b'a'; 1024 * 1024 + 1]).unwrap()
    });
    case("deep", "너무 깊어요", &|d| {
        fs::create_dir_all(d.join("1/2/3/4/5/6")).unwrap();
        fs::write(d.join("1/2/3/4/5/6/글.md"), "# a\n").unwrap();
    });
    case("ext", "허용하지 않는 파일", &|d| {
        fs::write(d.join("run.sh"), "").unwrap()
    });
    let t = Temp::new("depth-ok");
    fs::create_dir_all(t.0.join("1/2/3/4/5")).unwrap();
    fs::write(t.0.join("1/2/3/4/5/글.md"), "# a\n").unwrap();
    assert!(check_dir(&t.0, None, &has_file).unwrap().is_ok());
}

#[test]
fn many_deletions_are_stopped() {
    let base: Docs = (0..12)
        .map(|i| (format!("/{i}.md"), format!("# {i}\n")))
        .collect();
    let keep = |n: usize| base.iter().skip(n).map(|(p, t)| (p.clone(), t.clone()));
    assert!(too_many_deletions(&base, &keep(10).collect()).is_none());
    assert!(too_many_deletions(&base, &keep(11).collect()).is_some());
    let moved: Docs = base
        .iter()
        .map(|(p, t)| (format!("/옮김{p}"), t.clone()))
        .collect();
    assert!(too_many_deletions(&base, &moved).is_none());
}

#[test]
fn repo_commits_and_reads() {
    let t = Temp::new("repo");
    let dir = t.0.join("docs");
    let repo = Repo::open(&dir).unwrap();
    assert_eq!(repo.head().unwrap(), None);
    let empty = repo.snapshot().unwrap();
    assert_eq!(empty.tree()["commit"], serde_json::Value::Null);

    let mut docs = valid();
    docs.insert("/따옴\"표.md".into(), "# 따옴표\n".into());
    let first = repo
        .commit(None, &docs, Author::Claude, "처음\n\n작업 1")
        .unwrap()
        .unwrap();
    let s = repo.snapshot().unwrap();
    assert_eq!(s.commit.as_deref(), Some(first.as_str()));
    assert_eq!(s.to_docs(), docs);
    // 작업 폴더도 커밋과 같다
    let (on_disk, _) = scan(&dir).unwrap();
    assert_eq!(on_disk, files_of(&docs));

    // 같은 내용은 커밋하지 않고, 낡은 base 는 거절한다
    let same = repo.commit(Some(&first), &docs, Author::Manual, "x");
    assert_eq!(same.unwrap(), None);
    docs.remove("/따옴\"표.md");
    assert!(matches!(
        repo.commit(None, &docs, Author::Manual, "x"),
        Err(Error::Stale)
    ));
    let second = repo
        .commit(Some(&first), &docs, Author::Manual, "지움")
        .unwrap()
        .unwrap();
    assert_ne!(first, second);
    assert!(!dir.join("따옴\"표.md").exists());

    let log = Command::new("git")
        .arg("-C")
        .arg(&dir)
        .args(["log", "--format=%an/%cn/%s", "main"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&log.stdout),
        "manual/manual/지움\nclaude/claude/처음\n"
    );

    // 다시 열어도 그대로다
    let again = Repo::open(&dir).unwrap().snapshot().unwrap();
    assert_eq!(again.to_docs(), docs);

    // 손으로 넣은 이상한 파일은 건너뛰고, 형식이 깨진 문서는 내용 없이 보인다
    std::os::unix::fs::symlink("/etc/passwd", dir.join("비밀.md")).unwrap();
    fs::write(dir.join("깨짐.table.json"), "{").unwrap();
    for args in [
        vec!["add", "-A"],
        vec![
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "x",
        ],
    ] {
        let ok = Command::new("git").arg("-C").arg(&dir).args(args).status();
        assert!(ok.unwrap().success());
    }
    let s = repo.snapshot().unwrap();
    assert!(!s.docs.contains_key("/비밀.md"));
    assert!(s.docs["/깨짐.table.json"].data.is_none());
}

#[test]
fn snapshot_answers_the_screens() {
    let t = Temp::new("snapshot");
    let repo = Repo::open(&t.0).unwrap();
    repo.commit(None, &valid(), Author::Claude, "x").unwrap();
    let s = repo.snapshot().unwrap();

    let tree = s.tree();
    let names: Vec<&str> = tree["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["name"].as_str().or(n["title"].as_str()).unwrap())
        .collect();
    assert_eq!(names, ["살림", "생일", "이번 주 할 일"]);
    assert_eq!(tree["nodes"][0]["children"][0]["path"], "/살림/메모");

    let found = |q: &str| -> Vec<String> {
        s.search(q)
            .iter()
            .map(|r| r["path"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        found("가전"),
        [TABLE, "/살림/메모/식기세척기.md", "/할 일.md"]
    );
    assert_eq!(found("케이크 오븐"), [MD]);
    assert_eq!(found("강릉"), [CAL]);
    let snippet = &s.search("강릉")[0]["snippet"];
    let want = "겨울 여행, 강릉, 숙소 체크인 15:00 기차는 왕복으로 예매함";
    assert_eq!(snippet, want);
    assert!(found("file:f1").is_empty());
    assert!(found("없는낱말").is_empty());
    assert!(found("  ").is_empty());

    let on = |from: &str, to: &str| -> Vec<String> {
        s.events(from, to)
            .iter()
            .map(|e| e["title"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        on("2026-12-01", "2026-12-02"),
        ["식기세척기", "부채살 해동"]
    );
    // 여러 날 일정은 가운데 날에도 걸린다
    assert_eq!(on("2026-12-21", "2026-12-21"), ["겨울 여행"]);
    assert_eq!(on("2026-11-14", "2026-11-14"), ["건조기"]);
    assert!(on("2026-12-23", "2026-12-31").is_empty());
}
