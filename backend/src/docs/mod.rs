//! 문서 형식, 검사기, 저장소. 형식 검사는 DB 와 설정에 기대지 않는 순수 함수다
pub mod cal;
pub mod changes;
pub mod check;
pub mod edit;
pub mod json;
pub mod library;
pub mod markdown;
pub mod merge;
pub mod paths;
pub mod repo;
pub mod scan;
pub mod table;
pub mod target;
pub mod values;

use serde_json::Value;

use paths::Kind;
use target::Link;

pub enum Body {
    Markdown(String),
    /// 표와 일정은 키 순서와 빈 값을 정리한 JSON
    Data(Value),
}

/// 한 문서만 보고 알 수 있는 것을 모두 확인한 결과. 링크가 실제로 있는지는 저장소 전체를 봐야 안다
pub struct Parsed {
    pub title: String,
    pub body: Body,
    pub links: Vec<Link>,
}

impl Parsed {
    pub fn to_text(&self, kind: Kind) -> String {
        match &self.body {
            Body::Markdown(s) => s.clone(),
            Body::Data(v) if kind == Kind::Table => table::format(v),
            Body::Data(v) => cal::format(v),
        }
    }
}

pub fn parse(kind: Kind, text: &str) -> Result<Parsed, Vec<String>> {
    match kind {
        Kind::Markdown => markdown::parse(text),
        Kind::Table => table::parse(text),
        Kind::Cal => cal::parse(text),
    }
}

/// 표의 행, 일정의 항목이 들어 있는 키와 id 앞 글자
pub fn items_key(kind: Kind) -> Option<(&'static str, char)> {
    match kind {
        Kind::Markdown => None,
        Kind::Table => Some(("rows", 'r')),
        Kind::Cal => Some(("events", 'e')),
    }
}
