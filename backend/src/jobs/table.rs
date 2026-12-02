//! threads, jobs, job_events 표
use serde_json::{Value, json};

use crate::core::db::{self, Result, Row};
use crate::{params, socket};

pub const MAX_PROMPT: usize = 20_000;
const TITLE: usize = 60;

#[derive(Clone)]
pub struct Job {
    pub id: i64,
    pub thread_id: i64,
    pub user: Option<i64>,
    pub prompt: String,
    /// 요청 글의 조각
    pub c: Vec<Value>,
    /// 요청한 페이지. 모든 페이지면 None
    pub page: Option<String>,
    /// 요청을 적은 블럭
    pub block: Option<String>,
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
            user: db::int(r, "user_id"),
            prompt: text("prompt").unwrap_or_default(),
            c: pieces(r),
            page: text("page"),
            block: text("block"),
            status: text("status").unwrap_or_default(),
            base_commit: text("base_commit"),
            commit: text("commit"),
        }
    }
}

/// 조각이 없는 요청은 글자뿐이다
pub fn pieces(r: &Row) -> Vec<Value> {
    db::text(r, "c")
        .and_then(|s| serde_json::from_str::<Vec<Value>>(s).ok())
        .unwrap_or_else(|| vec![json!(db::text(r, "prompt").unwrap_or(""))])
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

pub struct New<'a> {
    pub user: Option<i64>,
    pub prompt: &'a str,
    pub c: &'a [Value],
    pub page: Option<&'a str>,
    pub block: Option<&'a str>,
    /// 이어 갈 대화
    pub thread: Option<i64>,
}

pub enum Created {
    Job(i64),
    NoThread,
    /// 그 블럭의 요청이 아직 끝나지 않았다
    Busy,
}

/// 요청을 줄에 세운다. 이어 갈 대화가 없으면 새로 만든다
pub fn create(n: &New) -> Result<Created> {
    let c = db::conn();
    let out = db::transaction(&c, |c| {
        if let Some(b) = n.block {
            let sql = "SELECT id FROM jobs WHERE block = ? AND status IN ('queued', 'running')";
            if db::get(c, sql, params![b])?.is_some() {
                return Ok(Created::Busy);
            }
        }
        let thread = match n.thread {
            Some(id) => {
                let sql = "UPDATE threads SET updated_at = datetime('now') WHERE id = ?";
                if db::run(c, sql, params![id])?.changes == 0 {
                    return Ok(Created::NoThread);
                }
                id
            }
            None => {
                let sql = "INSERT INTO threads (title) VALUES (?)";
                db::run(c, sql, params![title(n.prompt)])?.last_insert_rowid
            }
        };
        let sql = "INSERT INTO jobs (thread_id, user_id, prompt, c, page, block) VALUES (?, ?, ?, ?, ?, ?)";
        let pieces = Value::Array(n.c.to_vec()).to_string();
        let row = params![thread, n.user, n.prompt, pieces, n.page, n.block];
        let job = db::run(c, sql, row)?;
        Ok::<_, db::DbError>(Created::Job(job.last_insert_rowid))
    });
    if let Ok(Created::Job(id)) = out {
        socket::job(id);
    }
    out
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
    socket::job(job.id);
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

pub fn done(id: i64, commit: Option<&str>, kept: i64) -> Result<()> {
    let sql = "UPDATE jobs SET status = 'done', \"commit\" = ?, kept = ?, finished_at = datetime('now') WHERE id = ?";
    db::run(&db::conn(), sql, params![commit, kept, id])?;
    socket::job(id);
    Ok(())
}

/// 반영하지 못했다. 답변은 하지 않은 일을 말하므로 남기지 않는다
pub fn fail(id: i64, status: &str, why: &str) -> Result<()> {
    let sql = "UPDATE jobs SET status = ?, error = ?, reply = NULL, refs = '[]', finished_at = datetime('now') WHERE id = ?";
    db::run(&db::conn(), sql, params![status, why, id])?;
    socket::job(id);
    Ok(())
}

/// 아직 시작하지 않은 것을 취소한다
pub fn cancel_queued(id: i64, why: &str) -> Result<bool> {
    let sql = "UPDATE jobs SET status = 'cancelled', error = ?, finished_at = datetime('now') WHERE id = ? AND status = 'queued'";
    let done = db::run(&db::conn(), sql, params![why, id])?.changes > 0;
    if done {
        socket::job(id);
    }
    Ok(done)
}

pub enum Removed {
    Done,
    Missing,
    /// 끝나지 않은 것은 지우지 않는다
    Active,
}

/// 끝난 요청의 기록을 지운다. 문서는 그대로다. 대화에 남은 요청이 없으면 대화도 지운다
pub fn remove(id: i64) -> Result<Removed> {
    let c = db::conn();
    let out = db::transaction(&c, |c| {
        let sql = "SELECT thread_id, status FROM jobs WHERE id = ?";
        let Some(r) = db::get(c, sql, params![id])? else {
            return Ok(Removed::Missing);
        };
        if matches!(db::text(&r, "status"), Some("queued" | "running")) {
            return Ok(Removed::Active);
        }
        db::run(c, "DELETE FROM job_events WHERE job_id = ?", params![id])?;
        db::run(c, "DELETE FROM jobs WHERE id = ?", params![id])?;
        let thread = db::int(&r, "thread_id");
        let sql = "DELETE FROM threads WHERE id = ? AND NOT EXISTS (SELECT 1 FROM jobs WHERE thread_id = ?)";
        db::run(c, sql, params![thread, thread])?;
        Ok::<_, db::DbError>(Removed::Done)
    });
    drop(c);
    if let Ok(Removed::Done) = out {
        socket::job(id);
    }
    out
}

pub fn reverted(id: i64) -> Result<()> {
    let sql = "UPDATE jobs SET status = 'reverted' WHERE id = ?";
    db::run(&db::conn(), sql, params![id])?;
    socket::job(id);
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
    socket::job(job);
    Ok(())
}

/// 지금 하는 일
pub fn note(job: i64) -> Result<Option<String>> {
    let sql = "SELECT text FROM job_events WHERE job_id = ? ORDER BY seq DESC LIMIT 1";
    let row = db::get(&db::conn(), sql, params![job])?;
    Ok(row.and_then(|r| db::text(&r, "text").map(String::from)))
}

pub fn row(id: i64) -> Result<Option<Row>> {
    let sql = "SELECT * FROM jobs WHERE id = ?";
    db::get(&db::conn(), sql, params![id])
}

/// 끝나지 않은 것. 처리하는 순서다
pub fn active() -> Result<Vec<Row>> {
    let sql = "SELECT * FROM jobs WHERE status IN ('queued', 'running') ORDER BY id";
    db::all(&db::conn(), sql, &[])
}

/// 새것부터. `page` 가 있으면 그 페이지에서 요청한 것
pub fn list(page: Option<&str>, before: Option<i64>, count: i64) -> Result<Vec<Row>> {
    let sql = "SELECT * FROM jobs WHERE (? IS NULL OR page = ?) AND (? IS NULL OR id < ?) ORDER BY id DESC LIMIT ?";
    db::all(&db::conn(), sql, params![page, page, before, before, count])
}
