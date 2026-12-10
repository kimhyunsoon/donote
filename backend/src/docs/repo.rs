//! 문서 git 저장소. 읽기는 항상 main 의 커밋에서 하고 작업 폴더는 사람이 보는 사본이다
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use super::check::Docs;
use super::library::Snapshot;

const BRANCH: &str = "refs/heads/main";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Author {
    Manual,
    Claude,
}

impl Author {
    fn ident(self) -> &'static str {
        match self {
            Author::Manual => "manual <manual@donote>",
            Author::Claude => "claude <claude@donote>",
        }
    }
}

#[derive(Debug)]
pub enum Error {
    /// 읽은 뒤에 다른 커밋이 들어왔다
    Stale,
    /// 문서가 아닌 파일이 있어 커밋하면 그것을 지우게 된다
    Foreign(Vec<String>),
    Git(String),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Git(e.to_string())
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Error::Stale => f.write_str("documents changed"),
            Error::Foreign(list) => write!(f, "not documents: {}", list.join(", ")),
            Error::Git(m) => write!(f, "git: {m}"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// 경로 → 내용
pub type Tree = BTreeMap<String, Option<Vec<u8>>>;

/// 경로 → 마지막으로 바뀐 때(초)
pub type Times = BTreeMap<String, i64>;

pub struct Repo {
    dir: PathBuf,
    write: Mutex<()>,
    cache: Mutex<Option<Arc<Snapshot>>>,
    times: Mutex<Option<(String, Arc<Times>)>>,
}

impl Repo {
    /// 저장소가 없으면 만든다
    pub fn open(dir: impl Into<PathBuf>) -> Result<Repo> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        let repo = Repo {
            dir,
            write: Mutex::new(()),
            cache: Mutex::new(None),
            times: Mutex::new(None),
        };
        if !repo.dir.join(".git").exists() {
            repo.git(&["init", "-q", "-b", "main", "."])?;
        }
        Ok(repo)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    // 사용자와 시스템의 git 설정, 훅, 환경변수가 문서 커밋에 섞이지 않게 한다
    pub fn command(&self, args: &[&str]) -> Command {
        let mut c = Command::new("git");
        c.current_dir(&self.dir)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("LC_ALL", "C.UTF-8")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args([
                "-c",
                "safe.directory=*",
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "core.quotePath=false",
                "-c",
                "core.autocrlf=false",
            ])
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        c
    }

    fn git(&self, args: &[&str]) -> Result<Vec<u8>> {
        let out = self.command(args).output()?;
        if out.status.success() {
            return Ok(out.stdout);
        }
        Err(Error::Git(format!(
            "{}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }

    /// 표준 입력을 넣는 git. 출력이 많아도 서로 기다리지 않게 쓰기는 따로 한다
    fn git_with_input(&self, args: &[&str], input: Vec<u8>) -> Result<Vec<u8>> {
        let mut child = self.command(args).stdin(Stdio::piped()).spawn()?;
        let mut stdin = child
            .stdin
            .take()
            .ok_or_else(|| Error::Git("stdin".into()))?;
        // 상대가 먼저 끝나면 쓰기가 실패하지만 이유는 종료 상태와 stderr 에 있다
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let out = child.wait_with_output()?;
        let _ = writer.join();
        if out.status.success() {
            return Ok(out.stdout);
        }
        Err(Error::Git(format!(
            "{}: {}",
            args.first().unwrap_or(&""),
            String::from_utf8_lossy(&out.stderr).trim()
        )))
    }

    /// main 의 커밋. 아직 커밋이 없으면 None.
    /// ref 파일을 바로 읽고, 없거나 커밋 번호 모양이 아니면 git 에 묻는다
    pub fn head(&self) -> Result<Option<String>> {
        if let Ok(text) = std::fs::read_to_string(self.dir.join(".git").join(BRANCH)) {
            let id = text.trim();
            if check_id(id).is_ok() {
                return Ok(Some(id.to_string()));
            }
        }
        let out = self
            .command(&["rev-parse", "--verify", "--quiet", BRANCH])
            .output()?;
        match out.status.code() {
            Some(0) => Ok(Some(
                String::from_utf8_lossy(&out.stdout).trim().to_string(),
            )),
            Some(1) => Ok(None),
            _ => Err(Error::Git(format!(
                "rev-parse: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            ))),
        }
    }

    /// 지금 커밋의 문서 전체. 커밋이 그대로면 읽어 둔 것을 쓴다
    pub fn snapshot(&self) -> Result<Arc<Snapshot>> {
        // 커밋이 HEAD 와 캐시를 함께 바꾸는 동안 기다려 둘이 어긋난 때를 읽지 않는다
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let head = self.head()?;
        if let Some(s) = cache.as_ref().filter(|s| s.commit == head) {
            return Ok(s.clone());
        }
        let files = match &head {
            Some(c) => self.read(c)?,
            None => Tree::new(),
        };
        let s = Arc::new(Snapshot::new(head, files));
        *cache = Some(s.clone());
        Ok(s)
    }

    /// 지난 커밋의 문서 전체
    pub fn snapshot_at(&self, commit: &str) -> Result<Snapshot> {
        check_id(commit)?;
        let files = self.read(commit)?;
        Ok(Snapshot::new(Some(commit.to_string()), files))
    }

    /// 다른 커밋의 문서 전체. `near` 와 그 커밋 사이에 다른 문서만 읽는다
    pub fn snapshot_near(&self, near: &Snapshot, commit: &str) -> Result<Snapshot> {
        check_id(commit)?;
        let Some(from) = near.commit.as_deref() else {
            return self.snapshot_at(commit);
        };
        if from == commit {
            return Ok(near.at(Some(commit.to_string())));
        }
        let paths = self.differ(from, commit)?;
        let files = if paths.is_empty() {
            Tree::new()
        } else {
            let list: Vec<&str> = paths.iter().map(String::as_str).collect();
            self.read_some(commit, &list)?
        };
        Ok(near.replaced(Some(commit.to_string()), &paths, files))
    }

    /// 두 커밋에서 내용이 다른 경로
    pub fn differ(&self, a: &str, b: &str) -> Result<BTreeSet<String>> {
        check_id(a)?;
        check_id(b)?;
        let out = self.git(&["diff-tree", "-r", "-z", "--name-only", "--no-renames", a, b])?;
        Ok(out
            .split(|c| *c == 0)
            .filter_map(|p| std::str::from_utf8(p).ok())
            .filter(|p| !p.is_empty())
            .map(|p| format!("/{p}"))
            .collect())
    }

    /// 앞 커밋. 첫 커밋이면 None
    pub fn parent(&self, commit: &str) -> Result<Option<String>> {
        check_id(commit)?;
        let out = self.git(&["rev-list", "--parents", "-n", "1", commit])?;
        let line = String::from_utf8_lossy(&out);
        Ok(line.split_whitespace().nth(1).map(String::from))
    }

    /// `from` 뒤로 `to` 까지의 커밋이 건드린 문서. 바꿨다가 되돌린 것도 들어간다
    pub fn touched(&self, from: Option<&str>, to: &str) -> Result<BTreeSet<String>> {
        let out = self.log(
            from,
            to,
            &["--format=", "--name-only", "--no-renames", "-z"],
        )?;
        Ok(out
            .split(|b| *b == 0)
            .filter_map(|p| std::str::from_utf8(p).ok())
            .map(|p| p.trim_start_matches('\n'))
            .filter(|p| !p.is_empty())
            .map(|p| format!("/{p}"))
            .collect())
    }

    /// 문서마다 마지막으로 바뀐 커밋의 때. 앞서 본 커밋이 있으면 그 뒤만 읽는다
    pub fn times(&self, head: &str) -> Result<Arc<Times>> {
        let mut cache = self.times.lock().unwrap_or_else(|e| e.into_inner());
        let (from, known) = match cache.as_ref() {
            Some((c, t)) if c == head => return Ok(t.clone()),
            Some((c, t)) => (Some(c.clone()), t.as_ref().clone()),
            None => (None, Times::new()),
        };
        let out = self.log(
            from.as_deref(),
            head,
            &["--format=%x01%ct", "--name-only", "--no-renames", "-z"],
        )?;
        let mut times = known;
        let mut seen = BTreeSet::new();
        let mut at = 0;
        for part in out.split(|b| *b == 0) {
            let Ok(part) = std::str::from_utf8(part) else {
                continue;
            };
            let part = part.trim_matches('\n');
            if let Some(when) = part.strip_prefix('\x01') {
                at = when.parse().unwrap_or(0);
            } else if !part.is_empty() && seen.insert(part.to_string()) {
                // 새 커밋부터 나온다
                times.insert(format!("/{part}"), at);
            }
        }
        let times = Arc::new(times);
        *cache = Some((head.to_string(), times.clone()));
        Ok(times)
    }

    /// `from` 뒤로 `to` 까지에서 본문의 마지막 줄이 `last` 인 커밋
    pub fn find(&self, from: Option<&str>, to: &str, last: &str) -> Result<Option<String>> {
        let out = self.log(from, to, &["--format=%H%n%B", "-z"])?;
        let text = String::from_utf8_lossy(&out);
        Ok(text.split('\0').find_map(|entry| {
            let (id, body) = entry.split_once('\n')?;
            (body.trim_end().lines().last() == Some(last)).then(|| id.to_string())
        }))
    }

    fn log(&self, from: Option<&str>, to: &str, args: &[&str]) -> Result<Vec<u8>> {
        check_id(to)?;
        let range = match from {
            Some(f) => {
                check_id(f)?;
                format!("{f}..{to}")
            }
            None => to.to_string(),
        };
        let mut all = vec!["log"];
        all.extend(args);
        all.push(&range);
        self.git(&all)
    }

    /// 커밋의 파일. 일반 파일이 아닌 것은 내용이 None
    pub fn read(&self, commit: &str) -> Result<Tree> {
        self.read_some(commit, &[])
    }

    /// 지난 커밋의 몇 파일. 빈 목록이면 전체다
    pub fn read_some(&self, commit: &str, paths: &[&str]) -> Result<Tree> {
        check_id(commit)?;
        let mut args = vec!["ls-tree", "-r", "-z", commit, "--"];
        args.extend(paths.iter().map(|p| p.trim_start_matches('/')));
        let list = self.git(&args)?;
        let mut entries = vec![];
        let mut files = Tree::new();
        for e in list.split(|b| *b == 0).filter(|e| !e.is_empty()) {
            let Ok(e) = std::str::from_utf8(e) else {
                continue;
            };
            // "<mode> blob <oid>\t<path>"
            let Some((meta, path)) = e.split_once('\t') else {
                continue;
            };
            let mut parts = meta.split(' ');
            if let (Some("100644" | "100755"), Some("blob"), Some(oid)) =
                (parts.next(), parts.next(), parts.next())
            {
                entries.push((format!("/{path}"), oid.to_string()));
            } else {
                files.insert(format!("/{path}"), None);
            }
        }
        let input = entries.iter().fold(String::new(), |mut s, (_, oid)| {
            let _ = writeln!(s, "{oid}");
            s
        });
        let out = self.git_with_input(&["cat-file", "--batch"], input.into_bytes())?;
        let mut reader = BufReader::new(out.as_slice());
        for (path, _) in entries {
            // "<oid> blob <size>\n<내용>\n"
            let mut head = String::new();
            reader.read_line(&mut head)?;
            let size: usize = head
                .trim()
                .rsplit(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .ok_or_else(|| Error::Git(format!("cat-file: {}", head.trim())))?;
            let mut bytes = vec![0; size + 1];
            reader.read_exact(&mut bytes)?;
            bytes.pop();
            files.insert(path, Some(bytes));
        }
        Ok(files)
    }

    /// 검사를 통과한 문서 전체를 커밋한다. 바뀐 것이 없으면 None.
    /// `base` 가 지금 커밋과 다르면 아무것도 바꾸지 않고 `Stale`
    pub fn commit(
        &self,
        base: Option<&str>,
        docs: &Docs,
        author: Author,
        message: &str,
    ) -> Result<Option<String>> {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        let now = self.snapshot()?;
        if now.commit.as_deref() != base {
            return Err(Error::Stale);
        }
        if !now.other.is_empty() {
            return Err(Error::Foreign(now.other.clone()));
        }
        if now.same_as(docs) {
            return Ok(None);
        }
        self.write_tree(base, docs, author, message)
    }

    /// `next` 가 `paths` 에서만 지금 커밋과 다를 때, 그 문서만 써서 커밋한다. 바뀐 것이 없으면 None.
    /// `next` 의 커밋이 지금 커밋과 다르면 아무것도 바꾸지 않고 `Stale`.
    /// 커밋한 문서는 다시 읽지 않고 `next` 를 지금 문서로 둔다
    pub fn commit_changes(
        &self,
        next: &Snapshot,
        paths: &BTreeSet<String>,
        author: Author,
        message: &str,
    ) -> Result<Option<String>> {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        let now = self.snapshot()?;
        if now.commit != next.commit {
            return Err(Error::Stale);
        }
        if !now.other.is_empty() {
            return Err(Error::Foreign(now.other.clone()));
        }
        let changes: Vec<(&str, Option<&str>)> = paths
            .iter()
            .filter(|p| text(&now, p) != text(next, p))
            .map(|p| (p.as_str(), text(next, p)))
            .collect();
        if changes.is_empty() {
            return Ok(None);
        }
        let mut s = Vec::new();
        self.write_head(&mut s, now.commit.as_deref(), author, message)?;
        for (path, text) in changes {
            let name = path.trim_start_matches('/');
            match text {
                Some(text) => {
                    writeln!(s, "M 100644 inline {name}")?;
                    write!(s, "data {}\n{text}\n", text.len())?;
                }
                None => writeln!(s, "D {name}")?,
            }
        }
        let mut cache = self.cache.lock().unwrap_or_else(|e| e.into_inner());
        let head = self.import(s)?;
        *cache = Some(Arc::new(next.at(head.clone())));
        Ok(head)
    }

    /// 옛 형식의 저장소를 새 형식으로 바꾼 커밋
    pub fn replace(&self, base: &str, docs: &Docs, message: &str) -> Result<Option<String>> {
        let _guard = self.write.lock().unwrap_or_else(|e| e.into_inner());
        if self.head()?.as_deref() != Some(base) {
            return Err(Error::Stale);
        }
        self.write_tree(Some(base), docs, Author::Manual, message)
    }

    fn write_tree(
        &self,
        base: Option<&str>,
        docs: &Docs,
        author: Author,
        message: &str,
    ) -> Result<Option<String>> {
        let mut s = Vec::new();
        self.write_head(&mut s, base, author, message)?;
        writeln!(s, "deleteall")?;
        for (path, text) in docs {
            let name = path.trim_start_matches('/');
            writeln!(s, "M 100644 inline {name}")?;
            write!(s, "data {}\n{text}\n", text.len())?;
        }
        self.import(s)
    }

    /// fast-import 에 줄 커밋의 머리. `base` 가 없으면 빈 트리에서 시작한다
    fn write_head(
        &self,
        s: &mut Vec<u8>,
        base: Option<&str>,
        author: Author,
        message: &str,
    ) -> Result<()> {
        let when = chrono::Utc::now().timestamp();
        let who = author.ident();
        write!(
            s,
            "feature done\ncommit {BRANCH}\nauthor {who} {when} +0900\ncommitter {who} {when} +0900\n"
        )?;
        write!(s, "data {}\n{message}\n", message.len())?;
        if let Some(b) = base {
            writeln!(s, "from {b}")?;
        }
        Ok(())
    }

    /// fast-import 는 전부 쓴 뒤에 ref 를 한 번에 옮기므로 중간에 끊겨도 원본이 남는다
    fn import(&self, mut s: Vec<u8>) -> Result<Option<String>> {
        writeln!(s, "done")?;
        self.git_with_input(&["fast-import", "--quiet", "--done"], s)?;
        self.git(&["reset", "-q", "--hard", BRANCH])?;
        self.head()
    }
}

fn text<'a>(s: &'a Snapshot, path: &str) -> Option<&'a str> {
    s.docs.get(path).map(|d| d.text.as_str())
}

/// 커밋 번호만 git 의 인자로 넘긴다
fn check_id(commit: &str) -> Result<()> {
    if commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Ok(());
    }
    Err(Error::Git("not a commit id".into()))
}
