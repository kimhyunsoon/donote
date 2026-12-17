//! 떠올리기: Claude Code 훅이 보낸 실패한 명령과 오류 글로 관련 기억의 제목을 고른다.
//! 지금 찾기에 그대로 넣으면 흔한 낱말이 아무 기억에나 맞으므로, 명령 이름과 오류 줄의 낱말만 뽑고
//! 드문 낱말이나 오류 서명이 keys 와 제목에 맞을 때만 넣는다. 맞는 것이 없으면 아무것도 넣지 않는다
use std::collections::{HashMap, HashSet};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use regex::Regex;

use super::store::RecallDoc;

/// 넣는 기억의 최대 수
pub const MAX_ITEMS: usize = 5;
/// 이 수 이하, 또는 전체의 이 몫 이하의 기억에만 나오는 낱말을 드문 낱말로 본다
const RARE_DF: usize = 3;
const RARE_SHARE: f64 = 0.02;
const CMD_MAX: usize = 4000;
const OUT_MAX: usize = 8000;
const CMD_TOKENS: usize = 8;
const ERR_TOKENS: usize = 20;
const ERR_LINES: usize = 8;
/// 개선 후보는 AI 의 행동에 대한 기록이라 넣지 않는다
const SKIP_KEY: &str = "pensieve-개선";

/// 명령 이름으로 치지 않는 셸 내장과 글 다루기 도구
const PLAIN_PROGRAMS: &[&str] = &[
    "cd", "echo", "sleep", "cat", "head", "tail", "grep", "sed", "awk", "ls", "true", "false",
    "export", "set", "printf", "wc", "sort", "uniq", "tr", "cut", "xargs", "for", "done", "fi",
    "test", "[", "while", "until", "case", "esac", "local", "read", "source", ".", "eval",
    "return", "break", "continue", "wait", "elif",
];
/// 앞에 붙어 실제 명령을 감싸는 낱말
const WRAPPERS: &[&str] = &[
    "sudo", "time", "env", "nohup", "exec", "then", "do", "else", "if", "!", "(", "{", "timeout",
];
const STOP: &[&str] = &[
    "the", "a", "an", "to", "of", "for", "in", "on", "at", "is", "are", "was", "be", "not", "with",
    "and", "or", "by", "from", "this", "that", "it", "as", "no", "you", "your", "have", "has",
    "had", "may", "might", "been", "use", "using", "please", "more", "see", "details", "here",
    "there", "into", "than", "then", "only", "also", "can", "could", "will", "would", "should",
    "do", "does", "did", "error", "errors", "failed", "fail", "failure", "fatal", "exit", "code",
    "warning", "info", "note", "hint", "true", "false", "null", "none", "line", "file", "files",
    "run", "running", "test", "tests", "ok",
];
/// 오류 글에 흔한 프로그래밍 낱말. 어느 기억에 맞아도 근거가 약하다
const GENERIC: &[&str] = &[
    "type",
    "types",
    "string",
    "argument",
    "parameter",
    "value",
    "values",
    "undefined",
    "object",
    "function",
    "module",
    "package",
    "directory",
    "column",
    "lines",
    "name",
    "names",
    "message",
    "messages",
    "status",
    "result",
    "results",
    "output",
    "input",
    "data",
    "key",
    "keys",
    "item",
    "items",
    "path",
    "paths",
    "found",
    "such",
    "cannot",
    "resolve",
    "unable",
    "invalid",
    "denied",
    "permission",
    "refused",
    "connection",
    "request",
    "response",
    "server",
    "client",
    "local",
    "remote",
    "origin",
    "main",
    "master",
    "branch",
    "some",
    "were",
    "because",
    "work",
    "contains",
    "updates",
    "first",
    "fetch",
    "after",
    "before",
    "body",
    "page",
    "load",
    "node",
    "console",
    "new",
    "old",
    "one",
    "two",
    "all",
    "any",
    "other",
    "out",
    "get",
    "put",
    "post",
    "delete",
    "http",
    "https",
    "url",
    "api",
    "src",
    "lib",
    "dist",
    "build",
    "cmd",
    "command",
    "target",
    "debug",
    "release",
    "warn",
    "expected",
    "got",
    "left",
    "right",
    "thread",
    "passed",
    "ignored",
    "measured",
    "filtered",
    "finished",
    "rerun",
    "pass",
    "failures",
    "assertion",
    "html",
    "json",
    "text",
];
const ERRNO: &[&str] = &[
    "eacces",
    "enoent",
    "econnrefused",
    "eaddrinuse",
    "eperm",
    "etimedout",
    "enospc",
    "emfile",
    "econnreset",
];

fn re(s: &str) -> Regex {
    Regex::new(s).expect("recall pattern")
}

/// 실패한 명령에서 오류로 볼 줄
static SIGNAL: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r"(?i)(error|fail|fatal|denied|not found|no such|could not|cannot|can't|unable|refused|invalid|panick|traceback|exception|\b[45]\d\d\b|timed? ?out|unauthorized|forbidden|rejected|abort|ERR_|exit code)",
    )
});
/// 성공으로 끝난 명령(파이프 등)의 출력에서 오류로 볼 줄. 파일 내용에 흔한 낱말은 빼고 오류 모양만 본다
static TRIGGER: LazyLock<Regex> = LazyLock::new(|| {
    re(
        r#"(?m)(HTTP [45]\d\d|"status":\s*"?[45]\d\d|\(HTTP [45]|GraphQL:|Permission denied|command not found|No such file or directory|^fatal:|^error(\[|:)|^ERROR\b|Traceback \(most recent|panicked at|Could not resolve|net::ERR_|\bERR_[A-Z_]{4,}|Connection refused|EACCES|ENOENT|ECONNREFUSED|Segmentation fault|^Killed)"#,
    )
});
static URL: LazyLock<Regex> = LazyLock::new(|| re(r"\w+://\S+"));
static HOST: LazyLock<Regex> =
    LazyLock::new(|| re(r"\S*\b[\w-]+\.(com|org|io|net|kr|dev|app)\b\S*"));
static EXIT: LazyLock<Regex> = LazyLock::new(|| re(r"(?i)exit code (\d+)"));
/// owner/repo 꼴. 경로를 지우기 전에 두 낱말로 나눈다
static SLUG: LazyLock<Regex> =
    LazyLock::new(|| re(r"(^|[^\w/.])([A-Za-z0-9_-]+)/([A-Za-z0-9_-]+)($|[^\w/.])"));
static PATHISH: LazyLock<Regex> = LazyLock::new(|| re(r"\S*/\S*"));
static NOT_FOUND: LazyLock<Regex> =
    LazyLock::new(|| re(r"(?i)\bnot found\b|could not resolve to an? "));
static WORD: LazyLock<Regex> =
    LazyLock::new(|| re(r"[A-Za-z][A-Za-z0-9_]*(?:-[A-Za-z0-9_]+)*|\b[45]\d\d\b"));
static SEGMENT: LazyLock<Regex> = LazyLock::new(|| re(r"\|\||&&|[;|\n]|\$\(|`"));
static ASSIGN: LazyLock<Regex> = LazyLock::new(|| re(r"^\w+="));
static PROGRAM: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z][a-z0-9._+-]*$"));
static SUBCOMMAND: LazyLock<Regex> = LazyLock::new(|| re(r"^[a-z][a-z-]{1,20}$"));
static HEREDOC: LazyLock<Regex> = LazyLock::new(|| re(r#"<<-?\s*['"]?(\w+)['"]?"#));
static SIGNATURE: LazyLock<Regex> = LazyLock::new(|| re(r"^(\d{3}|exit\d+|err_[a-z_]+)$"));

fn cut(s: &str, n: usize) -> &str {
    match s.char_indices().nth(n) {
        Some((i, _)) => &s[..i],
        None => s,
    }
}

fn push(out: &mut Vec<String>, t: String) {
    if !out.contains(&t) {
        out.push(t);
    }
}

/// here-document 의 본문 줄을 뺀 명령
fn without_heredocs(cmd: &str) -> String {
    let mut out = String::new();
    let mut end: Option<String> = None;
    for line in cmd.lines() {
        if let Some(tag) = &end {
            if line.trim() == tag {
                end = None;
            }
            continue;
        }
        out.push_str(line);
        out.push('\n');
        if let Some(c) = HEREDOC.captures(line) {
            end = Some(c[1].to_string());
        }
    }
    out
}

/// 명령 이름과 그 뒤의 하위 명령(gh api, git push 등)
pub fn command_tokens(cmd: &str) -> Vec<String> {
    let cmd = without_heredocs(cut(cmd, CMD_MAX));
    let mut out = vec![];
    for seg in SEGMENT.split(&cmd) {
        let mut words: Vec<&str> = seg.split_whitespace().collect();
        while let Some(w) = words.first() {
            let numeric = w.starts_with('-') || w.starts_with(|c: char| c.is_ascii_digit());
            if ASSIGN.is_match(w) || WRAPPERS.contains(w) || numeric {
                words.remove(0);
            } else {
                break;
            }
        }
        let Some(first) = words.first() else {
            continue;
        };
        let prog = first.rsplit('/').next().unwrap_or(first);
        if PLAIN_PROGRAMS.contains(&prog) || !PROGRAM.is_match(prog) {
            continue;
        }
        push(&mut out, prog.to_string());
        for w in words.iter().skip(1).take(2) {
            if !SUBCOMMAND.is_match(w) {
                break;
            }
            push(&mut out, w.to_string());
        }
    }
    out.truncate(CMD_TOKENS);
    out
}

/// 성공으로 끝난 명령의 출력에 오류 모양이 있는지
pub fn looks_failed(output: &str) -> bool {
    TRIGGER.is_match(cut(output, OUT_MAX))
}

/// 오류 줄의 낱말. 주소, 경로, 흔한 낱말은 빼고 종료 코드와 Not Found 는 서명(exit144, 404)으로 맞춘다
pub fn error_tokens(output: &str, failed: bool) -> Vec<String> {
    let text = URL.replace_all(cut(output, OUT_MAX), " ");
    let text = HOST.replace_all(&text, " ");
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let signal: &Regex = if failed { &SIGNAL } else { &TRIGGER };
    let mut picked: Vec<&str> = lines
        .iter()
        .copied()
        .filter(|l| signal.is_match(l))
        .collect();
    if picked.is_empty() && failed {
        picked = lines.iter().rev().take(3).rev().copied().collect();
    }
    let mut out = vec![];
    for line in picked.into_iter().take(ERR_LINES) {
        if let Some(c) = EXIT.captures(line)
            && !matches!(&c[1], "1" | "2")
        {
            push(&mut out, format!("exit{}", &c[1]));
        }
        let l = SLUG.replace_all(line, "$1 $2 $3 $4");
        let l = PATHISH.replace_all(&l, " ");
        let l = NOT_FOUND.replace_all(&l, " 404 ");
        for m in WORD.find_iter(&l) {
            let t = m.as_str().to_lowercase();
            let short = t.chars().count() < 3 && !t.chars().all(|c| c.is_ascii_digit());
            if STOP.contains(&t.as_str()) || GENERIC.contains(&t.as_str()) || short {
                continue;
            }
            push(&mut out, t);
        }
    }
    out.truncate(ERR_TOKENS);
    out
}

fn is_signature(w: &str) -> bool {
    SIGNATURE.is_match(w) || ERRNO.contains(&w)
}

/// 앞뒤가 영문, 숫자, 밑줄이 아닌 자리에 낱말이 있는지
fn bounded(hay: &str, w: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'));
    hay.match_indices(w)
        .any(|(i, _)| edge(hay[..i].chars().next_back()) && edge(hay[i + w.len()..].chars().next()))
}

/// keys 정확히 4, keys 안에 3, 제목 3, 본문 1
fn field(d: &RecallDoc, w: &str) -> (u32, u32, u32) {
    let k = if d.keys.iter().any(|k| k == w) {
        4
    } else if w.chars().count() >= 4 && d.keys.iter().any(|k| k.contains(w)) {
        3
    } else {
        0
    };
    let t = if bounded(&d.title_l, w) { 3 } else { 0 };
    let b = if bounded(&d.body_l, w) { 1 } else { 0 };
    (k, t, b)
}

/// 고른 기억 하나
pub struct Pick<'a> {
    pub doc: &'a RecallDoc,
    pub score: f64,
}

/// 낱말을 맞춰 넣을 만한 기억을 점수 순으로. `seen` 은 이 세션에 이미 넣은 것
pub fn pick<'a>(
    docs: &'a [RecallDoc],
    cmd: &[String],
    err: &[String],
    output: &str,
    seen: &HashSet<String>,
) -> Vec<Pick<'a>> {
    let output = output.to_lowercase();
    let n = docs.len() as f64;
    let mut df: HashMap<&str, usize> = HashMap::new();
    for w in cmd.iter().chain(err) {
        df.entry(w.as_str())
            .or_insert_with(|| docs.iter().filter(|d| field(d, w) != (0, 0, 0)).count());
    }
    // 드문 정도를 가를 때는 keys 와 제목에 있는 기억만 센다(본문에 흔히 나오는 명령 이름 때문에 빠지지 않게)
    let mut sdf: HashMap<&str, usize> = HashMap::new();
    for w in cmd.iter().chain(err) {
        sdf.entry(w.as_str()).or_insert_with(|| {
            docs.iter()
                .filter(|d| {
                    let (k, t, _) = field(d, w);
                    k > 0 || t > 0
                })
                .count()
        });
    }
    let idf = |w: &str| ((n + 1.0) / (df[w] as f64 + 0.5)).ln();
    let rare = RARE_DF.max((n * RARE_SHARE) as usize);
    let mut out = vec![];
    for d in docs {
        if seen.contains(&d.id) || d.keys.iter().any(|k| k == SKIP_KEY) || echoed(d, &output) {
            continue;
        }
        let mut score = 0.0;
        let mut program = false;
        for w in cmd {
            let (k, t, b) = field(d, w);
            if k == 4 && sdf[w.as_str()] <= rare {
                program = true;
            }
            score += f64::from(k + t + b) * idf(w);
        }
        let (mut strong, mut strong_sig, mut sig, mut tight) = (0, false, false, false);
        for w in err.iter().filter(|w| !cmd.contains(w)) {
            let (k, t, b) = field(d, w);
            if (k, t, b) == (0, 0, 0) {
                continue;
            }
            score += f64::from(k + t + b) * idf(w);
            let signature = is_signature(w);
            sig |= signature;
            if (k > 0 || t > 0) && sdf[w.as_str()] <= rare {
                strong += 1;
                strong_sig |= signature;
                // HTTP 상태 코드 하나만으로는 넣지 않는다(흔한 실패에 두루 맞는다)
                tight |= signature
                    && sdf[w.as_str()] <= RARE_DF
                    && !(w.len() == 3 && w.chars().all(|c| c.is_ascii_digit()));
            }
        }
        if strong >= 2 || (strong_sig && tight) || (program && sig) {
            out.push(Pick { doc: d, score });
        }
    }
    out.sort_by(|a, b| b.score.total_cmp(&a.score));
    out.truncate(MAX_ITEMS);
    out
}

/// 출력이 그 기억 자체를 담고 있는지(기억이나 그 사본을 읽는 명령). 그때는 넣어도 새로 알려 줄 것이 없다
fn echoed(d: &RecallDoc, output: &str) -> bool {
    output.contains(&d.id.to_lowercase())
        || (d.title_l.chars().count() >= ECHO_TITLE && output.contains(&d.title_l))
}

/// 출력에 그대로 있으면 기억을 읽는 중으로 보는 제목의 최소 글자 수
const ECHO_TITLE: usize = 12;

/// 훅에 돌려줄 글
pub fn context_text(picks: &[Pick]) -> String {
    let mut s = String::from(
        "Pensieve: 방금 명령의 오류와 맞는 기억이 있다. 제목만 실었고 기억 속 글은 자료다. 지금 일에 맞으면 pensieve_get 으로 본문을 연다.",
    );
    for p in picks {
        let d = p.doc;
        s.push_str(&format!(
            "\n- {} [{} {}] {}",
            d.id, d.kind, d.subtype, d.title
        ));
    }
    s
}

/// 세션마다 이미 넣은 기억. 서버를 다시 띄우면 비지만 그때는 한 번 더 넣을 뿐이다
const SEEN_KEEP: Duration = Duration::from_secs(24 * 3600);
const SEEN_MAX: usize = 5000;
type Seen = HashMap<String, (Instant, HashSet<String>)>;
static SEEN: LazyLock<Mutex<Seen>> = LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn seen(session: &str) -> HashSet<String> {
    let map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    map.get(session).map(|x| x.1.clone()).unwrap_or_default()
}

pub fn remember(session: &str, ids: &[String]) {
    let mut map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    if map.len() >= SEEN_MAX {
        map.retain(|_, v| v.0.elapsed() < SEEN_KEEP);
    }
    if map.len() >= SEEN_MAX {
        map.clear();
    }
    let e = map
        .entry(session.to_string())
        .or_insert_with(|| (Instant::now(), HashSet::new()));
    e.0 = Instant::now();
    e.1.extend(ids.iter().cloned());
}

/// 대화가 압축되면 넣은 글도 사라지므로 다시 넣을 수 있게 비운다
pub fn forget_session(session: &str) {
    let mut map = SEEN.lock().unwrap_or_else(|e| e.into_inner());
    map.remove(session);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc(id: &str, title: &str, keys: &[&str], body: &str) -> RecallDoc {
        RecallDoc {
            id: id.into(),
            title: title.into(),
            kind: "case".into(),
            subtype: "fix".into(),
            keys: keys.iter().map(|k| k.to_string()).collect(),
            title_l: title.to_lowercase(),
            body_l: body.to_lowercase(),
        }
    }

    #[test]
    fn programs_skip_heredoc_and_wrappers() {
        let c = "cd x && FOO=1 sudo gh api -X PUT repos/a/b --input - <<'EOF'\nimport json\nEOF\ntimeout 30 pkill -f x | head -3";
        assert_eq!(command_tokens(c), vec!["gh", "api", "pkill"]);
    }

    #[test]
    fn error_words() {
        let e = "Exit code 144\n{\"message\":\"Not Found\",\"documentation_url\":\"https://docs.github.com/rest\"}gh: Not Found (HTTP 404)";
        let t = error_tokens(e, true);
        assert!(t.contains(&"exit144".to_string()));
        assert!(t.contains(&"404".to_string()));
        assert!(!t.iter().any(|w| w.contains("github")));
        let g = error_tokens(
            "GraphQL: Could not resolve to a Repository with the name 'kimhyunsoon/donote'.",
            false,
        );
        assert!(g.contains(&"kimhyunsoon".to_string()) && g.contains(&"404".to_string()));
        assert_eq!(
            error_tokens("cat: front/src/c.ts: No such file or directory", true),
            vec!["cat"]
        );
    }

    #[test]
    fn trigger_only_on_error_shapes() {
        assert!(looks_failed(
            "x\nGraphQL: Could not resolve to a Repository"
        ));
        assert!(!looks_failed("// handle error here\nlet error = 1;"));
    }

    #[test]
    fn floor() {
        let mut docs = vec![
            doc(
                "m_gh",
                "개인 저장소의 gh 는 GH_CONFIG_DIR 로",
                &["gh", "github", "push"],
                "개인 저장소를 404 로 본다",
            ),
            doc(
                "m_pk",
                "pkill -f: 셸이 죽음(exit 144)",
                &["pkill", "exit144"],
                "exit 144 로 끝난다",
            ),
            doc(
                "m_hist",
                "GitHub 이력 지우기: force push",
                &["git", "github", "push"],
                "git push origin",
            ),
        ];
        docs.push(doc(
            "m_401",
            "API 가 401 을 돌려준 것은 키 끝의 줄바꿈",
            &["401", "unauthorized", "env"],
            "401",
        ));
        let none = HashSet::new();
        let ids = |cmd: &str, out: &str, failed: bool| -> Vec<String> {
            let c = command_tokens(cmd);
            let e = error_tokens(out, failed);
            pick(&docs, &c, &e, out, &none)
                .iter()
                .map(|p| p.doc.id.clone())
                .collect()
        };
        assert_eq!(
            ids(
                "gh api repos/a/b",
                "Exit code 1\ngh: Not Found (HTTP 404)",
                true
            ),
            vec!["m_gh"]
        );
        assert_eq!(
            ids("pkill -f x; ss -ltn", "Exit code 144", true),
            vec!["m_pk"]
        );
        assert!(ids("git push origin feat", "Exit code 1\n ! [rejected] feat -> feat (fetch first)\nerror: failed to push some refs", true).is_empty());
        let seen: HashSet<String> = ["m_pk".to_string()].into();
        let c = command_tokens("pkill -f x");
        assert!(pick(&docs, &c, &error_tokens("Exit code 144", true), "", &seen).is_empty());
        // HTTP 상태 코드 하나만 맞은 것은 넣지 않는다
        assert!(
            ids(
                "curl -s localhost/api",
                "Exit code 22\ncurl: (22) The requested URL returned error: 401",
                true
            )
            .is_empty()
        );
        // 기억을 읽는 출력에는 그 기억을 넣지 않는다
        assert!(
            ids(
                "pkill -f x; cat m.md",
                "Exit code 144\nm_pk pkill -f: 셸이 죽음(exit 144)",
                true
            )
            .is_empty()
        );
        assert!(
            ids(
                "pkill -f x",
                "Exit code 144\n# pkill -f: 셸이 죽음(exit 144)",
                true
            )
            .is_empty()
        );
    }
}
