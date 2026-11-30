use pulldown_cmark::{Event, HeadingLevel, LinkType, Options, Parser, Tag, TagEnd};

use super::target::{self, Link, Target, Use};
use super::{Body, Parsed};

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

/// 첫 줄 `# 제목` 의 글자
fn title(text: &str) -> Option<String> {
    let first = text.lines().next()?;
    if !first.starts_with("# ") {
        return None;
    }
    let mut out = String::new();
    let mut events = parser(first);
    match events.next() {
        Some(Event::Start(Tag::Heading {
            level: HeadingLevel::H1,
            ..
        })) => {}
        _ => return None,
    }
    for e in events {
        match e {
            Event::Text(t) | Event::Code(t) | Event::InlineHtml(t) => out.push_str(&t),
            Event::End(TagEnd::Heading(_)) => break,
            _ => {}
        }
    }
    let out = out.trim();
    (!out.is_empty()).then(|| out.to_string())
}

pub fn links(text: &str) -> Vec<Link> {
    let mut out = vec![];
    for (event, range) in parser(text).into_offset_iter() {
        let (link_type, dest, used) = match &event {
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => (*link_type, dest_url, Use::Link),
            Event::Start(Tag::Image {
                link_type,
                dest_url,
                ..
            }) => (*link_type, dest_url, Use::Image),
            _ => continue,
        };
        let line = line_of(text, range.start);
        out.push(Link {
            at: format!("{line}번째 줄"),
            raw: dest.to_string(),
            target: if link_type == LinkType::Email {
                Target::Outside
            } else {
                target::of(dest)
            },
            used,
        });
    }
    out
}

pub fn parse(text: &str) -> Result<Parsed, Vec<String>> {
    let mut body = text.replace("\r\n", "\n");
    if !body.ends_with('\n') {
        body.push('\n');
    }
    let Some(title) = title(&body) else {
        return Err(vec!["첫 줄은 \"# 제목\" 이어야 해요".into()]);
    };
    Ok(Parsed {
        title,
        links: links(&body),
        body: Body::Markdown(body),
    })
}

/// 검색에 쓰는 글자만
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    for e in parser(text) {
        match e {
            Event::Text(t) | Event::Code(t) | Event::Html(t) | Event::InlineHtml(t) => {
                out.push_str(&t)
            }
            Event::SoftBreak | Event::HardBreak => out.push(' '),
            Event::End(
                TagEnd::Paragraph
                | TagEnd::Heading(_)
                | TagEnd::Item
                | TagEnd::TableCell
                | TagEnd::CodeBlock,
            ) => out.push('\n'),
            _ => {}
        }
    }
    out
}
