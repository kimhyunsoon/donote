//! 기억에 들어가면 안 되는 비밀값 모양. 찾으면 저장하지 않는다.
//! 전화번호와 이메일은 막지 않는다
use std::sync::LazyLock;

use regex::Regex;
use serde_json::Value;

use crate::docs::content::text_of;

struct Shape {
    what: &'static str,
    re: Regex,
}

fn shape(what: &'static str, re: &str) -> Shape {
    Shape {
        what,
        re: Regex::new(re).expect("secret pattern"),
    }
}

static SHAPES: LazyLock<Vec<Shape>> = LazyLock::new(|| {
    vec![
        shape("개인 키 블럭", r"-----BEGIN [A-Z0-9 ]*PRIVATE KEY"),
        shape("API 키(sk-)", r"\bsk-[A-Za-z0-9_-]{20,}"),
        shape(
            "GitHub 토큰",
            r"\b(gh[pousr]_[A-Za-z0-9]{30,}|github_pat_[A-Za-z0-9_]{30,})",
        ),
        shape("GitLab 토큰", r"\bglpat-[A-Za-z0-9_-]{20,}"),
        shape("Slack 토큰", r"\bxox[abprs]-[A-Za-z0-9-]{10,}"),
        shape("AWS 키", r"\b(AKIA|ASIA)[0-9A-Z]{16}\b"),
        shape("Google API 키", r"\bAIza[0-9A-Za-z_-]{35}"),
        shape("donote MCP 키", r"\bdn_[0-9A-Za-z]{43}\b"),
        shape(
            "JWT",
            r"\beyJ[A-Za-z0-9_-]{10,}\.eyJ[A-Za-z0-9_-]{10,}\.[A-Za-z0-9_-]{10,}",
        ),
        shape(
            "주민등록번호",
            r"\b\d{2}(0[1-9]|1[0-2])(0[1-9]|[12]\d|3[01])-[1-8]\d{6}\b",
        ),
    ]
});

/// 비밀번호가 든 접속 문자열 (scheme://user:pass@host)
static URL_PASSWORD: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\b[a-zA-Z][a-zA-Z0-9+.-]*://[^\s:/@]+:([^\s@/]+)@").expect("url pattern")
});

/// 비밀스러운 이름에 값을 대입한 것
static ASSIGN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r#"(?i)[a-z0-9_.-]*(password|passwd|pwd|secret|token|api[_-]?key|access[_-]?key|auth[_-]?key|private[_-]?key|[_.-]key)[a-z0-9_.-]*["']?\s*[:=]\s*["']?([^\s"'`,;)\]}]+)"#,
    )
    .expect("assign pattern")
});

/// 자리표시나 다른 곳을 가리키는 값은 비밀값이 아니다
fn placeholder(v: &str) -> bool {
    let lower = v.to_ascii_lowercase();
    v.starts_with(['$', '<', '{', '%', '*'])
        || v.chars()
            .all(|c| c == '*' || c == 'x' || c == 'X' || c == '.')
        || [
            "example",
            "your",
            "redacted",
            "placeholder",
            "changeme",
            "password",
            "secret",
        ]
        .iter()
        .any(|w| lower.contains(w))
}

/// 무작위로 보이는 값. 숫자와 글자가 섞이고 8자 이상이며 환경변수 이름 같은 모양이 아니다
fn random_like(v: &str) -> bool {
    let env_name = v
        .chars()
        .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_');
    v.chars().count() >= 8
        && v.chars().any(|c| c.is_ascii_digit())
        && v.chars().any(|c| c.is_alphabetic())
        && !env_name
        && !v.contains("::")
        && !placeholder(v)
}

/// 글에서 찾은 비밀값의 종류
pub fn find(s: &str) -> Option<&'static str> {
    if let Some(s) = SHAPES.iter().find(|x| x.re.is_match(s)) {
        return Some(s.what);
    }
    let url = URL_PASSWORD
        .captures_iter(s)
        .any(|c| c.get(1).is_some_and(|p| !placeholder(p.as_str())));
    if url {
        return Some("비밀번호가 든 접속 주소");
    }
    let assigned = ASSIGN
        .captures_iter(s)
        .any(|c| c.get(2).is_some_and(|v| random_like(v.as_str())));
    if assigned {
        return Some("비밀값 대입(password=, token: 같은 것)");
    }
    None
}

/// 값 안의 모든 글자에서 찾는다. 이름과 값이 나뉜 것(객체의 칸, 글 조각)도 붙여서 본다
pub fn scan(v: &Value) -> Option<&'static str> {
    match v {
        Value::String(s) => find(s),
        Value::Array(a) => a.iter().find_map(scan).or_else(|| {
            let joined: String = a.iter().filter_map(text_of).collect();
            find(&joined)
        }),
        Value::Object(m) => m.iter().find_map(|(k, v)| {
            find(k)
                .or_else(|| scan(v))
                .or_else(|| v.as_str().and_then(|s| find(&format!("{k}={s}"))))
        }),
        _ => None,
    }
}

/// 거절 문장
pub fn refusal(field: &str, what: &str) -> String {
    format!(
        "{field} 에 비밀값으로 보이는 글({what})이 있어 저장하지 않았어요. \
         그 값을 빼거나 <비밀값> 처럼 바꿔서 다시 써 주세요. 비밀값은 Pensieve 에 두지 않아요"
    )
}
