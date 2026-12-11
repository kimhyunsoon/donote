//! 아직 커밋하지 않은 편집. 받은 즉시 DB 에 남기고, 편집이 멈추면 커밋 하나로 묶는다.
//! 화면은 커밋 위에 이것을 얹어 읽는다
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::config::CONFIG;
use crate::core::db::{self, DbError};
use crate::docs::check::Docs;
use crate::docs::library::Snapshot;
use crate::docs::merge;
use crate::docs::repo::{Author, Error as Git};
use crate::params;
use crate::store::{self, Lock};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Result<T> = std::result::Result<T, Error>;

const CHECK: Duration = Duration::from_millis(500);
const NO_TITLE: &str = "제목 없는 페이지";

/// 남긴 편집이 바뀔 때마다 는다
static VERSION: AtomicU64 = AtomicU64::new(0);
static CACHE: Mutex<Option<Cached>> = Mutex::new(None);
/// 마지막 편집. 없으면 커밋할 것이 없다
static LAST: Mutex<Option<Instant>> = Mutex::new(None);

struct Cached {
    version: u64,
    head: Option<String>,
    now: Arc<Snapshot>,
}

struct Rows {
    base: Option<String>,
    changes: Vec<(String, Option<String>)>,
    /// 마지막으로 고친 때(초)
    at: BTreeMap<String, i64>,
}

fn rows() -> db::Result<Rows> {
    let rows = db::all(
        &db::conn(),
        "SELECT path, text, base, at FROM pending ORDER BY path",
        &[],
    )?;
    let text = |r: &db::Row, k: &str| db::text(r, k).map(String::from);
    Ok(Rows {
        base: rows.first().and_then(|r| text(r, "base")),
        changes: rows
            .iter()
            .map(|r| (text(r, "path").unwrap_or_default(), text(r, "text")))
            .collect(),
        at: rows
            .iter()
            .filter_map(|r| Some((text(r, "path")?, db::int(r, "at")?)))
            .collect(),
    })
}

/// 문서마다 남긴 편집의 시각. 본문은 읽지 않는다
fn row_times() -> db::Result<BTreeMap<String, i64>> {
    let rows = db::all(&db::conn(), "SELECT path, at FROM pending", &[])?;
    Ok(rows
        .iter()
        .filter_map(|r| Some((db::text(r, "path")?.to_string(), db::int(r, "at")?)))
        .collect())
}

/// 남긴 편집이 얹힌 커밋. 남긴 것이 없으면 None
fn stored_base() -> db::Result<Option<Option<String>>> {
    let row = db::get(&db::conn(), "SELECT base FROM pending LIMIT 1", &[])?;
    Ok(row.map(|r| db::text(&r, "base").map(String::from)))
}

fn has_rows() -> db::Result<bool> {
    Ok(db::get(&db::conn(), "SELECT 1 FROM pending LIMIT 1", &[])?.is_some())
}

/// 남긴 편집 전체를 바꾼다
fn put(base: Option<&str>, changes: &[(String, Option<String>)]) -> db::Result<()> {
    let before = rows()?;
    let now = chrono::Utc::now().timestamp();
    let at = |path: &str, text: &Option<String>| {
        let same = before.changes.iter().any(|(p, t)| p == path && t == text);
        before.at.get(path).filter(|_| same).copied().unwrap_or(now)
    };
    {
        let c = db::conn();
        db::transaction::<_, DbError>(&c, |c| {
            db::run(c, "DELETE FROM pending", &[])?;
            for (path, text) in changes {
                db::run(
                    c,
                    "INSERT INTO pending (path, text, base, at) VALUES (?, ?, ?, ?)",
                    params![path, text.clone(), base, at(path, text)],
                )?;
            }
            Ok(())
        })?;
    }
    VERSION.fetch_add(1, Ordering::SeqCst);
    touch((!changes.is_empty()).then(Instant::now));
    Ok(())
}

/// 고친 문서의 행만 바꾼다. 커밋과 같아진 문서는 행을 지운다
fn patch(head: &Snapshot, next: &Snapshot, paths: &BTreeSet<&String>) -> db::Result<()> {
    let now = chrono::Utc::now().timestamp();
    let text = |s: &Snapshot, p: &str| s.docs.get(p).map(|d| d.text.clone());
    {
        let c = db::conn();
        db::transaction::<_, DbError>(&c, |c| {
            for path in paths {
                let after = text(next, path);
                if after == text(head, path) {
                    db::run(
                        c,
                        "DELETE FROM pending WHERE path = ?",
                        params![path.as_str()],
                    )?;
                    continue;
                }
                db::run(
                    c,
                    "INSERT INTO pending (path, text, base, at) VALUES (?, ?, ?, ?) \
                     ON CONFLICT (path) DO UPDATE SET base = excluded.base, \
                     at = CASE WHEN pending.text IS excluded.text THEN pending.at ELSE excluded.at END, \
                     text = excluded.text",
                    params![path.as_str(), after, head.commit.clone(), now],
                )?;
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn touch(at: Option<Instant>) {
    *LAST.lock().unwrap_or_else(|e| e.into_inner()) = at;
}

/// 커밋에 편집을 얹는다. 편집을 시작한 뒤에 다른 커밋이 들어왔으면 합치고, 겹친 문서는 편집을 쓴다
fn overlay(head: Arc<Snapshot>, rows: Rows) -> Result<Arc<Snapshot>> {
    if rows.changes.is_empty() {
        return Ok(head);
    }
    if rows.base == head.commit {
        return Ok(Arc::new(head.with(rows.changes)));
    }
    let before = match &rows.base {
        Some(c) => store::repo().snapshot_at(c).map_err(|e| e.to_string())?,
        None => Snapshot::new(None, Default::default()),
    };
    let mine = before.with(rows.changes).to_docs();
    let (docs, clean) = merge::join(&before.to_docs(), &head.to_docs(), &mine);
    if !clean {
        tracing::warn!("edits overlap another commit, kept the edits");
    }
    Ok(Arc::new(head.with(diff(&head, &docs))))
}

fn diff(from: &Snapshot, to: &Docs) -> Vec<(String, Option<String>)> {
    let paths: BTreeSet<&String> = from.docs.keys().chain(to.keys()).collect();
    paths
        .into_iter()
        .filter(|p| from.docs.get(*p).map(|d| &d.text) != to.get(*p))
        .map(|p| (p.clone(), to.get(p).cloned()))
        .collect()
}

/// 화면이 보는 문서
pub fn current() -> Result<Arc<Snapshot>> {
    let repo = store::repo();
    let version = VERSION.load(Ordering::SeqCst);
    let head = repo.head().map_err(|e| e.to_string())?;
    {
        let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = cache
            .as_ref()
            .filter(|c| c.version == version && c.head == head)
        {
            return Ok(c.now.clone());
        }
    }
    // 편집을 먼저 읽는다. 그 뒤에 커밋이 들어와도 합치므로 편집이 빠져 보이지 않는다
    let rows = rows()?;
    let head = repo.snapshot().map_err(|e| e.to_string())?;
    let commit = head.commit.clone();
    let now = overlay(head, rows)?;
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cached {
        version,
        head: commit,
        now: now.clone(),
    });
    Ok(now)
}

/// 문서마다 마지막으로 고친 때(초). 커밋과 아직 커밋하지 않은 편집에서 본다
pub fn times() -> Result<BTreeMap<String, i64>> {
    let rows = row_times()?;
    let mut out = match store::repo().head().map_err(|e| e.to_string())? {
        Some(head) => {
            let times = store::repo().times(&head).map_err(|e| e.to_string())?;
            times.as_ref().clone()
        }
        None => BTreeMap::new(),
    };
    out.extend(rows);
    Ok(out)
}

/// 검사를 통과한 문서를 남긴다. 커밋과 같아졌으면 남는 것이 없다.
/// `next` 는 지금 보이는 문서에서 `paths` 만 고친 것이다
pub fn save(_lock: &Lock, next: &Arc<Snapshot>, paths: &[String]) -> Result<()> {
    let head = store::repo().snapshot().map_err(|e| e.to_string())?;
    if stored_base()?.is_some_and(|base| base != head.commit) {
        // 편집을 시작한 뒤에 커밋이 들어왔다. 지금 커밋에 맞춰 모두 다시 쓴다
        let changes = diff(&head, &next.to_docs());
        return Ok(put(head.commit.as_deref(), &changes)?);
    }
    let paths: BTreeSet<&String> = paths.iter().collect();
    patch(&head, next, &paths)?;
    let version = VERSION.fetch_add(1, Ordering::SeqCst) + 1;
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some(Cached {
        version,
        head: head.commit.clone(),
        now: next.clone(),
    });
    touch(has_rows()?.then(Instant::now));
    Ok(())
}

/// 쌓인 편집을 커밋 하나로 묶는다. 바뀐 문서만 쓰고, 커밋한 문서는 다시 읽지 않는다.
/// 커밋한 뒤 지우기 전에 꺼져도 다시 하면 바뀐 것이 없다
pub fn flush(_lock: &Lock) -> Result<()> {
    let repo = store::repo();
    loop {
        let rows = rows()?;
        if rows.changes.is_empty() {
            touch(None);
            return Ok(());
        }
        let head = repo.snapshot().map_err(|e| e.to_string())?;
        let moved = rows.base != head.commit;
        let now = overlay(head.clone(), rows)?;
        if moved {
            let problems = now.problems(&store::known()?);
            if !problems.is_empty() {
                touch(Some(Instant::now()));
                return Err(format!("edits do not fit: {}", problems.join(" / ")).into());
            }
        }
        let paths = now.differ_from(&head);
        let message = message(&head, &now);
        match repo.commit_changes(&now, &paths, Author::Manual, &message) {
            Ok(_) => return Ok(put(None, &[])?),
            Err(Git::Stale) => continue,
            Err(e) => {
                touch(Some(Instant::now()));
                return Err(e.to_string().into());
            }
        }
    }
}

/// 바뀐 페이지의 제목. 둘 넘게 바뀌었으면 첫 제목 뒤에 나머지 개수를 붙인다
pub fn titles(before: &Snapshot, after: &Snapshot) -> String {
    let mut titles: Vec<String> = vec![];
    for path in after.differ_from(before) {
        let title = after.title(&path).or_else(|| before.title(&path));
        let title = title
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| NO_TITLE.into());
        if !titles.contains(&title) {
            titles.push(title);
        }
    }
    match titles.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, rest @ ..] => format!("{first} 외 {}", rest.len()),
    }
}

/// 화면 편집의 커밋 메시지
pub fn message(before: &Snapshot, after: &Snapshot) -> String {
    match titles(before, after) {
        t if t.is_empty() => "고침".into(),
        t => format!("{t}: 고침"),
    }
}

/// 편집이 멈추면 커밋한다. 서버가 꺼지기 전에 남은 편집도 이어서 센다
pub fn start() -> db::Result<()> {
    if has_rows()? {
        touch(Some(Instant::now()));
    }
    let idle = Duration::from_secs(CONFIG.commit_seconds);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(CHECK).await;
            let due = LAST
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .is_some_and(|t| t.elapsed() >= idle);
            if !due {
                continue;
            }
            let done = tokio::task::spawn_blocking(|| flush(&store::write_lock())).await;
            match done {
                Ok(Ok(())) => {}
                Ok(Err(e)) => tracing::error!("commit edits: {e}"),
                Err(e) => tracing::error!("commit edits: {e}"),
            }
        }
    });
    Ok(())
}
