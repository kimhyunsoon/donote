//! 리마인더를 건 사람(`by`). 저장하는 사람이 새로 걸거나 때를 바꾼 리마인더의 주인이 된다.
//! 블럭을 나누거나 다른 페이지로 보내 전에도 있던 것은 주인을 그대로 둔다
use std::collections::{BTreeSet, HashMap};

use serde_json::{Value, json};

use super::library::Snapshot;
use super::paths::Kind;
use super::{Object, id_of, parse};

/// (시각, 건 사람)
type Key = (String, Option<i64>);
/// (블럭이나 행 id, 칸)
type Place = (String, String);

/// 블럭이나 행 안의 리마인더마다 `f(리마인더, 시각 키, 자리)`
fn each(items: &mut [Object], f: &mut impl FnMut(&mut Object, &str, Place)) {
    for item in items {
        let id = id_of(item).unwrap_or_default().to_string();
        if item.get("t").and_then(Value::as_str) == Some("remind") {
            f(item, "at", (id.clone(), String::new()));
        }
        for (k, v) in item.iter_mut() {
            let Value::Array(list) = v else { continue };
            for p in list.iter_mut().filter_map(Value::as_object_mut) {
                if p.contains_key("remind") {
                    f(p, "remind", (id.clone(), k.clone()));
                }
            }
        }
    }
}

fn key(m: &Object, at: &str) -> Option<Key> {
    let when = m.get(at)?.as_str()?.to_string();
    Some((when, m.get("by").and_then(Value::as_i64)))
}

fn keys(items: &[Object]) -> Vec<(Key, Place)> {
    let mut items = items.to_vec();
    let mut out = vec![];
    each(&mut items, &mut |m, at, place| {
        out.extend(key(m, at).map(|k| (k, place)));
    });
    out
}

/// 남은 개수에서 하나를 뺀다
fn take<K: std::hash::Hash + Eq>(left: &mut HashMap<K, usize>, k: &K) -> bool {
    match left.get_mut(k) {
        Some(n) if *n > 0 => {
            *n -= 1;
            true
        }
        _ => false,
    }
}

fn set_by(m: &mut Object, at: &str, by: Option<i64>) {
    match by {
        None => {
            m.shift_remove("by");
        }
        Some(by) if m.contains_key("by") => {
            m.insert("by".into(), json!(by));
        }
        Some(by) => {
            let i = m.keys().position(|k| k == at).map_or(m.len(), |i| i + 1);
            m.shift_insert(i, "by".into(), json!(by));
        }
    }
}

/// 바뀐 문서의 리마인더에 주인을 적는다. `user` 는 저장하는 사람이고 모르면 None 이다.
/// 전에 같은 시각과 주인으로 있던 것은 그 개수만큼 그대로 둔다. 같은 자리에 있던 것을 먼저
/// 짝지어 복사한 것이 원래 것의 주인을 가져가지 않게 한다. 주인이 없는 것은 전에
/// 같은 시각의 것이 남아 있으면 그 주인을 이어받고, 없으면 저장하는 사람이 주인이다.
/// 읽지 못하는 문서는 그대로 두어 검사기가 오류를 낸다
pub fn stamp<'a>(
    before: &Snapshot,
    changes: impl IntoIterator<Item = (&'a String, &'a mut Option<String>)>,
    user: Option<i64>,
) {
    let changes: Vec<_> = changes.into_iter().collect();
    let changed: BTreeSet<&str> = changes.iter().map(|(p, _)| p.as_str()).collect();
    // 바뀐 문서에 전에 있던 리마인더. 바뀌지 않은 문서의 것은 그대로 남는다
    let mut left: HashMap<Key, usize> = HashMap::new();
    let mut here: HashMap<(Key, Place), usize> = HashMap::new();
    for (path, d) in &before.docs {
        let Ok(p) = &d.parsed else { continue };
        if changed.contains(path.as_str()) {
            for (k, place) in keys(p.items()) {
                *left.entry(k.clone()).or_default() += 1;
                *here.entry((k, place)).or_default() += 1;
            }
        }
    }
    let mut parsed = vec![];
    for (path, text) in changes {
        let (Some(t), Some(kind)) = (text.as_deref(), Kind::of(path)) else {
            continue;
        };
        if let Ok(p) = parse(kind, t) {
            parsed.push((text, p));
        }
    }
    // 같은 자리에 같은 시각과 주인으로 있던 것, 다른 자리에서 온 것 차례로 짝짓는다
    let mut kept: Vec<Vec<bool>> = parsed.iter().map(|_| vec![]).collect();
    for (i, (_, p)) in parsed.iter_mut().enumerate() {
        each(p.items_mut(), &mut |m, at, place| {
            let same = key(m, at).is_some_and(|k| {
                let found = take(&mut here, &(k.clone(), place));
                found && take(&mut left, &k)
            });
            kept[i].push(same);
        });
    }
    for (i, (_, p)) in parsed.iter_mut().enumerate() {
        let mut n = 0;
        each(p.items_mut(), &mut |m, at, _| {
            let moved = !kept[i][n] && key(m, at).is_some_and(|k| take(&mut left, &k));
            kept[i][n] |= moved;
            n += 1;
        });
    }
    for ((text, p), kept) in parsed.iter_mut().zip(kept) {
        let mut kept = kept.into_iter();
        let mut touched = false;
        each(p.items_mut(), &mut |m, at, _| {
            if kept.next() != Some(false) {
                return;
            }
            let Some((when, by)) = key(m, at) else { return };
            let heir = by.is_none().then(|| {
                left.iter_mut()
                    .filter(|((w, _), n)| *w == when && **n > 0)
                    .min_by_key(|((_, b), _)| *b)
                    .map(|((_, b), n)| {
                        *n -= 1;
                        *b
                    })
            });
            let owner = heir.flatten().unwrap_or(user);
            if owner != by {
                set_by(m, at, owner);
                touched = true;
            }
        });
        if touched {
            **text = Some(p.to_text());
        }
    }
}
