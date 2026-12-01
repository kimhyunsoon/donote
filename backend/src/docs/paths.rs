use unicode_normalization::UnicodeNormalization;

use super::values::is_id;

/// 폴더와 파일
pub const MAX_DEPTH: usize = 2;
pub const MAX_BYTES: usize = 1024 * 1024;

const EXTENSION: &str = ".jsonl";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Page,
    Table,
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Page => "page",
            Kind::Table => "table",
        }
    }

    pub fn folder(self) -> &'static str {
        match self {
            Kind::Page => "pages",
            Kind::Table => "tables",
        }
    }

    fn prefix(self) -> char {
        match self {
            Kind::Page => 'p',
            Kind::Table => 't',
        }
    }

    pub fn is_id(self, id: &str) -> bool {
        is_id(id, self.prefix())
    }

    pub fn path(self, id: &str) -> String {
        format!("/{}/{id}{EXTENSION}", self.folder())
    }

    pub fn of(path: &str) -> Option<Kind> {
        split(path).map(|(k, _)| k)
    }
}

pub fn page(id: &str) -> String {
    Kind::Page.path(id)
}

pub fn table(id: &str) -> String {
    Kind::Table.path(id)
}

/// 경로의 종류와 id
pub fn split(path: &str) -> Option<(Kind, &str)> {
    let (folder, name) = path.strip_prefix('/')?.split_once('/')?;
    let kind = [Kind::Page, Kind::Table]
        .into_iter()
        .find(|k| k.folder() == folder)?;
    let id = name.strip_suffix(EXTENSION)?;
    kind.is_id(id).then_some((kind, id))
}

pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

pub fn is_folder(name: &str) -> bool {
    [Kind::Page, Kind::Table].iter().any(|k| k.folder() == name)
}

/// `/` 로 시작하는 저장소 기준 경로를 확인한다
pub fn normalize(raw: &str) -> Result<String, &'static str> {
    match split(raw) {
        Some(_) => Ok(raw.to_string()),
        None => Err(
            "허용하지 않는 파일이에요 (pages/p_<id>.jsonl, tables/t_<id>.jsonl 만 가능. id 는 영어 소문자와 숫자 1~20자)",
        ),
    }
}
