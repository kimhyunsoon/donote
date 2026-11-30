//! threads, jobs, job_events 표
use serde_json::{Value, json};

use crate::core::db::{self, Result, Row};
use crate::params;

pub const MAX_PROMPT: usize = 20_000;
const TITLE: usize = 60;

#[derive(Clone)]
pub struct Job {
    pub id: i64,
    pub thread_id: i64,
    pub prompt: String,
    pub scope_path: Option<String>,
    pub status: String,
    pub base_commit: Option<String>,
    pub commit: Option<String>,
}

impl Job {
    fn of(r: &Row) -> Job {
        let text = |k: &str| db::text(r, k).map(String::from);
        Job {
            id: db::int(r, "id").unwrap_or(0),
            thread_id: db::int(r, "thread_id").unwrap_or(0),
            prompt: text("prompt").unwrap_or_default(),
            scope_path: text("scope_path"),
            status: text("status").unwrap_or_default(),
            base_commit: text("base_commit"),
            commit: text("commit"),
        }
    }
}

pub struct Thread {
    pub session: Option<String>,
    pub last_commit: Option<String>,
}

/// 요청 글 앞부분. 커밋 제목과 대화 이름에 쓴다
pub fn title(prompt: &str) -> String {
    let words = prompt
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty());
    let line = words.collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(TITLE) {
        Some((i, _)) => format!("{}...", &line[..i]),
        None => line,
    }
}

/// 요청을 줄에 세운다. 대화가 없으면 새로 만든다. 없는 대화면 None
pub fn create(prompt: &str, thread: Option<i64>, scope: Option<&str>) -> Result<Option<i64>> {
    let c = db::conn();
    db::transaction(&c, |c| {
        let thread = match thread {
            Some(id) => {
                let sql = "UPDATE threads SET updated_at = datetime('now') WHERE id = ?";
                if db::run(c, sql, params![id])?.changes == 0 {
                    return Ok(None);
                }
                id
            }
            None => {
                let sql = "INSERT INTO threads (title, scope_path) VALUES (?, ?)";
                db::run(c, sql, params![title(prompt), scope])?.last_insert_rowid
            }
        };
        let sql = "INSERT INTO jobs (thread_id, prompt, scope_path) VALUES (?, ?, ?)";
        let job = db::run(c, sql, params![thread, prompt, scope])?;
        Ok(Some(job.last_insert_rowid))
    })
}

pub fn get(id: i64) -> Result<Option<Job>> {
    let row = db::get(&db::conn(), "SELECT * FROM jobs WHERE id = ?", params![id])?;
    Ok(row.as_ref().map(Job::of))
}

pub fn running() -> Result<Vec<Job>> {
    let rows = db::all(
        &db::conn(),
        "SELECT * FROM jobs WHERE status = 'running' ORDER BY id",
        &[],
    )?;
    Ok(rows.iter().map(Job::of).collect())
}

/// 가장 먼저 온 것을 꺼내 시작한 것으로 적는다
pub fn take() -> Result<Option<Job>> {
    let c = db::conn();
    let sql = "SELECT * FROM jobs WHERE status = 'queued' ORDER BY id LIMIT 1";
    let Some(job) = db::get(&c, sql, &[])?.as_ref().map(Job::of) else {
        return Ok(None);
    };
    let sql = "UPDATE jobs SET status = 'running', started_at = datetime('now') WHERE id = ?";
    db::run(&c, sql, params![job.id])?;
    Ok(Some(job))
}

pub fn set_base(id: i64, commit: Option<&str>) -> Result<()> {
    let sql = "UPDATE jobs SET base_commit = ? WHERE id = ?";
    db::run(&db::conn(), sql, params![commit, id])?;
    Ok(())
}

/// 커밋하기 전에 적어 둔다. 커밋한 뒤 적기 전에 꺼져도 답변이 남는다
pub fn set_reply(id: i64, reply: &str, refs: &Value) -> Result<()> {
    let sql = "UPDATE jobs SET reply = ?, refs = ? WHERE id = ?";
    db::run(&db::conn(), sql, params![reply, refs.to_string(), id])?;
    Ok(())
}

pub fn done(id: i64, commit: Option<&str>) -> Result<()> {
    let sql = "UPDATE jobs SET status = 'done', \"commit\" = ?, finished_at = datetime('now') WHERE id = ?";
    db::run(&db::conn(), sql, params![commit, id])?;
    Ok(())
}

/// 반영하지 못했다. 답변은 하지 않은 일을 말하므로 남기지 않는다
pub fn fail(id: i64, status: &str, why: &str) -> Result<()> {
    let sql = "UPDATE jobs SET status = ?, error = ?, reply = NULL, refs = '[]', finished_at = datetime('now') WHERE id = ?";
    db::run(&db::conn(), sql, params![status, why, id])?;
    Ok(())
}

/// 아직 시작하지 않은 것을 취소한다
pub fn cancel_queued(id: i64, why: &str) -> Result<bool> {
    let sql = "UPDATE jobs SET status = 'cancelled', error = ?, finished_at = datetime('now') WHERE id = ? AND status = 'queued'";
    Ok(db::run(&db::conn(), sql, params![why, id])?.changes > 0)
}

pub fn reverted(id: i64) -> Result<()> {
    let sql = "UPDATE jobs SET status = 'reverted' WHERE id = ?";
    db::run(&db::conn(), sql, params![id])?;
    Ok(())
}

pub fn thread(id: i64) -> Result<Thread> {
    let sql = "SELECT claude_session_id, last_commit FROM threads WHERE id = ?";
    let row = db::get(&db::conn(), sql, params![id])?;
    let text = |k: &str| row.as_ref().and_then(|r| db::text(r, k)).map(String::from);
    Ok(Thread {
        session: text("claude_session_id"),
        last_commit: text("last_commit"),
    })
}

pub fn set_thread(id: i64, session: Option<&str>, last_commit: Option<&str>) -> Result<()> {
    let sql = "UPDATE threads SET claude_session_id = ?, last_commit = ? WHERE id = ?";
    db::run(&db::conn(), sql, params![session, last_commit, id])?;
    Ok(())
}

/// 이 작업 앞의 대화. (요청, 답변, 되돌렸는지) 오래된 것부터
pub fn recent(thread: i64, before: i64, count: i64) -> Result<Vec<(String, String, bool)>> {
    let sql = "SELECT prompt, reply, status FROM jobs WHERE thread_id = ? AND id < ? AND reply IS NOT NULL ORDER BY id DESC LIMIT ?";
    let rows = db::all(&db::conn(), sql, params![thread, before, count])?;
    let text = |r: &Row, k: &str| db::text(r, k).unwrap_or("").to_string();
    Ok(rows
        .iter()
        .rev()
        .map(|r| {
            let back = db::text(r, "status") == Some("reverted");
            (text(r, "prompt"), text(r, "reply"), back)
        })
        .collect())
}

/// 바로 앞과 같은 문구는 다시 적지 않는다
pub fn event(job: i64, kind: &str, text: &str) -> Result<()> {
    let c = db::conn();
    let sql = "SELECT seq, kind, text FROM job_events WHERE job_id = ? ORDER BY seq DESC LIMIT 1";
    let last = db::get(&c, sql, params![job])?;
    let same = |r: &Row| db::text(r, "kind") == Some(kind) && db::text(r, "text") == Some(text);
    if last.as_ref().is_some_and(same) {
        return Ok(());
    }
    let seq = last.and_then(|r| db::int(&r, "seq")).unwrap_or(0) + 1;
    let sql = "INSERT INTO job_events (job_id, seq, kind, text) VALUES (?, ?, ?, ?)";
    db::run(&c, sql, params![job, seq, kind, text])?;
    Ok(())
}

pub fn events(job: i64, after: i64) -> Result<Vec<Value>> {
    let sql = "SELECT seq, kind, text FROM job_events WHERE job_id = ? AND seq > ? ORDER BY seq";
    let rows = db::all(&db::conn(), sql, params![job, after])?;
    Ok(rows.into_iter().map(Value::Object).collect())
}

pub fn rows(thread: i64) -> Result<Vec<Row>> {
    let sql = "SELECT * FROM jobs WHERE thread_id = ? ORDER BY id";
    db::all(&db::conn(), sql, params![thread])
}

pub fn row(id: i64) -> Result<Option<Row>> {
    let sql = "SELECT * FROM jobs WHERE id = ?";
    db::get(&db::conn(), sql, params![id])
}

/// 최근에 쓴 대화부터. 끝나지 않은 작업의 번호를 함께 준다
pub fn threads() -> Result<Vec<Value>> {
    let c = db::conn();
    let sql = "SELECT id, thread_id FROM jobs WHERE status IN ('queued', 'running') ORDER BY id";
    let active = db::all(&c, sql, &[])?;
    let sql = "SELECT id, title, scope_path, updated_at FROM threads ORDER BY updated_at DESC, id DESC LIMIT 200";
    let rows = db::all(&c, sql, &[])?;
    Ok(rows
        .iter()
        .map(|r| {
            let id = db::int(r, "id");
            let jobs: Vec<i64> = active
                .iter()
                .filter(|a| db::int(a, "thread_id") == id)
                .filter_map(|a| db::int(a, "id"))
                .collect();
            json!({
                "id": id, "title": r["title"], "scopePath": r["scope_path"],
                "updatedAt": r["updated_at"], "active": jobs,
            })
        })
        .collect())
}

pub fn thread_row(id: i64) -> Result<Option<Value>> {
    let sql = "SELECT id, title, scope_path, updated_at FROM threads WHERE id = ?";
    Ok(db::get(&db::conn(), sql, params![id])?.map(|r| {
        json!({ "id": r["id"], "title": r["title"], "scopePath": r["scope_path"], "updatedAt": r["updated_at"] })
    }))
}
