//! 작업 결과를 원본에 반영하고 되돌린다
use std::collections::{BTreeSet, HashSet};

use crate::docs::check::{self, Changes, Docs, Known};
use crate::docs::library::Snapshot;
use crate::docs::paths::Kind;
use crate::docs::repo::{Author, Error};
use crate::docs::{Body, Object, id_of, item_prefix, parse};
use crate::docs::{mix, owner};
use crate::jobs::table::{self, Job};
use crate::notices::mentions::Change;
use crate::store;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const TRIES: usize = 5;

/// 커밋 본문의 마지막 줄. 커밋과 작업을 잇는다
pub fn mark(job: i64) -> String {
    format!("작업 {job}")
}

pub enum Applied {
    /// 이미 같은 내용이면 커밋이 없다. kept 는 그사이 고친 것을 남긴 곳의 수
    Saved { commit: Option<String>, kept: usize },
    /// 그사이 바뀐 것과 맞지 않는다. 원본은 그대로다
    Conflict,
}

/// 바꾼 문서를 저장할 모양으로 다시 쓰고 저장소 전체를 검사한다. 문서의 id 는 앞에서 확인했으므로
/// 여기서는 형식과 링크, 파일만 다시 본다. 통과하면 저장할 문서와 바꾼 경로
fn settle(
    now: &Snapshot,
    changes: Changes,
    known: &Known,
) -> std::result::Result<(Snapshot, BTreeSet<String>), (Snapshot, Vec<String>)> {
    let next = now.with(changes.clone());
    let mut taken: Option<HashSet<String>> = None;
    let mut tidy = vec![];
    for (path, text) in &changes {
        let (Some(text), Some(kind)) = (text, Kind::of(path)) else {
            continue;
        };
        let Ok(mut parsed) = parse(kind, text) else {
            continue;
        };
        if parsed.items().iter().any(|i| id_of(i).is_none()) {
            let prefix = item_prefix(kind);
            let taken = taken.get_or_insert_with(|| ids(&next));
            for item in parsed.items_mut().iter_mut().filter(|i| id_of(i).is_none()) {
                item.shift_insert(0, "id".into(), check::new_id(prefix, taken).into());
            }
        }
        let out = parsed.to_text();
        if out != *text {
            tidy.push((path.clone(), Some(out)));
        }
    }
    let next = if tidy.is_empty() {
        next
    } else {
        next.with(tidy)
    };
    let problems = next.problems(known);
    if !problems.is_empty() {
        return Err((next, problems));
    }
    Ok((next, changes.into_keys().collect()))
}

fn ids(s: &Snapshot) -> HashSet<String> {
    s.docs
        .values()
        .filter_map(|d| d.parsed.as_ref().ok())
        .flat_map(|p| p.items())
        .filter_map(id_of)
        .map(String::from)
        .collect()
}

/// 이 블럭이 있는 문서와 그 내용
fn block(s: &Snapshot, id: &str) -> Option<(String, Object)> {
    s.docs
        .iter()
        .filter(|(p, d)| Kind::of(p) == Some(Kind::Page) && d.text.contains(id))
        .find_map(|(p, d)| {
            let b = d.page()?.blocks.iter().find(|b| id_of(b) == Some(id))?;
            Some((p.clone(), b.clone()))
        })
}

/// 요청을 적은 블럭을 뺀 페이지. 그 블럭에 다른 글을 썼으면 None
fn without_request(before: &Snapshot, next: &Snapshot, id: &str) -> Option<(String, String)> {
    let ((_, was), (path, now)) = (block(before, id)?, block(next, id)?);
    if was != now {
        return None;
    }
    let found = parse(Kind::Page, &next.docs.get(&path)?.text).ok()?;
    let Body::Page(mut page) = found.body else {
        return None;
    };
    page.blocks.retain(|b| id_of(b) != Some(id));
    Some((path, page.to_text()))
}

/// 세 쪽에서 `paths` 의 문서만. 나머지는 세 쪽이 같아 합칠 것이 없다
fn pick(s: &Snapshot, paths: &BTreeSet<String>) -> Docs {
    paths
        .iter()
        .filter_map(|p| Some((p.clone(), s.docs.get(p)?.text.clone())))
        .collect()
}

/// `base` 에서 바꾼 `result` 를 지금 문서에 합쳐 커밋한다
pub fn apply(job: &Job, base: &Snapshot, result: &Changes) -> Result<Applied> {
    let writer = store::writer()?;
    let known = store::known()?;
    let message = format!("{}\n\n{}", table::title(&job.prompt), mark(job.id));
    for _ in 0..TRIES {
        let now = writer.snapshot().map_err(|e| e.to_string())?;
        let mut kept = 0;
        let mut changes = if now.commit == base.commit {
            result.clone()
        } else {
            let mut paths = base.differ_from(&now);
            paths.extend(result.keys().cloned());
            let mut theirs = pick(base, &paths);
            for (p, text) in result {
                match text {
                    Some(t) => theirs.insert(p.clone(), t.clone()),
                    None => theirs.remove(p),
                };
            }
            let ours = pick(&now, &paths);
            let Some(m) = mix::mix(&pick(base, &paths), &ours, &theirs) else {
                return Ok(Applied::Conflict);
            };
            kept = m.kept;
            if m.docs == ours {
                return Ok(Applied::Conflict);
            }
            paths
                .into_iter()
                .map(|p| {
                    let text = m.docs.get(&p).cloned();
                    (p, text)
                })
                .collect()
        };
        if let Some(id) = &job.block
            && let Some((path, text)) = without_request(base, &now.with(changes.clone()), id)
        {
            changes.insert(path, Some(text));
        }
        owner::stamp(&now, changes.iter_mut(), job.user);
        let (next, paths) = match settle(&now, changes, &known) {
            Ok(n) => n,
            Err((_, errors)) => {
                tracing::warn!("job {} does not fit: {}", job.id, errors.join(" / "));
                return Ok(Applied::Conflict);
            }
        };
        let change = Change::By(job.user);
        match writer.commit_changes(&next, &paths, Author::Claude, &message, change) {
            Ok(commit) => return Ok(Applied::Saved { commit, kept }),
            Err(Error::Stale) => continue,
            Err(e) => return Err(e.to_string().into()),
        }
    }
    Ok(Applied::Conflict)
}

pub enum Reverted {
    Done,
    /// 되돌릴 것이 없는 작업
    Nothing,
    /// 뒤에 같은 부분이 바뀌었다
    Later,
    /// 되돌릴 내용이 지운 파일을 가리킨다
    FileGone,
    /// 되돌린 결과가 검사를 통과하지 못한다
    Mismatch,
    Busy,
}

/// 작업의 커밋만 거꾸로 합쳐 새 커밋을 만든다
pub fn revert(id: i64) -> Result<Reverted> {
    let writer = store::writer()?;
    let repo = store::repo();
    let Some(job) = table::get(id)? else {
        return Ok(Reverted::Nothing);
    };
    let Some(commit) = job.commit.as_deref().filter(|_| job.status == "done") else {
        return Ok(Reverted::Nothing);
    };
    let git = |e: Error| e.to_string();
    let now = writer.snapshot().map_err(git)?;
    let after = repo.snapshot_near(&now, commit).map_err(git)?;
    // 이 형식이 아닌 때의 커밋은 거꾸로 합칠 수 없다
    if !after.other.is_empty() {
        return Ok(Reverted::Nothing);
    }
    let before = match repo.parent(commit).map_err(git)? {
        Some(p) => repo.snapshot_near(&after, &p).map_err(git)?,
        None => Snapshot::empty(),
    };
    let known = store::known()?;
    let message = format!("되돌리기: {}\n\n{}", table::title(&job.prompt), mark(id));
    for _ in 0..TRIES {
        let now = writer.snapshot().map_err(git)?;
        let mut paths = after.differ_from(&now);
        paths.extend(before.differ_from(&after));
        let ours = pick(&now, &paths);
        let changes: Changes = match mix::mix(&pick(&after, &paths), &ours, &pick(&before, &paths))
        {
            Some(m) if m.kept == 0 => paths
                .into_iter()
                .map(|p| {
                    let text = m.docs.get(&p).cloned();
                    (p, text)
                })
                .collect(),
            _ => return Ok(Reverted::Later),
        };
        let (next, paths) = match settle(&now, changes, &known) {
            Ok(n) => n,
            Err((next, errors)) => {
                tracing::warn!("revert {id} refused: {}", errors.join(" / "));
                let all = Known {
                    files: next.docs.values().flat_map(|d| d.files()).collect(),
                    users: known.users,
                };
                return Ok(if next.problems(&all).is_empty() {
                    Reverted::FileGone
                } else {
                    Reverted::Mismatch
                });
            }
        };
        match writer.commit_changes(&next, &paths, Author::Manual, &message, Change::Back) {
            Ok(_) => {
                table::reverted(id)?;
                return Ok(Reverted::Done);
            }
            Err(Error::Stale) => continue,
            Err(e) => return Err(e.to_string().into()),
        }
    }
    Ok(Reverted::Busy)
}
