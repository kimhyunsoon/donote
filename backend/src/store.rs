//! 문서 저장소와 쓰기 잠금
use std::collections::{BTreeSet, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use crate::config::CONFIG;
use crate::core::db;
use crate::docs::check::Known;
use crate::docs::library::Snapshot;
use crate::docs::notice;
use crate::docs::repo::{Author, Repo, Result};
use crate::notices::mentions::{self, Change};
use crate::{files, pending, socket};

type Error = Box<dyn std::error::Error + Send + Sync>;

static REPO: OnceLock<Repo> = OnceLock::new();
static WRITE: Mutex<()> = Mutex::new(());

pub fn open() -> Result<()> {
    let repo = Repo::open(format!("{}/docs", CONFIG.data_dir))?;
    let _ = REPO.set(repo);
    Ok(())
}

/// 문서 저장소. 기동할 때 열어 두므로 요청을 처리하는 동안에는 항상 있다
pub fn repo() -> &'static Repo {
    REPO.get().expect("docs repo is not open")
}

/// 문서를 쓰는 일과 파일을 지우는 일은 한 번에 하나씩 한다.
/// 파일이 있는지 확인한 뒤 저장하기 전에 그 파일이 지워지지 않게 한다
pub struct Lock(#[allow(dead_code)] MutexGuard<'static, ()>);

pub fn write_lock() -> Lock {
    Lock(WRITE.lock().unwrap_or_else(|e| e.into_inner()))
}

/// 커밋을 만드는 자리. 쌓인 편집을 먼저 커밋한 뒤에만 얻는다
pub struct Writer {
    _lock: Lock,
}

pub fn writer() -> std::result::Result<Writer, Error> {
    let lock = write_lock();
    pending::flush(&lock)?;
    Ok(Writer { _lock: lock })
}

impl Writer {
    pub fn snapshot(&self) -> Result<Arc<Snapshot>> {
        repo().snapshot()
    }

    /// `next` 가 `paths` 에서만 지금 문서와 다를 때 그 문서만 커밋한다
    pub fn commit_changes(
        &self,
        next: &Snapshot,
        paths: &BTreeSet<String>,
        author: Author,
        message: &str,
        change: Change,
    ) -> Result<Option<String>> {
        let before = repo().snapshot()?;
        let done = repo().commit_changes(next, paths, author, message)?;
        if done.is_some() {
            tell(&before, change)?;
        }
        Ok(done)
    }
}

/// 커밋한 것을 화면과 파일, 멘션에 알린다
fn tell(before: &Snapshot, change: Change) -> Result<()> {
    let after = repo().snapshot()?;
    socket::notify(None, &notice::between(before, &after));
    if let Err(e) = files::reused(&after) {
        tracing::error!("files: {e}");
    }
    if let Err(e) = mentions::saved(before, &after, change) {
        tracing::error!("mentions: {e}");
    }
    Ok(())
}

/// 지금 문서가 가리킬 수 있는 파일과 사용자
pub fn known() -> db::Result<Known> {
    let rows = db::all(&db::conn(), "SELECT id FROM users", &[])?;
    let users: HashSet<i64> = rows.iter().filter_map(|r| db::int(r, "id")).collect();
    Ok(Known {
        files: files::ids()?,
        users,
    })
}
