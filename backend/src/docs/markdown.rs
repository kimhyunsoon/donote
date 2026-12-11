//! 옛 문서의 마크다운
use pulldown_cmark::{Options, Parser};

pub fn parser(text: &str) -> Parser<'_> {
    Parser::new_ext(text, Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS)
}

/// 1부터 세는 줄 번호. 화면의 파서처럼 홀로 쓴 CR 도 줄바꿈으로 센다
pub fn line_of(text: &str, at: usize) -> usize {
    let b = text.as_bytes();
    let breaks = (0..at)
        .filter(|&i| b[i] == b'\n' || (b[i] == b'\r' && b.get(i + 1) != Some(&b'\n')))
        .count();
    breaks + 1
}
