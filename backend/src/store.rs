use std::sync::{Mutex, MutexGuard, OnceLock};

use crate::config::CONFIG;
use crate::docs::repo::{Repo, Result};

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
/// 파일이 있는지 확인한 뒤 커밋하기 전에 그 파일이 지워지지 않게 한다
pub fn write_lock() -> MutexGuard<'static, ()> {
    WRITE.lock().unwrap_or_else(|e| e.into_inner())
}
