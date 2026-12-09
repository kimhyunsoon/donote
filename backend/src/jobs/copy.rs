//! 실행기와 함께 보는 문서 사본. 실행기가 쉬는 동안에만 만진다
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{MetadataExt, lchown};
use std::path::{Path, PathBuf};

use crate::config::CONFIG;
use crate::files;

pub fn dir() -> PathBuf {
    Path::new(&CONFIG.work_dir).join("docs")
}

/// 첨부한 파일을 두는 폴더
pub const FILES: &str = "files";

/// 요청에 첨부해 내용을 볼 수 있는 파일
#[derive(Clone)]
pub struct Attached {
    pub id: String,
    pub ext: String,
}

impl Attached {
    pub fn path(&self) -> String {
        format!("{FILES}/{}.{}", self.id, self.ext)
    }
}

/// 실행기는 다른 사용자라 작업 폴더의 주인에게 맞춘다
fn own(p: &Path) -> io::Result<()> {
    let owner = Path::new(&CONFIG.work_dir).metadata()?;
    let now = p.symlink_metadata()?;
    if (now.uid(), now.gid()) == (owner.uid(), owner.gid()) {
        return Ok(());
    }
    lchown(p, Some(owner.uid()), Some(owner.gid()))
}

fn drop_at(at: &Path) -> io::Result<()> {
    match at.symlink_metadata() {
        Ok(m) if m.is_dir() => fs::remove_dir_all(at),
        Ok(_) => fs::remove_file(at),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

/// 첨부한 파일을 사본에 둔다
pub fn attach(list: &[Attached]) -> io::Result<()> {
    detach()?;
    if list.is_empty() {
        return Ok(());
    }
    let base = dir().join(FILES);
    fs::create_dir(&base)?;
    own(&base)?;
    for f in list {
        let at = dir().join(f.path());
        let mut from = File::open(files::dir().join(&f.id))?;
        let mut to = OpenOptions::new().write(true).create_new(true).open(&at)?;
        io::copy(&mut from, &mut to)?;
        own(&at)?;
    }
    Ok(())
}

pub fn detach() -> io::Result<()> {
    drop_at(&dir().join(FILES))
}

/// 사본을 비우고 이 문서들만 둔다
/// 경로와 글
pub fn fill<'a>(docs: impl Iterator<Item = (&'a str, &'a str)>) -> io::Result<()> {
    let root = Path::new(&CONFIG.work_dir);
    fs::create_dir_all(root)?;
    clear()?;
    let base = dir();
    fs::create_dir(&base)?;
    own(&base)?;
    for (path, text) in docs {
        let mut at = base.clone();
        let mut names: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let Some(name) = names.pop() else { continue };
        for n in names {
            at.push(n);
            match fs::create_dir(&at) {
                Ok(()) => own(&at)?,
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        at.push(name);
        let mut f: File = OpenOptions::new().write(true).create_new(true).open(&at)?;
        f.write_all(text.as_bytes())?;
        own(&at)?;
    }
    Ok(())
}

pub fn clear() -> io::Result<()> {
    drop_at(&dir())
}

/// 문서 하나를 지운다. 없었으면 false. `path` 는 확인한 경로여야 한다
pub fn remove(path: &str) -> io::Result<bool> {
    let mut at = dir();
    let names: Vec<&str> = path[1..].split('/').collect();
    for (i, n) in names.iter().enumerate() {
        at.push(n);
        let meta = match at.symlink_metadata() {
            Ok(m) => m,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
            Err(e) => return Err(e),
        };
        // 링크를 따라가지 않는다
        if i + 1 < names.len() && !meta.is_dir() {
            return Ok(false);
        }
        if i + 1 == names.len() && !meta.is_dir() {
            fs::remove_file(&at)?;
            return Ok(true);
        }
    }
    Ok(false)
}
