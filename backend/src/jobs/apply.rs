//! 작업 결과를 원본에 반영하고 되돌린다
use crate::docs::check::{self, Docs, Files, Known};
use crate::docs::mix;
use crate::docs::paths::Kind;
use crate::docs::repo::{Author, Error};
use crate::docs::{Body, Object, id_of, parse};
use crate::jobs::table::{self, Job};
use crate::notices::mentions::Change;
use crate::store;

pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const TRIES: usize = 5;

pub fn to_files(docs: &Docs) -> Files {
    docs.iter()
        .map(|(p, t)| (p.clone(), t.clone().into_bytes()))
        .collect()
}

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

/// 문서의 id 는 앞에서 확인했으므로 여기서는 형식과 링크, 파일만 다시 본다.
/// 지금 문서를 견줄 대상으로 주면, 합치거나 되돌려 들어온 항목의 id 를 없던 id 로 여겨 거부한다
fn recheck(docs: &Docs, known: &Known) -> std::result::Result<Docs, Vec<String>> {
    check::check(&to_files(docs), None, known)
}

/// 이 블럭이 있는 문서와 그 내용
fn block(docs: &Docs, id: &str) -> Option<(String, Object)> {
    docs.iter()
        .filter(|(p, text)| Kind::of(p) == Some(Kind::Page) && text.contains(id))
        .find_map(|(p, text)| {
            let found = parse(Kind::Page, text).ok()?;
            let b = found.items().iter().find(|b| id_of(b) == Some(id))?;
            Some((p.clone(), b.clone()))
        })
}

/// 요청을 적은 블럭을 뺀다. 그 블럭에 다른 글을 썼으면 남긴다
fn without_request(before: &Docs, docs: &mut Docs, id: &str) {
    let (Some((_, was)), Some((path, now))) = (block(before, id), block(docs, id)) else {
        return;
    };
    if was == now
        && let Some(text) = docs.get_mut(&path)
        && let Ok(found) = parse(Kind::Page, text)
        && let Body::Page(mut page) = found.body
    {
        page.blocks.retain(|b| id_of(b) != Some(id));
        *text = page.to_text();
    }
}

/// `base` 에서 나온 `result` 를 지금 문서에 합쳐 커밋한다
pub fn apply(job: &Job, base: Option<&str>, before: &Docs, result: &Docs) -> Result<Applied> {
    let writer = store::writer()?;
    let known = store::known()?;
    let message = format!("{}\n\n{}", table::title(&job.prompt), mark(job.id));
    for _ in 0..TRIES {
        let now = writer.snapshot().map_err(|e| e.to_string())?;
        let mut kept = 0;
        let mut next = if now.commit.as_deref() == base {
            result.clone()
        } else {
            let ours = now.to_docs();
            let Some(m) = mix::mix(before, &ours, result) else {
                return Ok(Applied::Conflict);
            };
            kept = m.kept;
            if m.docs == ours {
                return Ok(Applied::Conflict);
            }
            m.docs
        };
        if let Some(id) = &job.block {
            without_request(before, &mut next, id);
        }
        let docs = match recheck(&next, &known) {
            Ok(d) => d,
            Err(errors) => {
                tracing::warn!("job {} does not fit: {}", job.id, errors.join(" / "));
                return Ok(Applied::Conflict);
            }
        };
        let change = Change::By(job.user);
        match writer.commit(
            now.commit.as_deref(),
            &docs,
            Author::Claude,
            &message,
            change,
        ) {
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
    let after = repo.snapshot_at(commit).map_err(git)?;
    // 이 형식이 아닌 때의 커밋은 거꾸로 합칠 수 없다
    if !after.other.is_empty() {
        return Ok(Reverted::Nothing);
    }
    let after = after.to_docs();
    let before = match repo.parent(commit).map_err(git)? {
        Some(p) => repo.snapshot_at(&p).map_err(git)?.to_docs(),
        None => Docs::new(),
    };
    let known = store::known()?;
    let message = format!("되돌리기: {}\n\n{}", table::title(&job.prompt), mark(id));
    for _ in 0..TRIES {
        let now = writer.snapshot().map_err(git)?;
        let next = match mix::mix(&after, &now.to_docs(), &before) {
            Some(m) if m.kept == 0 => m.docs,
            _ => return Ok(Reverted::Later),
        };
        let docs = match recheck(&next, &known) {
            Ok(d) => d,
            Err(errors) => {
                tracing::warn!("revert {id} refused: {}", errors.join(" / "));
                let all = Known {
                    files: check::files_in(&next),
                    users: known.users,
                };
                let only_files = recheck(&next, &all).is_ok();
                return Ok(if only_files {
                    Reverted::FileGone
                } else {
                    Reverted::Mismatch
                });
            }
        };
        match writer.commit(
            now.commit.as_deref(),
            &docs,
            Author::Manual,
            &message,
            Change::Back,
        ) {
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
