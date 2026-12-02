//! 앞뒤 문서를 견줘 어느 페이지의 어느 블럭이 바뀌었는지 찾는다
use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde_json::json;
use similar::{Algorithm, DiffOp, capture_diff_slices};

use super::library::Snapshot;
use super::page::{Page, owned};
use super::paths::{self, Kind};
use super::{Object, id_of};

#[derive(Debug, PartialEq)]
pub struct Notice {
    pub page: String,
    /// 넣거나 바꾸거나 옮기거나 지운 블럭
    pub blocks: Vec<String>,
    /// 지운 페이지면 None
    pub rev: Option<String>,
    /// 페이지의 이름이나 놓인 자리가 함께 바뀌었는지
    pub tree: bool,
}

impl Notice {
    pub fn text(&self) -> String {
        let mut v = json!({ "page": self.page, "blocks": self.blocks, "rev": self.rev });
        if self.tree {
            v["tree"] = json!(true);
        }
        v.to_string()
    }
}

pub fn between(before: &Snapshot, after: &Snapshot) -> Vec<Notice> {
    let mut pages: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut titles = false;
    let paths: BTreeSet<&String> = before.docs.keys().chain(after.docs.keys()).collect();
    for path in paths {
        let (old, new) = (before.docs.get(path), after.docs.get(path));
        if old.map(|d| &d.rev) == new.map(|d| &d.rev) {
            continue;
        }
        match paths::split(path) {
            Some((Kind::Page, id)) => {
                titles = true;
                let blocks = changed(
                    old.and_then(|d| d.page()).map_or(&[], |p| &p.blocks),
                    new.and_then(|d| d.page()).map_or(&[], |p| &p.blocks),
                );
                pages.entry(id.to_string()).or_default().extend(blocks);
            }
            Some((Kind::Table, id)) => {
                let Some((page, block)) = place(after, id).or_else(|| place(before, id)) else {
                    continue;
                };
                pages.entry(page).or_default().push(block);
            }
            None => {}
        }
    }
    let tree = titles && before.nodes(&[]) != after.nodes(&[]);
    pages
        .into_iter()
        .map(|(page, mut blocks)| {
            let mut seen = BTreeSet::new();
            blocks.retain(|b| seen.insert(b.clone()));
            Notice {
                rev: after.page_rev(&page),
                page,
                blocks,
                tree,
            }
        })
        .collect()
}

/// 이 표가 놓인 페이지와 블럭
fn place(s: &Snapshot, table: &str) -> Option<(String, String)> {
    let doc = s.docs.get(&paths::table(table))?;
    let home = s.home(doc)?;
    let find = |p: &Page| {
        let block = p.blocks.iter().find(|b| owned(b) == Some(("table", table)));
        block.and_then(id_of).map(String::from)
    };
    Some((home.id.clone(), home.page().and_then(find)?))
}

fn changed(old: &[Object], new: &[Object]) -> Vec<String> {
    let ids = |list: &[Object]| -> Vec<String> {
        list.iter().filter_map(id_of).map(String::from).collect()
    };
    let (a, b) = (ids(old), ids(new));
    let was: HashMap<&str, &Object> = old.iter().filter_map(|o| Some((id_of(o)?, o))).collect();
    let mut out: Vec<String> = new
        .iter()
        .filter_map(|o| Some((id_of(o)?, o)))
        .filter(|(id, o)| was.get(id).is_some_and(|w| w != o))
        .map(|(id, _)| id.to_string())
        .collect();
    for op in capture_diff_slices(Algorithm::Myers, &a, &b) {
        if !matches!(op, DiffOp::Equal { .. }) {
            out.extend(b[op.new_range()].iter().cloned());
            out.extend(a[op.old_range()].iter().cloned());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docs::repo::Tree;
    use serde_json::Value;

    const HEAD: &str = "{\"v\":1,\"title\":\"글\",\"icon\":null,\"parent\":null}\n";

    fn snapshot(docs: &[(&str, String)]) -> Snapshot {
        let files: Tree = docs
            .iter()
            .map(|(p, t)| (p.to_string(), Some(t.clone().into_bytes())))
            .collect();
        Snapshot::new(None, files)
    }

    fn page(blocks: &[(&str, &str)]) -> String {
        blocks.iter().fold(HEAD.to_string(), |s, (id, c)| {
            s + &format!("{{\"id\":\"{id}\",\"t\":\"text\",\"c\":[\"{c}\"]}}\n")
        })
    }

    fn one(old: &str, new: &str) -> Vec<Notice> {
        between(
            &snapshot(&[("/pages/p_a.jsonl", old.into())]),
            &snapshot(&[("/pages/p_a.jsonl", new.into())]),
        )
    }

    #[test]
    fn blocks_that_differ() {
        let old = page(&[("b_1", "가"), ("b_2", "나"), ("b_3", "다")]);
        assert_eq!(one(&old, &old), []);
        let cases = [
            (vec![("b_1", "가"), ("b_2", "x"), ("b_3", "다")], "b_2"),
            (vec![("b_1", "가"), ("b_3", "다")], "b_2"),
            (
                vec![("b_1", "가"), ("b_2", "나"), ("b_4", "라"), ("b_3", "다")],
                "b_4",
            ),
            (vec![("b_3", "다"), ("b_1", "가"), ("b_2", "나")], "b_3"),
        ];
        for (new, want) in cases {
            let got = one(&old, &page(&new));
            assert_eq!(got.len(), 1);
            assert_eq!(got[0].blocks, [want]);
            assert!(!got[0].tree);
            assert!(got[0].rev.is_some());
        }
    }

    #[test]
    fn names_places_and_tables() {
        let a = page(&[("b_1", "가")]);
        let renamed = a.replace("글", "새 글");
        let got = one(&a, &renamed);
        assert_eq!((got[0].blocks.len(), got[0].tree), (0, true));

        let gone = between(
            &snapshot(&[("/pages/p_a.jsonl", a.clone())]),
            &snapshot(&[]),
        );
        assert_eq!((gone[0].rev.as_ref(), gone[0].tree), (None, true));

        let home = format!(
            "{HEAD}{{\"id\":\"b_t\",\"t\":\"table\",\"view\":\"table\",\"table\":\"t_1\"}}\n"
        );
        let cols = "{\"v\":1,\"cols\":[{\"id\":\"c_1\",\"t\":\"content\",\"name\":\"내용\"}]}\n";
        let row = format!("{cols}{{\"id\":\"r_1\",\"c_1\":[\"가위\"]}}\n");
        let docs = |t: &str| {
            snapshot(&[
                ("/pages/p_a.jsonl", home.clone()),
                ("/tables/t_1.jsonl", t.into()),
            ])
        };
        let (before, after) = (docs(cols), docs(&row));
        let got = between(&before, &after);
        assert_eq!(got.len(), 1);
        assert_eq!(
            (got[0].page.as_str(), got[0].blocks.as_slice(), got[0].tree),
            ("p_a", &["b_t".to_string()][..], false)
        );
        assert_ne!(before.page_rev("p_a"), after.page_rev("p_a"));
        let v: Value = serde_json::from_str(&got[0].text()).unwrap();
        assert_eq!(
            v,
            json!({ "page": "p_a", "blocks": ["b_t"], "rev": after.page_rev("p_a") })
        );
    }
}
