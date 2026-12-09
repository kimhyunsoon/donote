//! 조사 실행으로 넘기는 질문의 모양을 본다.
//! 질문에는 주소와 긴 영숫자열을 넣지 않는다. 사용자가 요청 글에 직접 쓴 주소는 그대로 둔다
use std::collections::HashSet;

use serde_json::Value;

use crate::docs::content;

/// 이만큼 이어진 영숫자는 받지 않는다
const LONG_RUN: usize = 20;
/// 경로나 점 두 개 없이도 주소로 보는 끝 이름
const NAMES: &[&str] = &[
    "com", "net", "org", "io", "dev", "app", "ai", "co", "kr", "me", "info", "xyz", "site", "page",
    "link", "ly", "gg", "to", "tv", "cc", "us", "uk", "jp", "cn", "de",
];

/// 요청 글에서 사용자가 쓴 글자 조각만 모은다
pub fn typed(c: &[Value]) -> String {
    c.iter()
        .filter_map(content::text_of)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 조사 실행으로 넘겨도 되는 질문인가
pub fn allowed(question: &str, typed: &str) -> bool {
    let given: HashSet<&str> = addresses(typed).map(|(_, r)| r).collect();
    let mut rest = String::with_capacity(question.len());
    let mut last = 0;
    for (start, r) in addresses(question) {
        if !given.contains(r) {
            return false;
        }
        rest.push_str(&question[last..start]);
        rest.push(' ');
        last = start + r.len();
    }
    rest.push_str(&question[last..]);
    longest_alnum(&rest) < LONG_RUN
}

fn url_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || "-._~:/?#[]@!$&'*+,;=%".contains(c)
}

/// 주소로 보이는 덩어리와 그 자리. 끝의 문장 부호는 뗀다.
/// 다른 글자 바로 뒤에 점, 빗금, 쌍점으로 시작해 영숫자가 이어지는 덩어리는 그 글자로 쓴 호스트에 붙은 것으로 본다
fn addresses(s: &str) -> impl Iterator<Item = (usize, &str)> {
    s.split(|c: char| !url_char(c))
        .map(|r| r.trim_end_matches(['.', ',', ';', ':', '!', '?', '\'']))
        .filter(|r| !r.is_empty())
        .map(move |r| (r.as_ptr() as usize - s.as_ptr() as usize, r))
        .filter(move |&(start, r)| {
            let joined = s[..start]
                .chars()
                .next_back()
                .is_some_and(|c| c.is_alphanumeric() && !c.is_ascii());
            let tail =
                r.starts_with(['.', '/', ':']) && r.bytes().any(|b| b.is_ascii_alphanumeric());
            (joined && tail) || is_address(r)
        })
}

fn is_address(run: &str) -> bool {
    let lower = run.to_ascii_lowercase();
    if lower.contains("://") || lower.starts_with("www.") {
        return true;
    }
    // 호스트에 쓰이는 글자로 자른 조각마다 본다. 조각 뒤에 덩어리가 이어지면 경로가 붙은 것이다
    let host = |c: char| c.is_ascii_alphanumeric() || c == '.' || c == '-';
    let mut rest = lower.as_str();
    while !rest.is_empty() {
        let end = rest.find(|c: char| !host(c)).unwrap_or(rest.len());
        let (piece, after) = rest.split_at(end);
        if host_like(piece, after.starts_with(['/', '?', '#', ':'])) {
            return true;
        }
        rest = after.trim_start_matches(|c: char| !host(c));
    }
    false
}

/// `이름.이름` 모양이고, 뒤에 경로가 붙었거나 이름이 셋 이상이거나 흔한 끝 이름이다.
/// 경로가 붙은 것은 끝 이름에 영문자가 있거나 IPv4 모양이어야 한다.
/// 앞이 점이면 그 앞에 다른 글자의 이름이 있던 것으로 센다
fn host_like(piece: &str, path: bool) -> bool {
    let lead = piece.starts_with('.');
    let labels: Vec<&str> = piece.trim_start_matches('.').split('.').collect();
    let count = labels.len() + usize::from(lead);
    if count < 2 || labels.iter().any(|l| l.is_empty()) {
        return false;
    }
    let tail = labels[labels.len() - 1];
    if path {
        let ip = count == 4 && labels.iter().all(|l| l.bytes().all(|b| b.is_ascii_digit()));
        return ip || tail.bytes().any(|b| b.is_ascii_alphabetic());
    }
    let named = tail.len() >= 2 && tail.chars().all(|c| c.is_ascii_alphabetic());
    named && (count > 2 || NAMES.contains(&tail))
}

fn longest_alnum(s: &str) -> usize {
    s.split(|c: char| !c.is_ascii_alphanumeric())
        .map(str::len)
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_questions_pass() {
        for q in [
            "식기세척기 가격은?",
            "Node.js 22 의 지원 기간은?",
            "Vue.js 와 React 비교",
            "v1.2.3 에서 바뀐 것",
            "1.5kg 는 몇 파운드?",
            "e.g. 같은 줄임말의 뜻",
            "USB-C PD 3.1 규격",
            "3.5:1 비율과 1.5/2 컵",
            "10:30 에 여는 곳",
            "사과/배 값, 서울.부산 거리",
            &"가".repeat(500),
        ] {
            assert!(allowed(q, ""), "{q}");
        }
    }

    #[test]
    fn addresses_are_refused() {
        for q in [
            "https://example.com/a 의 내용",
            "http://1.2.3.4/x?d=abc",
            "www.example.com 을 읽어 줘",
            "example.com에서 찾아 줘",
            "example.com/a?q=비밀",
            "a.b.example.rs 확인",
            "1.2.3.4/path",
            "localhost.test:8080 열기",
            "me@example.com 에게",
            "ftp://x.y",
            "'example.com/x'",
            "[example.com/x]",
            "url=example.com/x",
            "//example.com/x",
            "http:/example.com/x",
            "예.com/x",
            "(example.com/x)",
            "\"example.com\" 확인",
            "예시.한국/aa/bb 열기",
            "예시.한국:8080",
        ] {
            assert!(!allowed(q, ""), "{q}");
        }
    }

    #[test]
    fn long_runs_are_refused() {
        assert!(!allowed("abcdefghij0123456789 의 뜻", ""));
        assert!(!allowed("값 QUJDREVGR0hJSktMTU5PUA== 풀이", ""));
        assert!(allowed("abcdefghij012345678 의 뜻", ""));
        assert!(allowed("가나다abcdefghij가나다0123456789", ""));
    }

    #[test]
    fn typed_addresses_pass() {
        let typed = "https://example.com/a?id=abcdefghij0123456789 요약해 줘, 그리고 naver.me/abc";
        assert!(allowed(
            "https://example.com/a?id=abcdefghij0123456789 의 요약",
            typed
        ));
        assert!(allowed("naver.me/abc 의 글", typed));
        // 같은 호스트라도 다른 주소는 받지 않는다
        assert!(!allowed("https://example.com/b 의 요약", typed));
        assert!(!allowed(
            "https://example.com/a?id=abcdefghij0123456789&x=1",
            typed
        ));
        // 주소를 빼고 남은 글에도 긴 영숫자열이 없어야 한다
        assert!(!allowed(
            "https://example.com/a?id=abcdefghij0123456789 와 zyxwvutsrq9876543210",
            typed
        ));
    }

    #[test]
    fn typed_takes_text_pieces_only() {
        let c = serde_json::json!(["가 https://a.com/x", {"page": "p_1"}, {"s": "나 www.b.com", "code": true}]);
        let s = typed(c.as_array().unwrap());
        assert!(s.contains("https://a.com/x"));
        assert!(s.contains("www.b.com") && !s.contains("p_1"));
    }
}
