//! 화면의 편집 한 묶음을 검사해 남긴다
use std::sync::Arc;

use serde_json::{Value, json};

use crate::docs::edit::{Draft, Refused};
use crate::docs::library::Snapshot;
use crate::docs::repo::{Author, Error as Git};
use crate::docs::{notice, owner};
use crate::notices::mentions::{self, Change};
use crate::{files, pending, socket, store};

type Error = Box<dyn std::error::Error + Send + Sync>;

const TRIES: usize = 5;

/// 저장하기 전과 뒤의 문서
pub struct Saved {
    pub before: Arc<Snapshot>,
    pub after: Arc<Snapshot>,
}

pub enum Outcome {
    Saved(Box<Saved>),
    Refused(Refused),
    /// 저장소 전체가 검사를 통과하지 못했다
    Invalid(Vec<String>),
    /// 문서가 아닌 파일이 섞여 있어 쓸 수 없다
    Locked,
    Busy,
}

/// 묶음은 모두 저장되거나 모두 저장되지 않는다.
/// 다른 페이지로 옮기는 묶음(`commit`)은 쌓인 편집과 섞지 않고 바로 커밋한다.
/// 저장한 뒤 `tab` 을 뺀 화면에 알린다. `user` 는 고친 사용자다
pub fn apply(
    commit: bool,
    tab: Option<&str>,
    user: Option<i64>,
    change: impl Fn(&mut Draft) -> Result<(), Refused>,
) -> Result<Outcome, Error> {
    let lock = store::write_lock();
    let known = store::known()?;
    for _ in 0..TRIES {
        if commit {
            pending::flush(&lock)?;
        }
        let now = pending::current()?;
        if !now.other.is_empty() {
            return Ok(Outcome::Locked);
        }
        let mut draft = Draft::new(&now);
        let mut changes = match change(&mut draft).and_then(|()| draft.finish()) {
            Ok(c) => c,
            Err(r) => return Ok(Outcome::Refused(r)),
        };
        owner::stamp(&now, changes.iter_mut().map(|(p, t)| (&*p, t)), user);
        let paths: Vec<String> = changes.iter().map(|c| c.0.clone()).collect();
        let next = Arc::new(now.with(changes));
        let missing = next.missing_files(paths.iter(), &known);
        if !missing.is_empty() {
            return Ok(Outcome::Refused(Refused::NoFile(missing)));
        }
        let problems = next.problems(&known);
        if !problems.is_empty() {
            return Ok(Outcome::Invalid(problems));
        }
        if !commit {
            pending::save(&lock, &next, &paths)?;
            tell(&now, &next, tab, user);
            return Ok(saved(now, next));
        }
        // 남긴 편집을 막 커밋했으므로 `now` 는 지금 커밋 그대로다
        let message = pending::message(&now, &next);
        let paths = next.differ_from(&now);
        match store::repo().commit_changes(&next, &paths, Author::Manual, &message) {
            Ok(_) => {
                tell(&now, &next, tab, user);
                return Ok(saved(now, next));
            }
            Err(Git::Stale) => continue,
            Err(e) => return Err(e.to_string().into()),
        }
    }
    Ok(Outcome::Busy)
}

/// 알리지 못해도 저장은 한 것이다
fn tell(before: &Snapshot, after: &Snapshot, tab: Option<&str>, user: Option<i64>) {
    socket::notify(tab, &notice::between(before, after));
    if let Err(e) = files::reused(after) {
        tracing::error!("files: {e}");
    }
    if let Err(e) = mentions::saved(before, after, Change::By(user)) {
        tracing::error!("mentions: {e}");
    }
}

fn saved(before: Arc<Snapshot>, after: Arc<Snapshot>) -> Outcome {
    Outcome::Saved(Box::new(Saved { before, after }))
}

impl Outcome {
    pub fn status(&self) -> u16 {
        match self {
            Outcome::Saved(_) => 200,
            Outcome::Refused(Refused::Missing) => 404,
            Outcome::Refused(Refused::Changed(_) | Refused::Referenced(_)) => 409,
            Outcome::Refused(Refused::Bad(_)) => 400,
            Outcome::Invalid(_) | Outcome::Refused(Refused::NoFile(_)) => 422,
            Outcome::Locked | Outcome::Busy => 503,
        }
    }

    pub fn body(&self) -> Value {
        match self {
            Outcome::Saved(_) => json!({ "ok": true }),
            Outcome::Refused(Refused::Missing) => json!({ "error": "not_found" }),
            Outcome::Refused(Refused::Changed(now)) => {
                let mut v = now.clone();
                v["error"] = json!("changed");
                v
            }
            Outcome::Refused(Refused::Referenced(pages)) => {
                json!({ "error": "referenced", "pages": pages })
            }
            Outcome::Refused(Refused::NoFile(files)) => {
                json!({ "error": "missing_files", "files": files })
            }
            Outcome::Refused(Refused::Bad(_)) => json!({ "error": "invalid_request" }),
            Outcome::Invalid(_) => json!({ "error": "invalid_documents" }),
            Outcome::Locked => json!({ "error": "locked" }),
            Outcome::Busy => json!({ "error": "busy" }),
        }
    }
}
