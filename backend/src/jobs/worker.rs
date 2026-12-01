//! 줄에 선 작업을 하나씩 처리한다
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{Notify, watch};
use tokio::time::Instant;

use super::apply::{self, Applied};
use super::run::{self, Failure, Finished, Runner, blocking};
use super::table::{self, Job};
use super::{agent, copy};
use crate::config::CONFIG;
use crate::core::db;
use crate::store;

static WAKE: Notify = Notify::const_new();
static NOW: Mutex<Option<Now>> = Mutex::new(None);

struct Now {
    job: i64,
    stop: watch::Sender<bool>,
    /// 반영하기 시작했으면 멈추지 않는다
    saving: bool,
}

fn now() -> MutexGuard<'static, Option<Now>> {
    NOW.lock().unwrap_or_else(|e| e.into_inner())
}

/// 새 작업이 줄에 섰다
pub fn wake() {
    WAKE.notify_one();
}

/// 앞선 서버가 처리하다 만 것을 정리하고 처리를 시작한다
pub fn start() -> db::Result<()> {
    let left = table::running()?;
    for job in &left {
        settle(job)?;
    }
    tokio::spawn(async move {
        if !left.is_empty()
            && let Err(e) = agent::cancel().await
        {
            tracing::warn!("agent: {e}");
        }
        work().await;
    });
    Ok(())
}

/// 커밋까지 했으면 끝난 것이고, 아니면 원본이 그대로이므로 실패다
fn settle(job: &Job) -> db::Result<()> {
    let repo = store::repo();
    let found = match repo.head() {
        Ok(Some(head)) => repo
            .find(job.base_commit.as_deref(), &head, &apply::mark(job.id))
            .unwrap_or_else(|e| {
                tracing::error!("find commit: {e}");
                None
            }),
        _ => None,
    };
    table::set_thread(job.thread_id, None, None)?;
    match found {
        Some(c) => table::done(job.id, Some(&c), 0),
        None => table::fail(job.id, "failed", run::INTERRUPTED),
    }
}

async fn work() {
    loop {
        match take() {
            Ok(Some((job, stopped))) => {
                // 처리하다 죽어도 다음 작업은 이어 간다
                let id = job.id;
                let thread = job.thread_id;
                if let Err(e) = tokio::spawn(one(job, stopped)).await {
                    tracing::error!("job {id}: {e}");
                    end_failed(id, thread, true, &Failure::Failed);
                }
                *now() = None;
            }
            Ok(None) => WAKE.notified().await,
            Err(e) => {
                tracing::error!("job queue: {e}");
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
        }
    }
}

/// 꺼낸 것은 바로 취소할 수 있다
fn take() -> db::Result<Option<(Job, watch::Receiver<bool>)>> {
    let mut running = now();
    let Some(job) = table::take()? else {
        return Ok(None);
    };
    let (stop, stopped) = watch::channel(false);
    *running = Some(Now {
        job: job.id,
        stop,
        saving: false,
    });
    Ok(Some((job, stopped)))
}

/// `started` 는 claude 를 실행했는지. 버린 수정을 했다고 기억하는 세션은 잇지 않는다
fn end_failed(job: i64, thread: i64, started: bool, f: &Failure) {
    let forget = if started {
        table::set_thread(thread, None, None)
    } else {
        Ok(())
    };
    if let Err(e) = forget.and_then(|()| table::fail(job, f.status(), f.text())) {
        tracing::error!("job {job}: {e}");
    }
}

async fn one(job: Job, stopped: watch::Receiver<bool>) {
    let deadline = Instant::now() + Duration::from_secs(CONFIG.job_seconds);
    let runner = Runner::new(job.clone(), stopped, deadline);
    let out = match runner.run().await {
        Ok(_) if !begin_saving() => Err(Failure::Cancelled),
        out => out,
    };
    if out.is_err()
        && let Err(e) = agent::cancel().await
    {
        tracing::warn!("agent: {e}");
    }
    let ended = match out {
        Ok(f) => {
            if f.docs.is_some() {
                runner.event("save", "저장하는 중");
            }
            let job = job.clone();
            blocking(move || save(&job, f)).await.unwrap_or_else(|e| {
                tracing::error!("save: {e}");
                Some(Failure::Failed)
            })
        }
        Err(f) => Some(f),
    };
    if let Some(f) = ended {
        tracing::info!("job {} {}: {}", job.id, f.status(), f.text());
        end_failed(job.id, job.thread_id, runner.started(), &f);
    }
    if let Err(e) = blocking(|| Ok(copy::clear()?)).await {
        tracing::warn!("clear copy: {e}");
    }
}

fn begin_saving() -> bool {
    match now().as_mut() {
        Some(n) if !*n.stop.borrow() => {
            n.saving = true;
            true
        }
        _ => false,
    }
}

fn save(job: &Job, f: Finished) -> apply::Result<Option<Failure>> {
    let base = f.base.commit.as_deref();
    let (mut commit, mut left) = (None, 0);
    table::set_reply(job.id, &f.reply, &f.refs)?;
    if let Some(docs) = &f.docs {
        match apply::apply(job, base, &f.base.to_docs(), docs)? {
            Applied::Saved { commit: c, kept } => (commit, left) = (c, kept as i64),
            Applied::Conflict => {
                table::set_thread(job.thread_id, None, None)?;
                table::fail(job.id, "conflict", run::CONFLICT)?;
                return Ok(None);
            }
        }
    }
    let after = store::repo().snapshot().map_err(|e| e.to_string())?;
    table::set_reply(job.id, &f.reply, &run::clean_refs(&f.refs, &after))?;
    table::set_thread(job.thread_id, Some(&f.session), base)?;
    table::done(job.id, commit.as_deref(), left)?;
    Ok(None)
}

pub enum Cancelled {
    Done,
    /// 이미 끝났거나 반영하고 있다
    TooLate,
}

pub fn cancel(id: i64) -> db::Result<Cancelled> {
    let running = now();
    if let Some(n) = running.as_ref().filter(|n| n.job == id) {
        if n.saving {
            return Ok(Cancelled::TooLate);
        }
        n.stop.send_replace(true);
        return Ok(Cancelled::Done);
    }
    Ok(if table::cancel_queued(id, run::CANCELLED)? {
        Cancelled::Done
    } else {
        Cancelled::TooLate
    })
}
