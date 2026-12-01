//! 옛 형식의 문서 저장소를 새 형식으로 바꾼다.
//!   donote-convert <데이터 폴더>           바꿔 보고 전후를 견준 결과만 보여 준다
//!   donote-convert <데이터 폴더> --apply   견준 결과가 같을 때만 커밋한다
use std::path::Path;
use std::process::ExitCode;

use donote_backend::convert::{self, compare};
use donote_backend::core::db;
use donote_backend::docs::repo::Repo;
use donote_backend::{docs, store};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (dir, apply) = match args.as_slice() {
        [dir] => (dir, false),
        [dir, flag] if flag == "--apply" => (dir, true),
        _ => {
            eprintln!("사용법: donote-convert <데이터 폴더> [--apply]");
            return ExitCode::from(2);
        }
    };
    match run(Path::new(dir), apply) {
        Ok(()) => ExitCode::SUCCESS,
        Err(list) => {
            for e in list {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run(dir: &Path, apply: bool) -> Result<(), Vec<String>> {
    let one = |e: String| vec![e];
    let at = dir.join("docs");
    if !at.join(".git").exists() {
        return Err(one("문서 저장소가 없어요".into()));
    }
    let database = dir.join("donote.db");
    if !database.exists() {
        return Err(one("데이터베이스가 없어요".into()));
    }
    db::open(&database.to_string_lossy()).map_err(|e| one(e.to_string()))?;
    let known = store::known().map_err(|e| one(e.to_string()))?;
    let repo = Repo::open(&at).map_err(|e| one(e.to_string()))?;
    let Some(head) = repo.head().map_err(|e| one(e.to_string()))? else {
        println!("커밋이 없어 바꿀 것이 없어요");
        return Ok(());
    };
    let tree = repo.read(&head).map_err(|e| one(e.to_string()))?;
    if !tree.is_empty() && tree.keys().all(|p| docs::paths::split(p).is_some()) {
        println!("이미 새 형식이에요");
        return Ok(());
    }
    let old = convert::read(&tree)?;
    let new = convert::convert(&old, &known)?;
    let report = compare::compare(&tree, &new);
    for (path, counts) in &report.counts {
        println!("{path} → {}", new.pages[path]);
        for (k, n) in counts {
            println!("  {k}: {n}");
        }
    }
    println!("새 문서 {}개", new.docs.len());
    for p in new.docs.keys() {
        println!("  {p}");
    }
    println!("다른 곳 {}개", report.problems.len());
    if !report.problems.is_empty() {
        return Err(report.problems);
    }
    if !apply {
        return Ok(());
    }
    let done = repo
        .replace(&head, &new.docs, "문서를 페이지와 표 형식으로 바꿈")
        .map_err(|e| one(e.to_string()))?;
    println!("커밋 {}", done.unwrap_or_default());
    Ok(())
}
