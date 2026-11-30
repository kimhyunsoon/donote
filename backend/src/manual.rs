//! 수동 수정 하나를 검사하고 커밋 하나로 남긴다
use std::collections::HashSet;

use serde_json::{Value, json};

use crate::docs::check::{self, Files};
use crate::docs::library::Doc;
use crate::docs::repo::{Author, Error};
use crate::{files, store};

const TRIES: usize = 5;

pub enum Outcome {
    /// 새 rev. 그사이 다른 커밋이 이 문서를 바꿨으면 None 이고 화면이 다시 불러온다
    Saved(Option<String>),
    Missing,
    /// 화면이 보던 내용이 아니다
    Changed,
    Refused(&'static str),
    /// 저장소 전체가 검사를 통과하지 못했다
    Invalid(Vec<String>),
    Busy,
}

pub struct Change {
    pub text: String,
    pub message: String,
}

/// `change` 는 다른 문서만 바뀌어 다시 시도할 때 여러 번 불린다
pub fn apply(
    path: &str,
    rev: &str,
    change: impl Fn(&Doc) -> Result<Change, &'static str>,
) -> Result<Outcome, Box<dyn std::error::Error + Send + Sync>> {
    let _guard = store::write_lock();
    let repo = store::repo();
    let known: HashSet<String> = files::ids()?;
    for _ in 0..TRIES {
        let now = repo.snapshot().map_err(|e| e.to_string())?;
        let Some(doc) = now.docs.get(path) else {
            return Ok(Outcome::Missing);
        };
        if doc.rev != rev {
            return Ok(Outcome::Changed);
        }
        let Change { text, message } = match change(doc) {
            Ok(c) => c,
            Err(why) => return Ok(Outcome::Refused(why)),
        };
        let base = now.to_docs();
        let mut next: Files = base
            .iter()
            .map(|(p, t)| (p.clone(), t.clone().into_bytes()))
            .collect();
        next.insert(path.to_string(), text.into_bytes());
        let docs = match check::check(&next, Some(&base), &|id| known.contains(id)) {
            Ok(d) => d,
            Err(errors) => return Ok(Outcome::Invalid(errors)),
        };
        match repo.commit(now.commit.as_deref(), &docs, Author::Manual, &message) {
            Ok(_) => {}
            Err(Error::Stale) => continue,
            Err(e) => return Err(e.to_string().into()),
        }
        let after = repo.snapshot().map_err(|e| e.to_string())?;
        let rev = after
            .docs
            .get(path)
            .filter(|d| docs.get(path) == Some(&d.text))
            .map(|d| d.rev.clone());
        return Ok(Outcome::Saved(rev));
    }
    Ok(Outcome::Busy)
}

impl Outcome {
    pub fn status(&self) -> u16 {
        match self {
            Outcome::Saved(_) => 200,
            Outcome::Missing => 404,
            Outcome::Changed => 409,
            Outcome::Refused(_) => 400,
            Outcome::Invalid(_) => 422,
            Outcome::Busy => 503,
        }
    }

    pub fn body(&self) -> Value {
        match self {
            Outcome::Saved(rev) => json!({ "rev": rev }),
            Outcome::Missing => json!({ "error": "not_found" }),
            Outcome::Changed => json!({ "error": "changed" }),
            Outcome::Refused(why) => json!({ "error": why }),
            Outcome::Invalid(_) => json!({ "error": "invalid_documents" }),
            Outcome::Busy => json!({ "error": "busy" }),
        }
    }
}
