//! 작업 하나의 처리. 실행기에 시키고 결과를 검사해 반영할 문서를 만든다
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use tokio::sync::watch;
use tokio::time::{Instant, sleep};

use super::agent::{self, Kind};
use super::apply;
use super::asking;
use super::copy::{self, Attached};
use super::prompt;
use super::table::{self, Job};
use crate::core::db;
use crate::docs::check::{self, Docs};
use crate::docs::library::Snapshot;
use crate::docs::paths::{self, Kind as DocKind, nfc};
use crate::docs::scan;
use crate::{files, store};

const POLL: Duration = Duration::from_millis(300);
/// 실행기가 잠깐 답하지 않아도 기다리는 시간
const LOST: Duration = Duration::from_secs(10);
const MAX_RESEARCH: usize = 3;
const MAX_FIXES: usize = 2;
const MAX_REFS: usize = 10;
const MAX_REPLY: usize = 100_000;

pub const CANCELLED: &str = "취소했어요";
pub const INTERRUPTED: &str = "처리하다가 중단됐어요. 다시 시도해 주세요";
pub const CONFLICT: &str = "처리하는 동안 문서가 바뀌어 결과를 넣지 못했어요";
const NO_PAGE: &str = "요청한 페이지가 지워졌어요";

pub enum Failure {
    Cancelled,
    Timeout,
    Login,
    Limit,
    /// 실행기에 닿지 못했다
    Unreachable,
    /// 실행기가 다시 시작됐거나 출력이 끊겼다
    Interrupted,
    /// 검사를 거듭 통과하지 못했다
    Format,
    NoSession,
    Failed,
    Because(String),
}

impl Failure {
    pub fn status(&self) -> &'static str {
        match self {
            Failure::Cancelled => "cancelled",
            _ => "failed",
        }
    }

    pub fn text(&self) -> &str {
        match self {
            Failure::Cancelled => CANCELLED,
            Failure::Timeout => "시간이 너무 오래 걸려 멈췄어요",
            Failure::Login => "Claude 연결이 끊겼어요. 다시 로그인이 필요해요",
            Failure::Limit => "지금은 사용량 한도에 도달했어요. 잠시 뒤 다시 시도해 주세요",
            Failure::Unreachable => "지금은 Claude 를 실행할 수 없어요. 잠시 뒤 다시 시도해 주세요",
            Failure::Interrupted => INTERRUPTED,
            Failure::Format => "결과를 문서로 저장하지 못했어요. 요청을 나눠서 다시 해 주세요",
            Failure::NoSession | Failure::Failed => {
                "요청을 끝내지 못했어요. 요청을 나눠서 다시 해 주세요"
            }
            Failure::Because(s) => s,
        }
    }

    fn of_run(name: &str) -> Failure {
        match name {
            "login" => Failure::Login,
            "limit" => Failure::Limit,
            "no_session" => Failure::NoSession,
            "timeout" => Failure::Timeout,
            "cancelled" | "broken" => Failure::Interrupted,
            _ => Failure::Failed,
        }
    }
}

type Outcome<T> = Result<T, Failure>;

/// 화면에 낼 수 없는 오류는 로그에만 남긴다
fn inside(e: impl std::fmt::Display) -> Failure {
    tracing::error!("job: {e}");
    Failure::Failed
}

pub async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> apply::Result<T> + Send + 'static,
) -> apply::Result<T> {
    tokio::task::spawn_blocking(f).await?
}

pub struct Finished {
    pub reply: String,
    pub refs: Value,
    pub session: String,
    pub base: Arc<Snapshot>,
    /// 바뀐 것이 없으면 None
    pub docs: Option<Docs>,
}

pub struct Runner {
    pub job: Job,
    pub stop: watch::Receiver<bool>,
    pub deadline: Instant,
    /// 진행 문구에 쓸 문서 제목
    titles: Mutex<Option<Arc<Snapshot>>>,
    attached: Mutex<Vec<Attached>>,
    started: AtomicBool,
}

impl Runner {
    pub fn new(job: Job, stop: watch::Receiver<bool>, deadline: Instant) -> Runner {
        Runner {
            job,
            stop,
            deadline,
            titles: Mutex::new(None),
            attached: Mutex::new(vec![]),
            started: AtomicBool::new(false),
        }
    }

    /// claude 를 한 번이라도 실행했는지
    pub fn started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    fn check_stop(&self) -> Outcome<()> {
        if *self.stop.borrow() {
            return Err(Failure::Cancelled);
        }
        if Instant::now() >= self.deadline {
            return Err(Failure::Timeout);
        }
        Ok(())
    }

    pub fn event(&self, kind: &str, text: &str) {
        if let Err(e) = table::event(self.job.id, kind, text) {
            tracing::error!("job event: {e}");
        }
    }

    /// 도구 하나를 정해 둔 문구로 바꾼다
    fn tool(&self, v: &Value) {
        let path = v["path"].as_str().map(nfc);
        let named = |what: &str| {
            let snapshot = self.titles.lock().unwrap_or_else(|e| e.into_inner());
            let doc = path.as_ref().filter(|p| paths::normalize(p).is_ok());
            match doc {
                None => what.to_string(),
                Some(p) => {
                    let title = snapshot.as_ref().and_then(|s| s.title(p));
                    match title.filter(|t| !t.is_empty()) {
                        Some(t) => format!("{what}: {t}"),
                        None => what.to_string(),
                    }
                }
            }
        };
        let given = path.as_ref().is_some_and(|p| {
            let rest = p
                .strip_prefix('/')
                .and_then(|p| p.strip_prefix(copy::FILES));
            rest.is_some_and(|r| r.starts_with('/'))
        });
        match v["tool"].as_str().unwrap_or("") {
            "Read" if given => self.event("read", "첨부한 파일을 읽는 중"),
            "Read" => self.event("read", &named("문서를 읽는 중")),
            "Write" | "Edit" => self.event("write", &named("문서를 쓰는 중")),
            "Glob" | "Grep" => self.event("find", "문서를 찾는 중"),
            "WebSearch" => self.event("web", "웹에서 찾는 중"),
            "WebFetch" => self.event("web", "웹페이지를 읽는 중"),
            "StructuredOutput" => self.event("reply", "답변을 정리하는 중"),
            _ => {}
        }
    }

    async fn execute(
        &self,
        kind: Kind,
        text: &str,
        session: Option<(&str, bool)>,
    ) -> Outcome<Value> {
        self.check_stop()?;
        let unreachable = |e| {
            tracing::error!("agent: {e}");
            Failure::Unreachable
        };
        let mut started = agent::start(kind, text, session)
            .await
            .map_err(unreachable)?;
        if started.is_none() {
            // 앞선 backend 가 시킨 것이 남아 있다
            agent::cancel().await.map_err(unreachable)?;
            started = agent::start(kind, text, session)
                .await
                .map_err(unreachable)?;
        }
        let id = started.ok_or(Failure::Unreachable)?;
        self.started.store(true, Ordering::Relaxed);
        let mut seen = 0;
        let mut lost: Option<Instant> = None;
        loop {
            sleep(POLL).await;
            self.check_stop()?;
            match agent::poll(&id, seen).await {
                Ok(Some(v)) => {
                    lost = None;
                    for e in v["events"].as_array().into_iter().flatten() {
                        seen += 1;
                        self.tool(e);
                    }
                    let r = &v["result"];
                    if r["ok"] == true {
                        agent::login_passed();
                        return Ok(r["output"].clone());
                    }
                    if r.is_object() {
                        let failure = Failure::of_run(r["error"].as_str().unwrap_or(""));
                        if matches!(failure, Failure::Login) {
                            agent::login_failed();
                        }
                        return Err(failure);
                    }
                }
                Ok(None) => return Err(Failure::Interrupted),
                Err(e) => {
                    let since = *lost.get_or_insert_with(Instant::now);
                    if since.elapsed() > LOST {
                        tracing::error!("agent lost: {e}");
                        return Err(Failure::Interrupted);
                    }
                }
            }
        }
    }

    pub async fn run(&self) -> Outcome<Finished> {
        self.event("start", "준비하는 중");
        // 앞선 작업의 claude 가 사본을 쓰고 있지 않게 한다
        agent::cancel().await.map_err(|e| {
            tracing::error!("agent: {e}");
            Failure::Unreachable
        })?;
        let id = self.job.id;
        let base = blocking(move || {
            let s = store::writer()?.snapshot().map_err(|e| e.to_string())?;
            table::set_base(id, s.commit.as_deref())?;
            copy::fill(&s.to_docs())?;
            Ok(s)
        })
        .await
        .map_err(inside)?;
        let page = self.job.page.as_deref().map(paths::page);
        if page.as_ref().is_some_and(|p| !base.docs.contains_key(p)) {
            return Err(Failure::Because(NO_PAGE.into()));
        }
        *self.titles.lock().unwrap_or_else(|e| e.into_inner()) = Some(base.clone());

        let (session, mut out) = self.first(&base).await?;
        let mut asked = 0;
        let mut fixes = 0;
        loop {
            self.check_stop()?;
            let refused = self.remove(&out, &base).await?;
            let next = if let Some(q) = question_in(&out)
                && asked <= MAX_RESEARCH
            {
                asked += 1;
                if asked > MAX_RESEARCH {
                    prompt::no_more_research()
                } else if asking::allowed(&q, &asking::typed(&self.job.c)) {
                    self.research(&q).await?
                } else {
                    self.event("web", "웹에서 찾지 않고 이어 가는 중");
                    prompt::research_refused()
                }
            } else {
                self.event("check", "형식을 확인하는 중");
                let checked = if refused.is_empty() {
                    self.check(&base).await?
                } else {
                    Err(refused)
                };
                let errors = match checked {
                    Ok(docs) => return self.finish(out, session, base, docs),
                    Err(errors) => errors,
                };
                tracing::warn!("job {id} rejected: {}", errors.join(" / "));
                if fixes == MAX_FIXES {
                    return Err(Failure::Format);
                }
                fixes += 1;
                self.event("fix", "형식을 고치는 중");
                prompt::fix(&errors)
            };
            out = self
                .execute(Kind::Edit, &next, Some((&session, true)))
                .await?;
        }
    }

    /// 첫 실행. 이어 갈 세션이 없으면 새로 시작하고 최근 대화를 앞에 붙인다
    async fn first(&self, base: &Arc<Snapshot>) -> Outcome<(String, Value)> {
        let (job, commit) = (self.job.clone(), base.commit.clone());
        let (thread, changed, recent, (files, given, users)) = blocking(move || {
            let thread = table::thread(job.thread_id)?;
            let changed = match (&thread.session, &commit) {
                (Some(_), Some(c)) => store::repo().touched(thread.last_commit.as_deref(), c),
                _ => Ok(Default::default()),
            };
            // 지난번 커밋을 찾을 수 없으면 무엇이 바뀌었는지 모르므로 새로 시작한다
            let (thread, changed) = match changed {
                Ok(list) => (thread.session, list),
                Err(e) => {
                    tracing::warn!("changed documents: {e}");
                    (None, Default::default())
                }
            };
            let recent = table::recent(job.thread_id, job.id, 5)?;
            let given = attached(&job.c)?;
            let list: Vec<Attached> = given.iter().filter_map(|(_, a)| a.clone()).collect();
            copy::attach(&list)?;
            Ok((thread, changed, recent, (files::all()?, given, users()?)))
        })
        .await
        .map_err(inside)?;
        let list = given.iter().filter_map(|(_, a)| a.clone()).collect();
        *self.attached.lock().unwrap_or_else(|e| e.into_inner()) = list;
        let page = self.job.page.as_deref().map(paths::page);
        let given: Vec<(String, Option<String>)> = given
            .into_iter()
            .map(|(id, a)| (id, a.map(|a| a.path())))
            .collect();
        let name = |id: &str| {
            let row = files.iter().find(|f| db::text(f, "id") == Some(id));
            row.and_then(|f| db::text(f, "name").map(String::from))
        };
        let words = prompt::words(
            &self.job.c,
            &|id| base.page(id).map(|p| p.title.clone()),
            &name,
            &|id| users.iter().find(|u| u.0 == id).map(|u| u.1.clone()),
        );
        let mut edit = prompt::Edit {
            prompt: &words,
            page: page.as_deref(),
            block: self.job.block.as_deref(),
            changed: &changed,
            recent: &[],
            files: &files,
            attached: &given,
            users: &users,
            asker: self.job.user,
        };
        if let Some(s) = thread {
            let text = prompt::edit(&edit);
            match self.execute(Kind::Edit, &text, Some((&s, true))).await {
                Ok(v) => return Ok((s, v)),
                Err(Failure::NoSession) => {}
                Err(f) => return Err(f),
            }
        }
        let none = Default::default();
        edit.changed = &none;
        edit.recent = &recent;
        let s = prompt::uuid();
        let text = prompt::edit(&edit);
        let out = self.execute(Kind::Edit, &text, Some((&s, false))).await?;
        Ok((s, out))
    }

    /// 조사 실행을 하고 그 결과를 이어 넣을 글을 만든다
    async fn research(&self, question: &str) -> Outcome<String> {
        self.event("web", &format!("웹에서 찾는 중: {question}"));
        let text = prompt::research(question);
        // 웹을 보는 동안에는 첨부한 파일을 치운다
        blocking(|| Ok(copy::detach()?)).await.map_err(inside)?;
        let answer = match self.execute(Kind::Research, &text, None).await {
            Ok(v) => Some(v),
            Err(Failure::Failed) => None,
            Err(f) => return Err(f),
        };
        let list = self
            .attached
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        blocking(move || Ok(copy::attach(&list)?))
            .await
            .map_err(inside)?;
        Ok(prompt::researched(question, answer.as_ref()))
    }

    /// 응답에 적힌 문서를 사본에서 지운다. 할 수 없는 것은 이유를 모은다
    async fn remove(&self, out: &Value, base: &Arc<Snapshot>) -> Outcome<Vec<String>> {
        let list = strings(&out["remove"]);
        let base = base.clone();
        blocking(move || {
            let mut errors = vec![];
            for raw in list {
                match paths::normalize(&clean(&raw)) {
                    // 앞에서 이미 지운 것은 다시 적어도 된다
                    Ok(p) if copy::remove(&p)? || base.docs.contains_key(&p) => {}
                    Ok(_) => errors.push(format!("remove 의 {raw}: 없는 문서예요")),
                    Err(why) => errors.push(format!("remove 의 {raw}: {why}")),
                }
            }
            Ok(errors)
        })
        .await
        .map_err(inside)
    }

    /// 사본을 읽어 검사한다. 바뀐 것이 없으면 안쪽이 None
    async fn check(&self, base: &Arc<Snapshot>) -> Outcome<Result<Option<Docs>, Vec<String>>> {
        let base = base.clone();
        let checked = blocking(move || {
            let before = base.to_docs();
            let (found, mut errors) = scan::scan(&copy::dir(), Some(copy::FILES))?;
            if errors.is_empty() && found == apply::to_files(&before) {
                return Ok(Ok(None));
            }
            let known = store::known()?;
            let mut docs = match check::check(&found, Some(&before), &known) {
                Ok(d) if errors.is_empty() => d,
                Ok(_) => return Ok(Err(errors)),
                Err(more) => {
                    errors.extend(more);
                    return Ok(Err(errors));
                }
            };
            // 건드리지 않은 문서는 글자 하나도 바꾸지 않는다
            for (path, text) in docs.iter_mut() {
                if let (Some(now), Some(was)) = (found.get(path), before.get(path))
                    && now == was.as_bytes()
                {
                    *text = was.clone();
                }
            }
            if let Some(why) = check::too_many_deletions(&before, &docs) {
                return Err(TooMany(why).into());
            }
            Ok(Ok((docs != before).then_some(docs)))
        })
        .await;
        match checked {
            Ok(v) => Ok(v),
            Err(e) => match e.downcast::<TooMany>() {
                Ok(t) => Err(Failure::Because(t.0)),
                Err(e) => Err(inside(e)),
            },
        }
    }

    fn finish(
        &self,
        out: Value,
        session: String,
        base: Arc<Snapshot>,
        docs: Option<Docs>,
    ) -> Outcome<Finished> {
        let reply: String = out["reply"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(MAX_REPLY)
            .collect();
        Ok(Finished {
            reply,
            refs: out["refs"].clone(),
            session,
            base,
            docs,
        })
    }
}

#[derive(Debug)]
struct TooMany(String);

impl std::fmt::Display for TooMany {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for TooMany {}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}

fn question_in(out: &Value) -> Option<String> {
    let q = prompt::question(out["research"].as_str()?);
    (!q.is_empty()).then_some(q)
}

/// 앞에 붙은 사본 폴더 이름을 뗀다
fn clean(raw: &str) -> String {
    let dir = copy::dir();
    let path = raw
        .strip_prefix(&*dir.to_string_lossy())
        .unwrap_or(raw)
        .trim_start_matches("./")
        .trim_start_matches('/');
    format!("/{}", nfc(path))
}

/// 요청에 직접 넣은 파일. 내용을 볼 수 있으면 사본에 둘 자리가 있다
pub fn attached(c: &[Value]) -> db::Result<Vec<(String, Option<Attached>)>> {
    let mut out: Vec<(String, Option<Attached>)> = vec![];
    for id in c.iter().filter_map(|p| p.get("file")?.as_str()) {
        if out.iter().any(|(i, _)| i == id) {
            continue;
        }
        let found = files::find(id)?.and_then(|f| files::readable(&f));
        let id = id.to_string();
        let given = found.map(|ext| Attached {
            id: id.clone(),
            ext,
        });
        out.push((id, given));
    }
    Ok(out)
}

fn users() -> db::Result<Vec<(i64, String)>> {
    let rows = db::all(&db::conn(), "SELECT id, name FROM users ORDER BY id", &[])?;
    Ok(rows
        .iter()
        .filter_map(|r| Some((db::int(r, "id")?, db::text(r, "name")?.to_string())))
        .collect())
}

/// 응답에 적힌 것 중 실제로 있는 페이지. id 나 경로로 적는다
pub fn clean_refs(raw: &Value, now: &Snapshot) -> Value {
    let mut out: Vec<String> = vec![];
    for r in strings(raw) {
        let name = r.rsplit('/').next().unwrap_or(&r);
        let id = name.strip_suffix(".jsonl").unwrap_or(name);
        if DocKind::Page.is_id(id) && now.page(id).is_some() && !out.iter().any(|o| o == id) {
            out.push(id.to_string());
        }
    }
    out.truncate(MAX_REFS);
    out.into()
}
