//! 폴더를 읽어 검사기에 넘긴다. 링크를 따라가지 않고, 일반 파일이 아닌 것은 열지 않는다
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::check::{self, Docs, Files};
use super::paths::{self, MAX_BYTES, MAX_DEPTH};

/// 폴더 하나의 파일과 폴더 수
pub const MAX_ENTRIES: usize = 5000;
/// 폴더 하나의 전체 크기
pub const MAX_TOTAL: usize = 50 * 1024 * 1024;

/// 폴더 하나를 통째로 검사한다
pub fn check_dir(
    dir: &Path,
    base: Option<&Docs>,
    has_file: &dyn Fn(&str) -> bool,
) -> io::Result<Result<Docs, Vec<String>>> {
    let (files, mut errors) = scan(dir)?;
    Ok(match check::check(&files, base, has_file) {
        Ok(docs) if errors.is_empty() => Ok(docs),
        Ok(_) => Err(errors),
        Err(more) => {
            errors.extend(more);
            Err(errors)
        }
    })
}

pub fn scan(dir: &Path) -> io::Result<(Files, Vec<String>)> {
    let mut files = Files::new();
    let mut errors = vec![];
    let mut left = Left {
        entries: MAX_ENTRIES,
        bytes: MAX_TOTAL,
    };
    if !walk(dir, "", 1, &mut files, &mut errors, &mut left)? {
        errors.push(format!(
            "문서가 너무 많거나 커요 (파일과 폴더 {MAX_ENTRIES}개, 모두 {}MB 까지)",
            MAX_TOTAL / 1024 / 1024
        ));
    }
    Ok((files, errors))
}

struct Left {
    entries: usize,
    bytes: usize,
}

/// 한도를 넘으면 읽기를 그만두고 false
fn walk(
    dir: &Path,
    prefix: &str,
    depth: usize,
    files: &mut Files,
    errors: &mut Vec<String>,
    left: &mut Left,
) -> io::Result<bool> {
    let mut entries = fs::read_dir(dir)?
        .take(left.entries + 1)
        .collect::<io::Result<Vec<_>>>()?;
    if entries.len() > left.entries {
        return Ok(false);
    }
    left.entries -= entries.len();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let Some(name) = e.file_name().to_str().map(String::from) else {
            errors.push(format!("{prefix}/: 이름이 UTF-8 글자가 아닌 항목이 있어요"));
            continue;
        };
        let path = format!("{prefix}/{name}");
        let full = e.path();
        let meta = fs::symlink_metadata(&full)?;
        if meta.is_symlink() {
            errors.push(format!("{path}: 심볼릭 링크는 쓸 수 없어요"));
        } else if meta.is_dir() {
            if let Some(why) = paths::name_error(&name) {
                errors.push(format!("{path}: {why}"));
            } else if depth >= MAX_DEPTH {
                errors.push(format!(
                    "{path}: 폴더가 너무 깊어요 (파일 이름까지 {MAX_DEPTH}칸)"
                ));
            } else if !walk(&full, &path, depth + 1, files, errors, left)? {
                return Ok(false);
            }
        } else if !meta.is_file() {
            errors.push(format!("{path}: 일반 파일이 아니에요"));
        } else if meta.nlink() > 1 {
            errors.push(format!("{path}: 하드 링크는 쓸 수 없어요"));
        } else if let Err(why) = paths::normalize(&path) {
            errors.push(format!("{path}: {why}"));
        } else {
            // 넘친 파일도 끝까지 읽지 않는다. 한 바이트 더 읽으면 검사기가 크기 오류를 낸다
            let mut bytes = vec![];
            File::open(&full)?
                .take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)?;
            if bytes.len() > left.bytes {
                return Ok(false);
            }
            left.bytes -= bytes.len();
            files.insert(path, bytes);
        }
    }
    Ok(true)
}
