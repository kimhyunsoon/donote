CREATE TABLE IF NOT EXISTS users (
  id            INTEGER PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE,
  password_hash TEXT NOT NULL,            -- argon2id
  created_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 올린 파일. 내용은 데이터 폴더의 files/<id> 에 있다
CREATE TABLE IF NOT EXISTS files (
  id            TEXT PRIMARY KEY,
  name          TEXT NOT NULL,
  mime          TEXT NOT NULL,
  size          INTEGER NOT NULL,
  width         INTEGER,                  -- 화면에 보이는 가로와 세로. 이미지가 아니거나 알 수 없으면 NULL
  height        INTEGER,
  created_at    TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 아직 커밋하지 않은 편집. 문서 하나가 한 줄이고 base 커밋에서 바뀐 문서만 있다
CREATE TABLE IF NOT EXISTS pending (
  path TEXT PRIMARY KEY,
  text TEXT,                              -- 지운 문서는 NULL
  base TEXT,                              -- 첫 커밋 전이면 NULL
  at   INTEGER                            -- 마지막으로 고친 때(초)
);

-- 프롬프트로 이어지는 대화
CREATE TABLE IF NOT EXISTS threads (
  id                INTEGER PRIMARY KEY,
  title             TEXT NOT NULL,
  scope_path        TEXT,                 -- 첫 요청의 대상 문서, 전역이면 NULL
  claude_session_id TEXT,                 -- 이어 갈 수 없으면 NULL 이고 다음 요청이 새로 시작한다
  last_commit       TEXT,                 -- 마지막 요청이 본 문서의 커밋
  created_at        TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at        TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS jobs (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  thread_id   INTEGER NOT NULL REFERENCES threads(id),
  prompt      TEXT NOT NULL,
  scope_path  TEXT,
  -- queued, running, done, conflict, failed, cancelled, reverted
  status      TEXT NOT NULL DEFAULT 'queued',
  reply       TEXT,
  refs        TEXT NOT NULL DEFAULT '[]', -- JSON [{path, rowIds}]
  base_commit TEXT,
  "commit"    TEXT,                       -- 바뀐 것이 없으면 NULL
  error       TEXT,                       -- 화면에 그대로 보이는 문구
  created_at  TEXT NOT NULL DEFAULT (datetime('now')),
  started_at  TEXT,
  finished_at TEXT
);
CREATE INDEX IF NOT EXISTS jobs_thread ON jobs (thread_id);
CREATE INDEX IF NOT EXISTS jobs_status ON jobs (status);

-- 진행 화면에 보이는 문구
CREATE TABLE IF NOT EXISTS job_events (
  id     INTEGER PRIMARY KEY,
  job_id INTEGER NOT NULL REFERENCES jobs(id),
  seq    INTEGER NOT NULL,
  kind   TEXT NOT NULL,
  text   TEXT NOT NULL,
  UNIQUE (job_id, seq)
);

-- 마지막으로 성공한 문서 백업 (한 줄)
CREATE TABLE IF NOT EXISTS backup (
  id    INTEGER PRIMARY KEY CHECK (id = 1),
  ok_at TEXT NOT NULL
);

-- sessions 테이블은 core/session.rs 의 init_store 가 만든다 (sid/sess/expires)
