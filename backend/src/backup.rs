//! 문서 저장소와 Pensieve 를 하루 한 번 다른 저장소로 보낸다.
//! 쌓인 편집을 커밋한 뒤 잠금 없이 보내므로 보내는 동안에도 문서를 쓸 수 있다.
//! Pensieve 는 계정별 JSON 줄 파일로 내보내 같은 원격의 pensieve 브랜치에 커밋을 쌓는다
use std::process::Stdio;
use std::time::Duration;

use chrono::{DateTime, Days, NaiveDateTime, TimeDelta, TimeZone, Utc};
use serde_json::{Value, json};
use tokio::process::Command;
use tokio::time::{sleep, timeout};

use crate::blocking::blocking;
use crate::config::CONFIG;
use crate::core::dates::TZ;
use crate::core::db;
use crate::docs::repo::Repo;
use crate::pensieve::store as pensieve;
use crate::{params, store};

type Error = Box<dyn std::error::Error + Send + Sync>;
type Local = DateTime<chrono_tz::Tz>;

/// 한국 시간으로 이 시각이 지나면 그날의 백업을 한다
const HOUR: u32 = 4;
const RETRY: TimeDelta = TimeDelta::hours(1);
const CHECK: Duration = Duration::from_secs(60);
const PUSH_TIME: Duration = Duration::from_secs(300);
const PENSIEVE_BRANCH: &str = "refs/heads/pensieve";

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

/// 문서(쌓인 편집까지)와 Pensieve 를 보낸다. 보낼 것이 하나도 없으면 false.
/// 상대가 앞서 있으면 덮어쓰지 않고 실패한다. 둘 다 닿아야 성공으로 적는다
pub async fn push(url: &str) -> Result<bool, Error> {
    let docs = push_docs(url).await?;
    let memory = push_pensieve(url).await?;
    if !docs && !memory {
        return Ok(false);
    }
    db::run(
        &db::conn(),
        "INSERT INTO backup (id, ok_at) VALUES (1, datetime('now')) ON CONFLICT (id) DO UPDATE SET ok_at = excluded.ok_at",
        params![],
    )?;
    tracing::info!("backup done");
    Ok(true)
}

async fn push_docs(url: &str) -> Result<bool, Error> {
    let head = blocking(|| {
        drop(store::writer()?);
        Ok(store::repo().head().map_err(|e| e.to_string())?)
    });
    let Some(head) = head.await? else {
        return Ok(false);
    };
    let target = format!("{head}:refs/heads/main");
    remote(store::repo().command(&["push", "--quiet", url, &target])).await?;
    Ok(true)
}

/// 원격과 주고받는 git. 열쇠 폴더가 있으면 그 열쇠만 쓴다
async fn remote(cmd: std::process::Command) -> Result<Vec<u8>, Error> {
    let mut git = Command::from(cmd);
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
    Ok(out.stdout)
}

/// 이 기계 안의 git. 실패하면 None
fn local(repo: &Repo, args: &[&str]) -> Option<String> {
    let out = repo.command(args).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn must(repo: &Repo, args: &[&str]) -> Result<String, Error> {
    local(repo, args).ok_or_else(|| format!("git {}", args.first().unwrap_or(&"")).into())
}

/// 내보내기용 저장소. 문서 저장소와 따로 둔다
fn pensieve_repo() -> Result<Repo, Error> {
    Ok(Repo::open(format!("{}/pensieve-backup", CONFIG.data_dir)).map_err(|e| e.to_string())?)
}

/// 내보낸 파일을 커밋한다. 부모는 원격의 끝(없으면 이 저장소의 끝)이라 저장소를 새로 만들어도 이력이 이어진다.
/// 보낼 커밋. 내보낼 것도 이전 커밋도 없으면 None
fn pensieve_commit(
    repo: &Repo,
    files: &std::collections::BTreeMap<String, String>,
    parent: Option<&str>,
) -> Result<Option<String>, Error> {
    for entry in std::fs::read_dir(repo.dir())? {
        let path = entry?.path();
        if path.file_name().is_some_and(|n| n == ".git") {
            continue;
        }
        if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
    }
    if files.is_empty() && parent.is_none() {
        return Ok(None);
    }
    for (path, text) in files {
        let to = repo.dir().join(path);
        if let Some(dir) = to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(to, text)?;
    }
    must(repo, &["add", "-A", "."])?;
    let tree = must(repo, &["write-tree"])?;
    if let Some(p) = parent
        && local(repo, &["rev-parse", &format!("{p}^{{tree}}")]).as_deref() == Some(tree.as_str())
    {
        must(repo, &["update-ref", "refs/heads/main", p])?;
        return Ok(Some(p.to_string()));
    }
    let mut args = vec![
        "-c",
        "user.name=donote",
        "-c",
        "user.email=backup@donote",
        "commit-tree",
        &tree,
        "-m",
        "Pensieve",
    ];
    if let Some(p) = parent {
        args.extend(["-p", p]);
    }
    let commit = must(repo, &args)?;
    must(repo, &["update-ref", "refs/heads/main", &commit])?;
    Ok(Some(commit))
}

async fn push_pensieve(url: &str) -> Result<bool, Error> {
    let (files, mine) = blocking(|| {
        let files = pensieve::export(&db::conn()).map_err(|e| match e {
            pensieve::Error::Db(e) => e.to_string(),
            _ => "pensieve export".into(),
        })?;
        let repo = pensieve_repo()?;
        let mine = local(
            &repo,
            &["rev-parse", "--verify", "--quiet", "refs/heads/main"],
        );
        Ok((files, mine))
    })
    .await?;
    if files.is_empty() && mine.is_none() {
        return Ok(false);
    }
    let repo = pensieve_repo()?;
    let listed = remote(repo.command(&["ls-remote", url, PENSIEVE_BRANCH])).await?;
    let theirs = String::from_utf8_lossy(&listed)
        .split_whitespace()
        .next()
        .map(String::from);
    if let Some(t) = &theirs
        && local(&repo, &["cat-file", "-e", &format!("{t}^{{commit}}")]).is_none()
    {
        remote(repo.command(&["fetch", "--quiet", url, PENSIEVE_BRANCH])).await?;
    }
    let parent = theirs.clone().or(mine);
    let made = blocking(move || {
        let repo = pensieve_repo()?;
        pensieve_commit(&repo, &files, parent.as_deref())
    })
    .await?;
    let Some(commit) = made else {
        return Ok(false);
    };
    if theirs.as_deref() != Some(commit.as_str()) {
        let target = format!("{commit}:{PENSIEVE_BRANCH}");
        remote(repo.command(&["push", "--quiet", url, &target])).await?;
    }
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
