//! 문서 저장소를 하루 한 번 다른 저장소로 보낸다.
//! 쌓인 편집을 커밋한 뒤 잠금 없이 보내므로 보내는 동안에도 문서를 쓸 수 있다
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Days, NaiveDateTime, TimeDelta, TimeZone, Utc};
use serde_json::{Value, json};
use tokio::process::Command;
use tokio::time::{sleep, timeout};

use crate::config::CONFIG;
use crate::core::dates::TZ;
use crate::core::db;
use crate::jobs::run::blocking;
use crate::{params, store};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Local = DateTime<chrono_tz::Tz>;

/// 한국 시간으로 이 시각이 지나면 그날의 백업을 한다
const HOUR: u32 = 4;
const RETRY: TimeDelta = TimeDelta::hours(1);
const CHECK: Duration = Duration::from_secs(60);
const PUSH_TIME: Duration = Duration::from_secs(300);

pub fn start() {
    let Some(url) = CONFIG.backup_url.as_deref() else {
        return;
    };
    tokio::spawn(async move {
        let mut tried = None;
        loop {
            let now = Utc::now().with_timezone(&TZ);
            match last() {
                Ok(ok) if due(now, ok, tried) => match push(url).await {
                    Ok(true) => tried = Some(now),
                    Ok(false) => {}
                    Err(e) => {
                        tracing::warn!("backup: {e}");
                        tried = Some(now);
                    }
                },
                Ok(_) => {}
                Err(e) => tracing::error!("backup: {e}"),
            }
            sleep(CHECK).await;
        }
    });
}

/// 마지막으로 지난 백업 시각 뒤에 성공한 것이 없으면 한다
pub fn due(now: Local, ok: Option<Local>, tried: Option<Local>) -> bool {
    let slot = |day: chrono::NaiveDate| {
        let t = day.and_hms_opt(HOUR, 0, 0)?;
        TZ.from_local_datetime(&t).single()
    };
    let today = now.date_naive();
    let slot = slot(today)
        .filter(|t| *t <= now)
        .or_else(|| slot(today.checked_sub_days(Days::new(1))?));
    let done = ok.is_some_and(|ok| slot.is_some_and(|s| ok >= s));
    !done && tried.is_none_or(|t| now - t >= RETRY)
}

/// 쌓인 편집까지 보낸다. 커밋이 없으면 false. 상대가 앞서 있으면 덮어쓰지 않고 실패한다
pub async fn push(url: &str) -> Result<bool, Error> {
    let head = blocking(|| {
        drop(store::writer()?);
        Ok(store::repo().head().map_err(|e| e.to_string())?)
    });
    let Some(head) = head.await? else {
        return Ok(false);
    };
    let target = format!("{head}:refs/heads/main");
    let mut git = Command::from(store::repo().command(&["push", "--quiet", url, &target]));
    git.env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .process_group(0)
        .kill_on_drop(true);
    if let Some(dir) = &CONFIG.backup_ssh_dir {
        git.env("GIT_SSH_COMMAND", ssh(dir));
    }
    let out = timeout(PUSH_TIME, git.output()).await??;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().into());
    }
    db::run(
        &db::conn(),
        "INSERT INTO backup (id, ok_at) VALUES (1, datetime('now')) ON CONFLICT (id) DO UPDATE SET ok_at = excluded.ok_at",
        params![],
    )?;
    tracing::info!("backup done");
    Ok(true)
}

/// 이 폴더의 열쇠와 상대 주소만 쓴다
fn ssh(dir: &str) -> String {
    let dir = dir.trim_end_matches('/').replace('\'', r"'\''");
    format!(
        "ssh -F /dev/null -i '{dir}/id_ed25519' -o IdentitiesOnly=yes -o BatchMode=yes \
         -o StrictHostKeyChecking=yes -o 'UserKnownHostsFile=\"{dir}/known_hosts\"' \
         -o ConnectTimeout=20 -o ServerAliveInterval=15 -o ServerAliveCountMax=4"
    )
}

fn last() -> db::Result<Option<Local>> {
    let row = db::get(
        &db::conn(),
        "SELECT ok_at FROM backup WHERE id = 1",
        params![],
    )?;
    Ok(row.and_then(|r| {
        let t = NaiveDateTime::parse_from_str(db::text(&r, "ok_at")?, "%Y-%m-%d %H:%M:%S").ok()?;
        Some(t.and_utc().with_timezone(&TZ))
    }))
}

/// `at` 은 마지막으로 성공한 한국 시각
pub fn view() -> db::Result<Value> {
    let at = last()?.map(|t| t.format("%Y-%m-%dT%H:%M").to_string());
    Ok(json!({ "on": CONFIG.backup_url.is_some(), "at": at }))
}
