//! 요청의 답변과 옛 문서의 마크다운
use pulldown_cmark::{Event, LinkType, Options, Parser, Tag};

use super::target::{self, Link, Target};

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

pub fn links(text: &str) -> Vec<Link> {
    let mut out = vec![];
    for event in parser(text) {
        let (link_type, dest) = match &event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => (*link_type, dest_url),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => (*link_type, dest_url),
            _ => continue,
        };
        out.push(Link {
            target: if link_type == LinkType::Email {
                Target::Outside
            } else {
                target::of(dest)
            },
        });
    }
    out
}
