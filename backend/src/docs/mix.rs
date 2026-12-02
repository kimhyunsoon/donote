//! 블럭과 행과 칸과 열마다 id 로 견줘 합친다. 결과는 검사기를 지나야 저장된다
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use serde_json::Value;

use super::check::Docs;
use super::page::Page;
use super::paths::Kind;
use super::table::{Table, type_of};
use super::{Body, Object, Parsed, content, id_of, parse};

pub struct Mixed {
    pub docs: Docs,
    /// 양쪽이 다르게 바꿔 `ours` 를 남긴 곳의 수
    pub kept: usize,
}

/// `base` 에서 갈라진 두 쪽을 합친다. 읽을 수 없는 문서가 있으면 None
pub fn mix(base: &Docs, ours: &Docs, theirs: &Docs) -> Option<Mixed> {
    let mut out = ours.clone();
    let mut kept = 0;
    let paths: BTreeSet<&String> = base
        .keys()
        .chain(ours.keys())
        .chain(theirs.keys())
        .collect();
    let mut pages = vec![];
    for path in paths {
        let (b, o, t) = (base.get(path), ours.get(path), theirs.get(path));
        if b == o && o == t {
            continue;
        }
        // 블럭은 다른 페이지로 옮길 수 있어 페이지는 모아서 합친다
        if Kind::of(path) == Some(Kind::Page) {
            pages.push(path.as_str());
            continue;
        }
        match (b, o, t) {
            (_, o, t) if o == t || b == t => {}
            (b, o, Some(t)) if b == o => {
                out.insert(path.clone(), t.clone());
            }
            (b, o, None) if b == o => {
                out.remove(path);
            }
            (Some(b), Some(o), Some(t)) => {
                let merged = table(&read_table(b)?, &read_table(o)?, &read_table(t)?, &mut kept);
                out.insert(path.clone(), merged.to_text());
            }
            _ => kept += 1,
        }
    }
    let read = |docs: &Docs| -> Option<BTreeMap<String, Page>> {
        pages
            .iter()
            .filter_map(|p| Some((p, docs.get(*p)?)))
            .map(|(p, text)| match parse(Kind::Page, text).ok()? {
                Parsed {
                    body: Body::Page(page),
                    ..
                } => Some((p.to_string(), page)),
                _ => None,
            })
            .collect()
    };
    let (b, o, t) = (read(base)?, read(ours)?, read(theirs)?);
    for (path, page) in mix_pages(&pages, &b, &o, &t, &mut kept) {
        match page {
            Some(p) => out.insert(path, p.to_text()),
            None => out.remove(&path),
        };
    }
    Some(Mixed { docs: out, kept })
}

fn read_table(text: &str) -> Option<Table> {
    match parse(Kind::Table, text).ok()?.body {
        Body::Table(t) => Some(t),
        Body::Page(_) => None,
    }
}

/// 한쪽만 바꿨으면 그쪽 것. 둘 다 다르게 바꿨으면 None
fn pick<'a, T: PartialEq + ?Sized>(b: &'a T, o: &'a T, t: &'a T) -> Option<&'a T> {
    if o == t || b == t {
        Some(o)
    } else if b == o {
        Some(t)
    } else {
        None
    }
}

type Pages = BTreeMap<String, Page>;
type Places<'a> = HashMap<&'a str, (&'a str, &'a Object)>;

fn places(pages: &Pages) -> Places<'_> {
    pages
        .iter()
        .flat_map(|(path, p)| {
            let blocks = p.blocks.iter();
            blocks.filter_map(move |b| Some((id_of(b)?, (path.as_str(), b))))
        })
        .collect()
}

fn mix_pages(
    paths: &[&str],
    b: &Pages,
    o: &Pages,
    t: &Pages,
    kept: &mut usize,
) -> Vec<(String, Option<Page>)> {
    let (inb, ino, int) = (places(b), places(o), places(t));
    let mut heads: BTreeMap<&str, Option<Page>> = BTreeMap::new();
    for path in paths {
        heads.insert(
            path,
            head(b.get(*path), o.get(*path), t.get(*path), |was, now| {
                was.to_text() == now.to_text()
            }),
        );
    }
    for (path, page) in heads.iter_mut() {
        let (Some(page), Some(b), Some(o), Some(t)) =
            (page.as_mut(), b.get(*path), o.get(*path), t.get(*path))
        else {
            continue;
        };
        let before = *kept;
        page.title = choose(&b.title, &o.title, &t.title, kept);
        page.icon = choose(&b.icon, &o.icon, &t.icon, kept);
        page.parent = choose(&b.parent, &o.parent, &t.parent, kept);
        *kept = (*kept).min(before + 1);
    }

    let mut last: HashMap<&str, (&str, Object)> = HashMap::new();
    let all: BTreeSet<&str> = ino.keys().chain(int.keys()).copied().collect();
    for id in all {
        let (was, my, their) = (inb.get(id), ino.get(id), int.get(id));
        let item = match (was, my, their) {
            (None, Some(m), None) => Some((m.0, m.1.clone())),
            (None, None, Some(t)) => Some((t.0, t.1.clone())),
            (None, Some(m), Some(t)) => {
                *kept += usize::from(m.1 != t.1);
                Some((m.0, m.1.clone()))
            }
            (Some(w), Some(m), Some(t)) => {
                // 한쪽만 다른 페이지로 옮겼으면 그 자리로
                let path = if m.0 == w.0 { t.0 } else { m.0 };
                Some((path, object(w.1, m.1, t.1, kept)))
            }
            (Some(w), Some(m), None) if w.1 == m.1 => None,
            (Some(_), Some(m), None) => {
                *kept += 1;
                Some((m.0, m.1.clone()))
            }
            (Some(w), None, Some(t)) => {
                *kept += usize::from(w.1 != t.1);
                None
            }
            (_, None, None) => None,
        };
        let Some((path, block)) = item else { continue };
        if heads.get(path).is_some_and(Option::is_some) {
            last.insert(id, (path, block));
        } else {
            // 놓일 페이지가 지워졌다
            *kept += 1;
        }
    }
    let ids = |p: Option<&Page>| -> Vec<String> {
        let blocks = p.map_or(&[][..], |p| &p.blocks);
        blocks.iter().filter_map(id_of).map(String::from).collect()
    };
    heads
        .into_iter()
        .map(|(path, page)| {
            let page = page.map(|mut page| {
                let here: HashSet<&str> = last
                    .iter()
                    .filter(|(_, v)| v.0 == path)
                    .map(|(id, _)| *id)
                    .collect();
                let order = order(
                    &ids(b.get(path)),
                    &ids(o.get(path)),
                    &ids(t.get(path)),
                    &here,
                );
                page.blocks = order
                    .iter()
                    .filter_map(|id| Some(last.get(id.as_str())?.1.clone()))
                    .collect();
                page
            });
            (path.to_string(), page)
        })
        .collect()
}

/// 남을 페이지. 한쪽이 지운 것을 다른 쪽이 고쳤으면 `ours` 를 따른다
fn head(
    b: Option<&Page>,
    o: Option<&Page>,
    t: Option<&Page>,
    same: impl Fn(&Page, &Page) -> bool,
) -> Option<Page> {
    match (b, o, t) {
        (_, Some(o), Some(_)) | (None, Some(o), None) => Some(o.clone()),
        (Some(b), Some(o), None) if !same(b, o) => Some(o.clone()),
        (None, None, Some(t)) => Some(t.clone()),
        _ => None,
    }
}

fn choose<T: PartialEq + Clone>(b: &T, o: &T, t: &T, kept: &mut usize) -> T {
    pick(b, o, t)
        .unwrap_or_else(|| {
            *kept += 1;
            o
        })
        .clone()
}

/// 종류가 그대로면 값마다 합친다
fn object(b: &Object, o: &Object, t: &Object, kept: &mut usize) -> Object {
    if let Some(one) = pick(b, o, t) {
        return one.clone();
    }
    if b.get("t") != o.get("t") || b.get("t") != t.get("t") {
        *kept += 1;
        return o.clone();
    }
    let mut out = Object::new();
    let mut clash = false;
    let keys: Vec<&String> = o
        .keys()
        .chain(t.keys().filter(|k| !o.contains_key(*k)))
        .collect();
    for k in keys {
        let (was, my, their) = (b.get(k), o.get(k), t.get(k));
        let value = match pick(&was, &my, &their) {
            Some(v) => *v,
            None => {
                clash = true;
                my
            }
        };
        if let Some(v) = value {
            out.insert(k.clone(), v.clone());
        }
    }
    *kept += usize::from(clash);
    out
}

fn list_ids(list: &[Object]) -> Vec<String> {
    list.iter().filter_map(id_of).map(String::from).collect()
}

/// 항목의 목록 하나. 다른 목록으로 옮겨 가지 않는 것에 쓴다
fn list(
    b: &[Object],
    o: &[Object],
    t: &[Object],
    kept: &mut usize,
    join: &dyn Fn(&Object, &Object, &Object, &mut usize) -> Object,
) -> Vec<Object> {
    let by = |l: &[Object]| -> HashMap<String, Object> {
        l.iter()
            .filter_map(|x| Some((id_of(x)?.to_string(), x.clone())))
            .collect()
    };
    let (inb, ino, int) = (by(b), by(o), by(t));
    let mut last: HashMap<String, Object> = HashMap::new();
    for (id, m) in &ino {
        let item = match (inb.get(id), int.get(id)) {
            (None, None) => m.clone(),
            (None, Some(t)) => {
                *kept += usize::from(m != t);
                m.clone()
            }
            (Some(w), Some(t)) => join(w, m, t, kept),
            (Some(w), None) if w == m => continue,
            (Some(_), None) => {
                *kept += 1;
                m.clone()
            }
        };
        last.insert(id.clone(), item);
    }
    for (id, t) in int.iter().filter(|(id, _)| !ino.contains_key(*id)) {
        match inb.get(id) {
            None => {
                last.insert(id.clone(), t.clone());
            }
            Some(w) => *kept += usize::from(w != t),
        }
    }
    let here: HashSet<&str> = last.keys().map(String::as_str).collect();
    order(&list_ids(b), &list_ids(o), &list_ids(t), &here)
        .iter()
        .filter_map(|id| last.get(id).cloned())
        .collect()
}

fn table(b: &Table, o: &Table, t: &Table, kept: &mut usize) -> Table {
    let cols = list(&b.cols, &o.cols, &t.cols, kept, &|b, o, t, kept| {
        let kinds = |c: &Object| -> Vec<Object> {
            let list = content::list(c, "kinds").iter();
            list.filter_map(|k| k.as_object().cloned()).collect()
        };
        let without = |c: &Object| {
            let mut c = c.clone();
            c.shift_remove("kinds");
            c
        };
        let mut out = object(&without(b), &without(o), &without(t), kept);
        if type_of(o) == "kind" {
            let merged = list(&kinds(b), &kinds(o), &kinds(t), kept, &object);
            out.insert(
                "kinds".into(),
                merged.into_iter().map(Value::Object).collect(),
            );
        }
        out
    });
    let mut rows = list(&b.rows, &o.rows, &t.rows, kept, &object);
    // 지워진 열과 구분의 칸은 함께 없어진다
    let kinds: HashMap<&str, HashSet<&str>> = cols
        .iter()
        .filter_map(|c| {
            let list = content::list(c, "kinds").iter();
            Some((id_of(c)?, list.filter_map(|k| k["id"].as_str()).collect()))
        })
        .collect();
    for r in &mut rows {
        r.retain(|k, v| {
            k == "id"
                || match (cols.iter().find(|c| id_of(c) == Some(k)), v.as_str()) {
                    (None, _) => false,
                    (Some(c), Some(v)) if type_of(c) == "kind" => {
                        kinds.get(k.as_str()).is_some_and(|l| l.contains(v))
                    }
                    _ => true,
                }
        });
    }
    Table { cols, rows }
}

/// 둘 다 가진 것의 순서가 다른지
fn reordered(a: &[String], b: &[String]) -> bool {
    let common = |x: &[String], y: &[String]| -> Vec<String> {
        x.iter().filter(|i| y.contains(i)).cloned().collect()
    };
    common(a, b) != common(b, a)
}

/// 한쪽의 순서에 다른 쪽에만 있는 것을 그 앞의 이웃 곁에 끼운다
fn order(b: &[String], o: &[String], t: &[String], here: &HashSet<&str>) -> Vec<String> {
    let theirs = reordered(b, t) && !reordered(b, o);
    let (main, other) = if theirs { (t, o) } else { (o, t) };
    let mut out: Vec<String> = main.to_vec();
    for (i, id) in other.iter().enumerate() {
        if out.contains(id) || !here.contains(id.as_str()) {
            continue;
        }
        let at = other[..i]
            .iter()
            .rev()
            .find_map(|p| out.iter().position(|x| x == p))
            .map_or(0, |n| n + 1);
        out.insert(at, id.clone());
    }
    out.retain(|id| here.contains(id.as_str()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n";

    type Blocks<'a> = &'a [(&'a str, &'a str)];

    fn page(blocks: Blocks) -> String {
        blocks.iter().fold(HEAD.to_string(), |s, (id, c)| {
            s + &format!("{{\"id\":\"{id}\",\"t\":\"text\",\"c\":[\"{c}\"]}}\n")
        })
    }

    fn one(b: Blocks, o: Blocks, t: Blocks) -> (String, usize) {
        let d = |list| Docs::from([("/pages/p_a.jsonl".to_string(), page(list))]);
        let m = mix(&d(b), &d(o), &d(t)).unwrap();
        let text = &m.docs["/pages/p_a.jsonl"];
        let shown: Vec<String> = text
            .lines()
            .skip(1)
            .map(|l| {
                let v: Value = serde_json::from_str(l).unwrap();
                format!(
                    "{}{}",
                    v["id"].as_str().unwrap(),
                    v["c"][0].as_str().unwrap()
                )
            })
            .collect();
        (shown.join(" "), m.kept)
    }

    #[test]
    fn blocks_meet() {
        let base = [("b_1", "가"), ("b_2", "나"), ("b_3", "다")];
        let cases: [(Blocks, Blocks, &str, usize); 9] = [
            // 다른 블럭
            (
                &[("b_1", "A"), ("b_2", "나"), ("b_3", "다")],
                &[("b_1", "가"), ("b_2", "나"), ("b_3", "C")],
                "b_1A b_2나 b_3C",
                0,
            ),
            // 같은 자리에 넣기
            (
                &[("b_1", "가"), ("b_2", "나"), ("b_3", "다"), ("b_x", "x")],
                &[("b_1", "가"), ("b_2", "나"), ("b_3", "다"), ("b_y", "y")],
                "b_1가 b_2나 b_3다 b_yy b_xx",
                0,
            ),
            // 같은 블럭
            (
                &[("b_1", "A"), ("b_2", "나"), ("b_3", "다")],
                &[("b_1", "B"), ("b_2", "N"), ("b_3", "다")],
                "b_1A b_2N b_3다",
                1,
            ),
            // 나는 지우고 저쪽은 고쳤다
            (
                &[("b_2", "나"), ("b_3", "다")],
                &[("b_1", "B"), ("b_2", "나"), ("b_3", "다")],
                "b_2나 b_3다",
                1,
            ),
            // 나는 고치고 저쪽은 지웠다
            (
                &[("b_1", "A"), ("b_2", "나"), ("b_3", "다")],
                &[("b_3", "다")],
                "b_1A b_3다",
                1,
            ),
            // 옮긴 것과 고친 것
            (
                &[("b_3", "다"), ("b_1", "가"), ("b_2", "나")],
                &[("b_1", "가"), ("b_2", "나"), ("b_3", "C"), ("b_y", "y")],
                "b_3C b_yy b_1가 b_2나",
                0,
            ),
            (
                &[("b_1", "A"), ("b_2", "나"), ("b_3", "다"), ("b_x", "x")],
                &[("b_2", "나"), ("b_3", "다"), ("b_1", "가")],
                "b_2나 b_3다 b_xx b_1A",
                0,
            ),
            // 같은 변경
            (&[("b_1", "A")], &[("b_1", "A")], "b_1A", 0),
            // 다 지우고 다시 쓴 것
            (&base, &[("b_y", "y"), ("b_z", "z")], "b_yy b_zz", 0),
        ];
        for (o, t, want, kept) in cases {
            assert_eq!(one(&base, o, t), (want.to_string(), kept));
        }
    }

    #[test]
    fn blocks_go_to_other_pages() {
        let d = |a: Blocks, b: Blocks| {
            Docs::from([
                ("/pages/p_a.jsonl".to_string(), page(a)),
                ("/pages/p_b.jsonl".to_string(), page(b)),
            ])
        };
        let base = d(&[("b_1", "가"), ("b_2", "나")], &[("b_3", "다")]);
        let moved = d(&[("b_2", "나")], &[("b_3", "다"), ("b_1", "가")]);
        let edited = d(&[("b_1", "A"), ("b_2", "나")], &[("b_3", "다")]);
        let want = d(&[("b_2", "나")], &[("b_3", "다"), ("b_1", "A")]);
        for (o, t) in [(&moved, &edited), (&edited, &moved)] {
            let m = mix(&base, o, t).unwrap();
            assert_eq!((m.docs, m.kept), (want.clone(), 0));
        }
        // 놓일 페이지를 지웠다
        let gone = Docs::from([("/pages/p_a.jsonl".to_string(), page(&[("b_2", "나")]))]);
        let more = d(
            &[("b_1", "가"), ("b_2", "나")],
            &[("b_3", "C"), ("b_n", "n")],
        );
        let m = mix(&base, &gone, &more).unwrap();
        assert_eq!((m.docs, m.kept), (gone, 2));
        // 종류가 같으면 값마다 합친다
        let check = |on: bool, c: &str| {
            let line = format!("{{\"id\":\"b_1\",\"t\":\"check\",\"on\":{on},\"c\":[\"{c}\"]}}\n");
            Docs::from([("/pages/p_a.jsonl".to_string(), format!("{HEAD}{line}"))])
        };
        let m = mix(&check(false, "가"), &check(true, "가"), &check(false, "나")).unwrap();
        assert_eq!((m.docs, m.kept), (check(true, "나"), 0));
        // 들여쓰기와 글은 따로 합친다
        let lines = |a: &str, b: &str| {
            let one = format!("{{\"id\":\"b_1\",\"t\":\"bullet\"{a},\"c\":[\"가\"]}}\n");
            let two = format!(
                "{{\"id\":\"b_2\",\"t\":\"toggle\"{b},\"c\":[\"나\",{{\"icon\":\"lamp\"}}]}}\n"
            );
            Docs::from([("/pages/p_a.jsonl".to_string(), format!("{HEAD}{one}{two}"))])
        };
        let base = lines("", "");
        let mine = lines("", ",\"indent\":1");
        let theirs = lines("", "")
            .into_iter()
            .map(|(p, t)| (p, t.replace("나", "다")))
            .collect();
        let want: Docs = mine
            .clone()
            .into_iter()
            .map(|(p, t)| (p, t.replace("나", "다")))
            .collect();
        let m = mix(&base, &mine, &theirs).unwrap();
        assert_eq!((m.docs, m.kept), (want, 0));
        let m = mix(&base, &mine, &lines(",\"indent\":2", ",\"indent\":3")).unwrap();
        assert_eq!(
            (m.docs, m.kept),
            (lines(",\"indent\":2", ",\"indent\":1"), 1)
        );
        // 머리
        let named = |title: &str, icon: &str| {
            let head =
                format!("{{\"v\":1,\"title\":\"{title}\",\"icon\":{icon},\"parent\":null}}\n");
            Docs::from([("/pages/p_a.jsonl".to_string(), head)])
        };
        let m = mix(
            &named("글", "null"),
            &named("내 글", "null"),
            &named("글", "\"star\""),
        )
        .unwrap();
        assert_eq!((m.docs, m.kept), (named("내 글", "\"star\""), 0));
        let m = mix(
            &named("글", "null"),
            &named("내 글", "null"),
            &named("새 글", "\"star\""),
        )
        .unwrap();
        assert_eq!((m.docs, m.kept), (named("내 글", "\"star\""), 1));
    }

    #[test]
    fn tables_meet() {
        let cols = |list: &str| format!("{{\"v\":1,\"cols\":[{list}]}}\n");
        let name = r#"{"id":"c_1","t":"content","name":"내용"}"#;
        let cost = r#"{"id":"c_2","t":"money","name":"금액"}"#;
        let kind = r#"{"id":"c_3","t":"kind","name":"구분","kinds":[{"id":"k_1","name":"조명","color":1}]}"#;
        let two = kind.replace("]", r#",{"id":"k_2","name":"목재","color":2}]"#);
        let d = |text: String| Docs::from([("/tables/t_1.jsonl".to_string(), text)]);
        let base = d(cols(&format!("{name},{cost},{kind}"))
            + "{\"id\":\"r_1\",\"c_1\":[\"가\"],\"c_2\":1,\"c_3\":\"k_1\"}\n{\"id\":\"r_2\",\"c_1\":[\"나\"]}\n");
        // 같은 행의 다른 칸, 새 행, 새 구분
        let ours = d(cols(&format!("{name},{cost},{kind}"))
            + "{\"id\":\"r_1\",\"c_1\":[\"가\"],\"c_2\":7,\"c_3\":\"k_1\"}\n{\"id\":\"r_2\",\"c_1\":[\"나\"]}\n{\"id\":\"r_o\",\"c_2\":3}\n");
        let theirs = d(cols(&format!("{name},{cost},{two}"))
            + "{\"id\":\"r_1\",\"c_1\":[\"A\"],\"c_2\":1,\"c_3\":\"k_2\"}\n{\"id\":\"r_2\",\"c_1\":[\"나\"]}\n{\"id\":\"r_t\",\"c_2\":4}\n");
        let want = d(cols(&format!("{name},{cost},{two}"))
            + "{\"id\":\"r_1\",\"c_1\":[\"A\"],\"c_2\":7,\"c_3\":\"k_2\"}\n{\"id\":\"r_2\",\"c_1\":[\"나\"]}\n{\"id\":\"r_t\",\"c_2\":4}\n{\"id\":\"r_o\",\"c_2\":3}\n");
        let m = mix(&base, &ours, &theirs).unwrap();
        assert_eq!((m.docs, m.kept), (want, 0));
        // 같은 칸
        let theirs = d(base["/tables/t_1.jsonl"].replace("\"c_2\":1", "\"c_2\":9"));
        let m = mix(&base, &ours, &theirs).unwrap();
        assert_eq!((m.docs, m.kept), (ours.clone(), 1));
        // 한쪽이 지운 열에 쓴 칸은 열과 함께 없어진다
        let gone = d(cols(&format!("{name},{kind}"))
            + "{\"id\":\"r_1\",\"c_1\":[\"가\"],\"c_3\":\"k_1\"}\n{\"id\":\"r_2\",\"c_1\":[\"나\"]}\n");
        let m = mix(&base, &gone, &ours).unwrap();
        let want = d(gone["/tables/t_1.jsonl"].clone() + "{\"id\":\"r_o\"}\n");
        assert_eq!(m.docs, want);
        // 지운 표와 고친 표
        let m = mix(&base, &Docs::new(), &ours).unwrap();
        assert_eq!((m.docs.len(), m.kept), (0, 1));
        let m = mix(&base, &ours, &Docs::new()).unwrap();
        assert_eq!((m.docs, m.kept), (ours, 1));
        let m = mix(&base, &base, &Docs::new()).unwrap();
        assert_eq!((m.docs.len(), m.kept), (0, 0));
    }
}
