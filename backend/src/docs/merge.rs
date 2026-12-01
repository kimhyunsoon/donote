//! 파일 단위 3방향 병합. 결과는 검사기를 지나야 저장된다
use std::collections::BTreeSet;
use std::ops::Range;

use similar::{Algorithm, DiffOp, capture_diff_slices};

use super::check::Docs;

/// `base` 에서 갈라진 두 쪽을 합친다. 같은 부분을 다르게 바꿨으면 None
pub fn docs(base: &Docs, ours: &Docs, theirs: &Docs) -> Option<Docs> {
    let (out, clean) = join(base, ours, theirs);
    clean.then_some(out)
}

/// 겹친 파일은 `theirs` 의 것을 쓴다. 겹친 것이 없었으면 true
pub fn join(base: &Docs, ours: &Docs, theirs: &Docs) -> (Docs, bool) {
    let mut out = ours.clone();
    let mut clean = true;
    let paths: BTreeSet<&String> = base.keys().chain(theirs.keys()).collect();
    for path in paths {
        let (b, o, t) = (base.get(path), ours.get(path), theirs.get(path));
        if b == t || o == t {
            continue;
        }
        let merged = match (b, o, t) {
            (Some(b), Some(o), Some(t)) if o != b => lines(b, o, t),
            _ => None,
        };
        clean &= merged.is_some() || b == o;
        match merged.or_else(|| t.cloned()) {
            Some(text) => out.insert(path.clone(), text),
            None => out.remove(path),
        };
    }
    (out, clean)
}

/// base 의 줄 범위와 그 자리에 들어갈 줄
#[derive(PartialEq)]
struct Hunk<'a> {
    at: Range<usize>,
    new: &'a [&'a str],
}

fn hunks<'a>(base: &[&str], side: &'a [&'a str]) -> Vec<Hunk<'a>> {
    let mut out: Vec<(Range<usize>, Range<usize>)> = vec![];
    for op in capture_diff_slices(Algorithm::Myers, base, side) {
        if matches!(op, DiffOp::Equal { .. }) {
            continue;
        }
        let (old, new) = (op.old_range(), op.new_range());
        match out.last_mut() {
            Some(last) if last.0.end == old.start && last.1.end == new.start => {
                last.0.end = old.end;
                last.1.end = new.end;
            }
            _ => out.push((old, new)),
        }
    }
    out.into_iter()
        .map(|(at, new)| Hunk {
            at,
            new: &side[new],
        })
        .collect()
}

/// 바로 이웃한 줄을 서로 다르게 바꾼 것은 겹친 것이 아니다
pub fn lines(base: &str, ours: &str, theirs: &str) -> Option<String> {
    let b: Vec<&str> = base.split_inclusive('\n').collect();
    let o: Vec<&str> = ours.split_inclusive('\n').collect();
    let t: Vec<&str> = theirs.split_inclusive('\n').collect();

    let ours = hunks(&b, &o);
    let mut all: Vec<(bool, Hunk)> = hunks(&b, &t)
        .into_iter()
        .filter(|h| !ours.contains(h))
        .map(|h| (true, h))
        .collect();
    all.extend(ours.into_iter().map(|h| (false, h)));
    // 같은 자리면 끼워 넣기가 바꾸기보다 앞이다
    all.sort_by_key(|(_, h)| (h.at.start, !h.at.is_empty()));

    let mut out = String::new();
    let mut done = 0;
    let mut end = [0usize; 2];
    let mut inserted = [None; 2];
    for (theirs, h) in &all {
        let (me, other) = (usize::from(*theirs), usize::from(!*theirs));
        if end[other] > h.at.start {
            return None;
        }
        if h.at.is_empty() {
            if inserted[other] == Some(h.at.start) {
                return None;
            }
            inserted[me] = Some(h.at.start);
        }
        end[me] = end[me].max(h.at.end);
        out.extend(b[done..h.at.start].iter().copied());
        out.extend(h.new.iter().copied());
        done = h.at.end;
    }
    out.extend(b[done..].iter().copied());
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_meet() {
        let base = "a\nb\nc\nd\n";
        assert_eq!(
            lines(base, "A\nb\nc\nd\n", "a\nb\nc\nD\n").unwrap(),
            "A\nb\nc\nD\n"
        );
        // 이웃한 줄
        assert_eq!(
            lines(base, "a\nB\nc\nd\n", "a\nb\nC\nd\n").unwrap(),
            "a\nB\nC\nd\n"
        );
        // 바꾼 줄의 앞뒤에 끼워 넣기
        assert_eq!(
            lines(base, "a\nB\nc\nd\n", "a\nb\nx\nc\nd\n").unwrap(),
            "a\nB\nx\nc\nd\n"
        );
        assert_eq!(
            lines(base, "a\nB\nc\nd\n", "a\nx\nb\nc\nd\n").unwrap(),
            "a\nx\nB\nc\nd\n"
        );
        // 같은 변경은 한 번만
        assert_eq!(
            lines(base, "a\nX\nc\nd\n", "a\nX\nc\nD\n").unwrap(),
            "a\nX\nc\nD\n"
        );
        // 같은 줄, 지운 줄, 같은 자리 끼워 넣기
        assert!(lines(base, "a\nX\nc\nd\n", "a\nY\nc\nd\n").is_none());
        assert!(lines(base, "a\nd\n", "a\nb\nC\nd\n").is_none());
        assert!(lines(base, "a\nx\nb\nc\nd\n", "a\ny\nb\nc\nd\n").is_none());
        // 지운 범위 안에 끼워 넣기
        assert!(lines(base, "a\nd\n", "a\nb\nx\nc\nd\n").is_none());
        // 파일 끝
        assert_eq!(lines("a\n", "a\nb\n", "A\n").unwrap(), "A\nb\n");
    }

    #[test]
    fn whole_documents() {
        let d = |list: &[(&str, &str)]| -> Docs {
            list.iter()
                .map(|(p, t)| (p.to_string(), t.to_string()))
                .collect()
        };
        let base = d(&[("/a.md", "a\n"), ("/b.md", "b\n"), ("/c.md", "c\n")]);
        let ours = d(&[("/a.md", "A\n"), ("/b.md", "b\n"), ("/c.md", "c\n")]);
        let theirs = d(&[("/a.md", "a\n"), ("/c.md", "c\n"), ("/d.md", "d\n")]);
        let want = d(&[("/a.md", "A\n"), ("/c.md", "c\n"), ("/d.md", "d\n")]);
        assert_eq!(docs(&base, &ours, &theirs).unwrap(), want);
        // 한쪽은 고치고 한쪽은 지웠다
        assert!(docs(&base, &ours, &d(&[("/b.md", "b\n"), ("/c.md", "c\n")])).is_none());
        // 같은 이름으로 다르게 만들었다
        let mut mine = base.clone();
        mine.insert("/d.md".into(), "x\n".into());
        assert!(docs(&base, &mine, &theirs).is_none());
    }
}
