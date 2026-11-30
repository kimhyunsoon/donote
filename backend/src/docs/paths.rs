use unicode_normalization::UnicodeNormalization;

/// 파일 이름까지 센 깊이
pub const MAX_DEPTH: usize = 6;
pub const MAX_BYTES: usize = 1024 * 1024;
const MAX_NAME_BYTES: usize = 255;

// Claude Code 가 지시로 읽을 수 있는 이름
const FORBIDDEN: [&str; 3] = ["claude.md", "claude.local.md", "agents.md"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Markdown,
    Table,
    Cal,
}

const EXTENSIONS: [(&str, Kind); 3] = [
    (".table.json", Kind::Table),
    (".cal.json", Kind::Cal),
    (".md", Kind::Markdown),
];

impl Kind {
    pub fn of(path: &str) -> Option<Kind> {
        EXTENSIONS
            .iter()
            .find(|(ext, _)| path.ends_with(ext))
            .map(|(_, k)| *k)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Markdown => "md",
            Kind::Table => "table",
            Kind::Cal => "cal",
        }
    }
}

pub fn nfc(s: &str) -> String {
    s.nfc().collect()
}

/// 확장자를 뗀 파일 이름
pub fn stem(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or(path);
    EXTENSIONS
        .iter()
        .find_map(|(ext, _)| name.strip_suffix(ext))
        .unwrap_or(name)
}

/// 이름 하나(폴더나 파일)의 문제
pub fn name_error(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        return Some("경로에 빈 이름이 있어요");
    }
    if name == ".." {
        return Some("저장소 밖을 가리킬 수 없어요");
    }
    if name.starts_with('.') {
        return Some("점(.)으로 시작하는 이름은 쓸 수 없어요");
    }
    if FORBIDDEN.contains(&name.to_lowercase().as_str()) {
        return Some("이 이름은 쓸 수 없어요");
    }
    if name.chars().any(|c| c.is_control() || c == '\\') {
        return Some("이름에 제어 문자나 역슬래시를 쓸 수 없어요");
    }
    if name.len() > MAX_NAME_BYTES {
        return Some("이름이 너무 길어요");
    }
    None
}

/// `/` 로 시작하는 저장소 기준 경로를 확인하고 NFC 로 맞춘다
pub fn normalize(raw: &str) -> Result<String, &'static str> {
    let path = nfc(raw);
    let Some(rest) = path.strip_prefix('/') else {
        return Err("저장소 기준 경로(/로 시작)가 아니에요");
    };
    let names: Vec<&str> = rest.split('/').collect();
    if let Some(e) = names.iter().find_map(|n| name_error(n)) {
        return Err(e);
    }
    if names.len() > MAX_DEPTH {
        return Err("폴더가 너무 깊어요 (파일 이름까지 6칸)");
    }
    if Kind::of(&path).is_none() {
        return Err("허용하지 않는 파일이에요 (.md, .table.json, .cal.json 만 가능)");
    }
    Ok(path)
}
