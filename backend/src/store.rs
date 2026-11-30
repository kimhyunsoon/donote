use std::sync::OnceLock;

use crate::config::CONFIG;
use crate::docs::repo::{Repo, Result};

static REPO: OnceLock<Repo> = OnceLock::new();

pub fn open() -> Result<()> {
    let repo = Repo::open(format!("{}/docs", CONFIG.data_dir))?;
    let _ = REPO.set(repo);
    Ok(())
}

/// 문서 저장소. 기동할 때 열어 두므로 요청을 처리하는 동안에는 항상 있다
pub fn repo() -> &'static Repo {
    REPO.get().expect("docs repo is not open")
}
