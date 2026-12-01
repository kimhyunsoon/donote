//! 옛 글 문서 읽기. 새 형식에 옮길 자리가 없는 것은 버리지 않고 거부한다
use pulldown_cmark::{Event, HeadingLevel, LinkType, Tag, TagEnd};

use crate::docs::markdown::{line_of, parser};
use crate::docs::target::{self, Target};

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Kind {
    Text,
    Heading(u8),
    Bullet,
    Number,
    Check(bool),
}

#[derive(Debug, PartialEq, Clone)]
pub enum Piece {
    Text(String),
    Doc { path: String, label: String },
    File(String),
}

#[derive(Debug)]
pub struct Block {
    pub kind: Kind,
    pub pieces: Vec<Piece>,
}

impl Block {
    pub fn push(&mut self, s: &str) {
        match self.pieces.last_mut() {
            Some(Piece::Text(t)) => t.push_str(s),
            _ => self.pieces.push(Piece::Text(s.into())),
        }
    }
}

pub struct Doc {
    pub title: String,
    pub blocks: Vec<Block>,
}

enum Link {
    Plain(String),
    To(Target),
}

#[derive(Default)]
struct Reader {
    out: Vec<Block>,
    /// 쓰고 있는 블럭
    now: Option<Block>,
    link: Option<(Link, String)>,
    /// 순서 있는 목록이면 true
    lists: Vec<bool>,
    item: bool,
    quote: usize,
    errors: Vec<String>,
}

impl Reader {
    fn open(&mut self, kind: Kind) {
        self.now = Some(Block {
            kind,
            pieces: vec![],
        });
    }

    fn close(&mut self) {
        if let Some(b) = self.now.take()
            && !b.pieces.is_empty()
        {
            self.out.push(b);
        }
    }

    fn text(&mut self, s: &str) {
        if let Some((_, label)) = &mut self.link {
            label.push_str(s);
        } else if let Some(b) = &mut self.now {
            b.push(s);
        }
    }

    fn event(&mut self, e: Event, at: usize) {
        let mut no = |what: &str| {
            self.errors
                .push(format!("{at}번째 줄: {what} 옮길 수 없어요"))
        };
        match e {
            Event::Start(Tag::Paragraph) if self.item => {
                // 항목의 첫 문단은 항목 자체다
                if self.now.is_none() {
                    no("한 항목에 문단이 여럿인 목록은");
                }
            }
            Event::Start(Tag::Paragraph) => self.open(Kind::Text),
            Event::End(TagEnd::Paragraph) => self.close(),
            Event::Start(Tag::Heading { level, .. }) => {
                let n = match level {
                    HeadingLevel::H2 => 1,
                    HeadingLevel::H3 => 2,
                    HeadingLevel::H4 => 3,
                    // 문서 제목은 앞에서 뗐다
                    _ => {
                        no("이 단계의 제목은");
                        3
                    }
                };
                if self.quote > 0 || self.item {
                    no("인용이나 목록 안의 제목은");
                }
                self.open(Kind::Heading(n));
            }
            Event::End(TagEnd::Heading(_)) => self.close(),
            Event::Start(Tag::BlockQuote(_)) => {
                if self.item {
                    no("목록 안의 인용은");
                }
                self.quote += 1;
            }
            Event::End(TagEnd::BlockQuote(_)) => self.quote -= 1,
            Event::Start(Tag::List(start)) => {
                if !self.lists.is_empty() || self.quote > 0 {
                    no("안에 든 목록은");
                }
                if start.is_some_and(|n| n != 1) {
                    no("1 부터 시작하지 않는 목록은");
                }
                self.lists.push(start.is_some());
            }
            Event::End(TagEnd::List(_)) => {
                self.lists.pop();
            }
            Event::Start(Tag::Item) => {
                let number = self.lists.last() == Some(&true);
                self.item = true;
                self.open(if number { Kind::Number } else { Kind::Bullet });
            }
            Event::End(TagEnd::Item) => {
                self.close();
                self.item = false;
            }
            Event::TaskListMarker(on) => {
                if let Some(b) = &mut self.now {
                    if b.kind == Kind::Number {
                        no("번호 목록의 할 일은");
                    }
                    b.kind = Kind::Check(on);
                }
            }
            Event::Text(s) => self.text(&s),
            Event::SoftBreak => self.text(" "),
            Event::HardBreak => match self.now.as_ref().map(|b| b.kind) {
                Some(Kind::Text | Kind::Bullet | Kind::Number) => self.text("\n"),
                _ => no("제목이나 할 일 안의 줄바꿈은"),
            },
            Event::Start(Tag::Link {
                link_type,
                dest_url,
                ..
            }) => {
                let to = match target::of(&dest_url) {
                    _ if matches!(link_type, LinkType::Autolink | LinkType::Email) => {
                        Link::Plain(String::new())
                    }
                    Target::Outside => Link::Plain(dest_url.to_string()),
                    Target::Bad => {
                        no("알 수 없는 링크는");
                        Link::Plain(String::new())
                    }
                    t => Link::To(t),
                };
                self.link = Some((to, String::new()));
            }
            Event::Start(Tag::Image { dest_url, .. }) => {
                let to = match target::of(&dest_url) {
                    t @ Target::File(_) => Link::To(t),
                    _ => {
                        no("바깥 그림은");
                        Link::Plain(String::new())
                    }
                };
                self.link = Some((to, String::new()));
            }
            Event::End(TagEnd::Link | TagEnd::Image) => self.end_link(at),
            Event::Start(Tag::Emphasis | Tag::Strong | Tag::Strikethrough) => no("굵게나 기울임은"),
            Event::Code(_) => no("코드 글자는"),
            Event::Start(Tag::CodeBlock(_)) => no("코드 블록은"),
            Event::Start(Tag::Table(_)) => no("마크다운 표는"),
            Event::Rule => no("가로줄은"),
            Event::Html(_) | Event::InlineHtml(_) => no("HTML 은"),
            Event::Start(Tag::HtmlBlock) | Event::End(_) => {}
            _ => no("이 모양은"),
        }
    }

    fn end_link(&mut self, at: usize) {
        let Some((to, label)) = self.link.take() else {
            return;
        };
        match to {
            Link::Plain(url) if url.is_empty() || url == label => self.text(&label),
            Link::Plain(_) => self.errors.push(format!(
                "{at}번째 줄: 글자가 다른 바깥 링크는 옮길 수 없어요"
            )),
            Link::To(t) => {
                let piece = match t {
                    Target::File(id) => Piece::File(id),
                    Target::Doc(path) => Piece::Doc { path, label },
                    _ => return,
                };
                if let Some(b) = &mut self.now {
                    b.pieces.push(piece);
                }
            }
        }
    }
}

pub fn parse(text: &str) -> Result<Doc, Vec<String>> {
    let text = text.replace("\r\n", "\n");
    let (first, rest) = text.split_once('\n').unwrap_or((&text, ""));
    let Some(title) = first.strip_prefix("# ").map(str::trim) else {
        return Err(vec!["첫 줄은 \"# 제목\" 이어야 해요".into()]);
    };
    let mut r = Reader::default();
    for (e, range) in parser(rest).into_offset_iter() {
        let at = line_of(rest, range.start) + 1;
        r.event(e, at);
    }
    if r.errors.is_empty() {
        Ok(Doc {
            title: title.to_string(),
            blocks: r.out,
        })
    } else {
        Err(r.errors)
    }
}
