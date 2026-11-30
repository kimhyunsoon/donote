//! claude 프로세스 하나
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, Command};
use tokio::sync::watch;
use tokio::time::{Instant, sleep_until, timeout};

use super::Options;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Edit,
    Research,
}

pub struct Job {
    pub kind: Kind,
    pub prompt: String,
    /// (대화 id, 이어가기인지). 조사 실행에는 없다
    pub session: Option<(String, bool)>,
}

/// 실패 이유. 화면 문구는 backend 가 정한다
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Failure {
    Login,
    Limit,
    NoSession,
    Cancelled,
    Timeout,
    /// 결과 없이 끝났거나 출력을 읽을 수 없다
    Broken,
    Failed,
}

impl Failure {
    pub fn as_str(self) -> &'static str {
        match self {
            Failure::Login => "login",
            Failure::Limit => "limit",
            Failure::NoSession => "no_session",
            Failure::Cancelled => "cancelled",
            Failure::Timeout => "timeout",
            Failure::Broken => "broken",
            Failure::Failed => "failed",
        }
    }
}

const EDIT_TOOLS: &str = "Read,Write,Edit,Glob,Grep";
const RESEARCH_TOOLS: &str = "WebSearch,WebFetch";
const EDIT_SCHEMA: &str = r#"{"type":"object","additionalProperties":false,"properties":{"reply":{"type":"string","description":"사용자에게 보여 줄 마크다운 답변"},"refs":{"type":"array","description":"답변과 관련 있는 문서","items":{"type":"object","additionalProperties":false,"properties":{"path":{"type":"string"},"rowIds":{"type":"array","items":{"type":"string"}}},"required":["path"]}},"remove":{"type":"array","description":"지울 문서의 경로. 없으면 빈 목록","items":{"type":"string"}},"research":{"type":["string","null"],"description":"웹에서 조사할 질문 하나(500자 이하). 없으면 null"}},"required":["reply","refs","remove","research"]}"#;
const RESEARCH_SCHEMA: &str = r#"{"type":"object","additionalProperties":false,"properties":{"answer":{"type":"string","description":"조사한 내용"},"sources":{"type":"array","description":"출처 주소","items":{"type":"string"}}},"required":["answer","sources"]}"#;

/// 출력 한 줄의 한도. 도구가 읽은 문서(1MB 까지)가 이스케이프되어 한 줄에 들어온다
const MAX_LINE: usize = 16 * 1024 * 1024;
const MAX_STDERR: u64 = 64 * 1024;
/// 결과를 낸 뒤나 멈추라고 한 뒤 스스로 끝나기를 기다리는 시간
const GRACE: Duration = Duration::from_secs(3);

/// 이 이름들만 claude 에 넘긴다. AGENT_TOKEN 과 API 키는 넘기지 않는다
const PASSED: [&str; 8] = [
    "PATH",
    "HOME",
    "TZ",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "CLAUDE_CONFIG_DIR",
    "CLAUDE_CODE_OAUTH_TOKEN",
];
const SET: [(&str, &str); 4] = [
    ("DISABLE_AUTOUPDATER", "1"),
    ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    // 대화 밖에 남는 기억은 다음 작업이 지시로 읽을 수 있다
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
    // 로그인 풀림과 사용량 한도를 몇 분씩 되풀이하지 않고 바로 알린다
    ("CLAUDE_CODE_MAX_RETRIES", "3"),
];

pub fn command(o: &Options) -> Command {
    let mut c = Command::new(&o.bin);
    c.env_clear()
        .envs(
            PASSED
                .iter()
                .filter_map(|k| Some((k, std::env::var_os(k)?))),
        )
        .envs(SET)
        .kill_on_drop(true)
        .process_group(0);
    // SAFETY: prctl 은 포크 뒤에 불러도 되는 함수다
    unsafe {
        c.pre_exec(|| {
            // 실행기가 갑자기 죽어도 claude 가 남아 사본을 계속 쓰지 않게 한다
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    c
}

fn args(o: &Options, job: &Job) -> Vec<String> {
    let mut a: Vec<String> = [
        "-p",
        "--restricted",
        "--strict-mcp-config",
        "--disable-slash-commands",
        "--permission-prompts",
        "none",
        "--output-format",
        "stream-json",
        "--verbose",
        "--model",
        &o.model,
    ]
    .map(String::from)
    .to_vec();
    let mut add = |list: &[&str]| a.extend(list.iter().map(|s| s.to_string()));
    match job.kind {
        Kind::Edit => {
            let rules = o.rules.to_string_lossy();
            add(&["--permission-mode", "acceptEdits"]);
            add(&["--tools", EDIT_TOOLS]);
            add(&["--append-system-prompt-file", &rules]);
            add(&["--max-turns", "60", "--json-schema", EDIT_SCHEMA]);
            match &job.session {
                Some((id, true)) => add(&["--resume", id]),
                Some((id, false)) => add(&["--session-id", id]),
                None => {}
            }
        }
        Kind::Research => {
            add(&["--tools", RESEARCH_TOOLS, "--allowedTools", RESEARCH_TOOLS]);
            add(&["--no-session-persistence", "--max-turns", "30"]);
            add(&["--json-schema", RESEARCH_SCHEMA]);
        }
    }
    a
}

pub async fn run(
    o: &Options,
    job: Job,
    mut cancel: watch::Receiver<bool>,
    event: impl Fn(Value),
) -> Result<Value, Failure> {
    let dir = match job.kind {
        Kind::Edit => o.work.join("docs"),
        Kind::Research => o.work.join("research"),
    };
    if job.kind == Kind::Research {
        empty(&dir).map_err(|e| broken("research folder", &e))?;
    }
    let mut child = command(o)
        .args(args(o, &job))
        .current_dir(&dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| broken("spawn", &e))?;
    let group = child.id();
    let (Some(mut stdin), Some(stdout), Some(stderr)) =
        (child.stdin.take(), child.stdout.take(), child.stderr.take())
    else {
        return Err(Failure::Broken);
    };
    let prompt = job.prompt;
    tokio::spawn(async move {
        let _ = stdin.write_all(prompt.as_bytes()).await;
    });
    let errors = tokio::spawn(async move {
        let mut text = String::new();
        let mut limited = stderr.take(MAX_STDERR);
        let _ = limited.read_to_string(&mut text).await;
        // 넘치는 출력을 읽어 주지 않으면 claude 가 쓰다가 멈춘다
        let _ = tokio::io::copy(&mut limited.into_inner(), &mut tokio::io::sink()).await;
        text
    });

    let mut reader = BufReader::new(stdout);
    let mut out = Output::default();
    let deadline = Instant::now() + Duration::from_secs(o.seconds);
    let stopped = loop {
        tokio::select! {
            line = next_line(&mut reader) => match line {
                Ok(Some(line)) => out.line(&line, &dir, &event),
                Ok(None) => break None,
                Err(e) => break Some(broken("stdout", &e)),
            },
            _ = cancelled(&mut cancel) => break Some(Failure::Cancelled),
            _ = sleep_until(deadline) => break Some(Failure::Timeout),
        }
        if out.result.is_some() {
            break None;
        }
    };
    finish(&mut child, group, stopped.is_none()).await;
    let text = timeout(GRACE, errors).await;
    let text = text.ok().and_then(|t| t.ok()).unwrap_or_default();
    if let Some(f) = stopped {
        return Err(f);
    }
    out.finish(&text)
}

fn broken(what: &str, e: &std::io::Error) -> Failure {
    tracing::error!("claude {what}: {e}");
    Failure::Broken
}

fn empty(dir: &Path) -> std::io::Result<()> {
    if dir.symlink_metadata().is_ok() {
        std::fs::remove_dir_all(dir)?;
    }
    std::fs::create_dir_all(dir)
}

async fn cancelled(cancel: &mut watch::Receiver<bool>) {
    if cancel.wait_for(|c| *c).await.is_err() {
        std::future::pending::<()>().await;
    }
}

/// 남은 자식까지 모두 끝낸다. 돌아온 뒤에는 아무도 사본을 쓰지 않는다
async fn finish(child: &mut Child, group: Option<u32>, wait: bool) {
    let signal = |s: i32| {
        if let Some(pid) = group.and_then(|p| i32::try_from(p).ok()) {
            // SAFETY: 이 실행기가 만든 프로세스 그룹에만 보낸다
            unsafe { libc::kill(-pid, s) };
        }
    };
    if !wait {
        signal(libc::SIGTERM);
    }
    let _ = timeout(GRACE, child.wait()).await;
    signal(libc::SIGKILL);
    let _ = child.wait().await;
}

async fn next_line(r: &mut (impl AsyncBufRead + Unpin)) -> std::io::Result<Option<Vec<u8>>> {
    let mut line = vec![];
    let mut limited = r.take(MAX_LINE as u64);
    limited.read_until(b'\n', &mut line).await?;
    if line.len() >= MAX_LINE {
        return Err(std::io::Error::other("line too long"));
    }
    Ok((!line.is_empty()).then_some(line))
}

#[derive(Default)]
struct Output {
    result: Option<Value>,
    /// 마지막 API 오류의 이름
    error: Option<String>,
}

impl Output {
    fn line(&mut self, line: &[u8], dir: &Path, event: &impl Fn(Value)) {
        let Ok(v) = serde_json::from_slice::<Value>(line) else {
            tracing::warn!(
                "claude wrote a line that is not JSON ({} bytes)",
                line.len()
            );
            return;
        };
        match v["type"].as_str() {
            Some("result") => self.result = Some(v),
            Some("assistant") => {
                if let Some(e) = v["error"].as_str() {
                    self.error = Some(e.to_string());
                }
                for block in v["message"]["content"].as_array().into_iter().flatten() {
                    if block["type"] == "tool_use"
                        && let Some(tool) = block["name"].as_str()
                    {
                        event(tool_event(tool, &block["input"], dir));
                    }
                }
            }
            _ => {}
        }
    }

    fn finish(self, stderr: &str) -> Result<Value, Failure> {
        let r = self.result.unwrap_or(Value::Null);
        // 로그인이 풀린 결과도 subtype 은 success 다
        if r["is_error"] == false && r["structured_output"].is_object() {
            return Ok(r["structured_output"].clone());
        }
        let said = |what: &str| r["errors"].to_string().contains(what) || stderr.contains(what);
        let status = r["api_error_status"].as_i64();
        let error = self.error.as_deref();
        let failure = if said("No conversation found") {
            Failure::NoSession
        } else if status == Some(401) || error == Some("authentication_failed") {
            Failure::Login
        } else if status == Some(429) || error == Some("rate_limit") {
            Failure::Limit
        } else if r.is_null() {
            Failure::Broken
        } else {
            Failure::Failed
        };
        tracing::warn!(
            "claude {}: subtype {}, reason {}, status {status:?}, error {error:?}, stderr {}",
            failure.as_str(),
            r["subtype"],
            r["terminal_reason"],
            stderr.chars().take(300).collect::<String>().escape_debug(),
        );
        Err(failure)
    }
}

/// 도구 이름과, 사본 안의 파일이면 그 경로만
fn tool_event(tool: &str, input: &Value, dir: &Path) -> Value {
    let path = input["file_path"].as_str().and_then(|p| {
        let p = Path::new(p);
        let inside = if p.is_absolute() {
            p.strip_prefix(dir).ok()?
        } else {
            p
        };
        Some(format!("/{}", inside.to_str()?))
    });
    json!({ "tool": tool, "path": path })
}
