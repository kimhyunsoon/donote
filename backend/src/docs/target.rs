use percent_encoding::percent_decode_str;

use super::paths::nfc;
use super::values::is_web_url;

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Target {
    /// 저장소 기준 문서 경로
    Doc(String),
    /// 올린 파일의 id
    File(String),
    /// 저장소가 확인할 수 없는 바깥 주소나 문서 안 위치
    Outside,
    Bad,
}

pub struct Link {
    pub target: Target,
}

/// 링크 주소 읽기
pub fn of(dest: &str) -> Target {
    if dest.starts_with('#') {
        return Target::Outside;
    }
    if let Some(id) = dest.strip_prefix("file:") {
        return Target::File(id.to_string());
    }
    if dest.starts_with('/') && !dest.starts_with("//") {
        let path = dest.split('#').next().unwrap_or(dest);
        return match percent_decode_str(path).decode_utf8() {
            Ok(p) => Target::Doc(nfc(&p)),
            Err(_) => Target::Bad,
        };
    }
    if is_web_url(dest) || dest.to_ascii_lowercase().starts_with("mailto:") {
        return Target::Outside;
    }
    Target::Bad
}
