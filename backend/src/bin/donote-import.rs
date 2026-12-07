//! 준비한 문서와 파일을 데이터 폴더에 넣는다. 백엔드를 끈 채로 돌린다.
//!   donote-import <데이터 폴더> <준비한 폴더>           검사하고 개수만 보여 준다
//!   donote-import <데이터 폴더> <준비한 폴더> --apply   파일을 넣고 커밋한다
use std::path::Path;
use std::process::ExitCode;

use donote_backend::import;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (data, out, apply) = match args.as_slice() {
        [d, o] => (d, o, false),
        [d, o, flag] if flag == "--apply" => (d, o, true),
        _ => {
            eprintln!("사용법: donote-import <데이터 폴더> <준비한 폴더> [--apply]");
            return ExitCode::from(2);
        }
    };
    match run(Path::new(data), Path::new(out), apply) {
        Ok(()) => ExitCode::SUCCESS,
        Err(list) => {
            for e in list {
                eprintln!("{e}");
            }
            ExitCode::FAILURE
        }
    }
}

fn run(data: &Path, out: &Path, apply: bool) -> Result<(), Vec<String>> {
    if !data.join("docs").join(".git").exists() {
        return Err(vec!["문서 저장소가 없어요".into()]);
    }
    let db = import::open_db(data)?;
    let plan = import::prepare(data, out, &db)?;
    for (k, n) in import::describe(&plan.counts) {
        println!("{k}: {n}");
    }
    println!("맨 위 순서: {}", plan.order.join(", "));
    if !apply {
        return Ok(());
    }
    let commit = import::apply(data, &db, &plan)?;
    println!("커밋 {}", commit.unwrap_or_default());
    for f in &plan.files {
        println!("파일 {}", f.id);
    }
    Ok(())
}
