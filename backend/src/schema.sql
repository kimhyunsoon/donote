CREATE TABLE IF NOT EXISTS users (
  id            INTEGER PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE,     -- 로그인 아이디
  password_hash TEXT NOT NULL,            -- argon2id
  name          TEXT NOT NULL DEFAULT '', -- 화면에 보이는 이름. 다른 사용자와 겹치지 않는다
  emoji         TEXT,                     -- 프로필 이모지(페이지 아이콘과 같은 이름). 없으면 기본 모양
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
  created_at    TEXT NOT NULL DEFAULT (datetime('now')),
  unused_at     TEXT                      -- 어느 문서도 가리키지 않게 된 때(UTC). 쓰이는 동안은 NULL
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
  claude_session_id TEXT,                 -- 이어 갈 수 없으면 NULL 이고 다음 요청이 새로 시작한다
  last_commit       TEXT,                 -- 마지막 요청이 본 문서의 커밋
  created_at        TEXT NOT NULL DEFAULT (datetime('now')),
  updated_at        TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE IF NOT EXISTS jobs (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  thread_id   INTEGER NOT NULL REFERENCES threads(id),
  user_id     INTEGER,                    -- 요청한 사용자
  prompt      TEXT NOT NULL,              -- 글자만
  c           TEXT,                       -- JSON 글 조각
  page        TEXT,                       -- 요청한 페이지, 모든 페이지면 NULL
  block       TEXT,                       -- 요청을 적은 블럭. AI 창의 요청이면 NULL
  -- queued, running, done, conflict, failed, cancelled, reverted
  status      TEXT NOT NULL DEFAULT 'queued',
  reply       TEXT,
  refs        TEXT NOT NULL DEFAULT '[]', -- JSON [페이지 id]
  base_commit TEXT,
  "commit"    TEXT,                       -- 바뀐 것이 없으면 NULL
  kept        INTEGER NOT NULL DEFAULT 0, -- 그사이 사용자가 고쳐 그대로 둔 곳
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

-- 멘션과 리마인더 알림. place 는 블럭 id 이거나 '표 행 열' 이다
CREATE TABLE IF NOT EXISTS notices (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id    INTEGER NOT NULL REFERENCES users(id),
  type       TEXT NOT NULL,               -- mention, remind
  by_user    INTEGER,                     -- 부른 사용자. 리마인더거나 모르면 NULL
  place      TEXT NOT NULL,
  page       TEXT NOT NULL,               -- 알린 때의 페이지
  title      TEXT NOT NULL,
  text       TEXT NOT NULL,
  at         TEXT NOT NULL,               -- 한국 시각. 리마인더는 정한 때
  read_at    TEXT,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS notices_user ON notices (user_id, id);

-- 이 자리에서 이 사용자를 부른 적이 있다. due(ms)가 있으면 아직 알리지 않았다
CREATE TABLE IF NOT EXISTS mentions (
  place   TEXT NOT NULL,
  user_id INTEGER NOT NULL,
  by_user INTEGER,
  due     INTEGER,
  until   INTEGER,                        -- 더 고쳐도 이때(ms)에는 알린다
  PRIMARY KEY (place, user_id)
);

-- 알린 리마인더. 오래된 것은 지운다
CREATE TABLE IF NOT EXISTS reminded (
  place TEXT NOT NULL,
  at    TEXT NOT NULL,
  PRIMARY KEY (place, at)
);

-- 리마인더를 마지막으로 확인한 한국 시각 (한 줄)
CREATE TABLE IF NOT EXISTS reminder_clock (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  at TEXT NOT NULL
);

-- 푸시를 받는 기기
CREATE TABLE IF NOT EXISTS push_subscriptions (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id    INTEGER NOT NULL REFERENCES users(id),
  endpoint   TEXT NOT NULL UNIQUE,
  p256dh     TEXT NOT NULL,
  auth       TEXT NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

-- 보낼 푸시. 화면에서 이미 본 기기의 것은 뺀다
CREATE TABLE IF NOT EXISTS pushes (
  notice_id       INTEGER NOT NULL REFERENCES notices(id) ON DELETE CASCADE,
  subscription_id INTEGER NOT NULL REFERENCES push_subscriptions(id) ON DELETE CASCADE,
  due             INTEGER NOT NULL,       -- ms
  tries           INTEGER NOT NULL DEFAULT 0,
  PRIMARY KEY (notice_id, subscription_id)
);

-- 마지막으로 성공한 문서 백업 (한 줄)
CREATE TABLE IF NOT EXISTS backup (
  id    INTEGER PRIMARY KEY CHECK (id = 1),
  ok_at TEXT NOT NULL
);

-- sessions 테이블은 core/session.rs 의 init_store 가 만든다 (sid/sess/expires)

-- 맨 위 페이지의 순서 (한 줄). JSON [페이지 id]. 여기 없는 맨 위 페이지는 끝에 붙는다
CREATE TABLE IF NOT EXISTS page_order (
  id   INTEGER PRIMARY KEY CHECK (id = 1),
  list TEXT NOT NULL
);

-- 사용자가 연 페이지. 사용자마다 최근 것만 남긴다
CREATE TABLE IF NOT EXISTS visits (
  user_id INTEGER NOT NULL REFERENCES users(id),
  page    TEXT NOT NULL,
  at      INTEGER NOT NULL,               -- ms
  PRIMARY KEY (user_id, page)
);

-- 요청이 Claude 로그인 문제로 실패한 때 (한 줄). 요청이 다시 Claude 를 통과하면 지운다
CREATE TABLE IF NOT EXISTS claude_login (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  at TEXT NOT NULL
);

-- 로그인 없이 읽는 페이지 주소. 끄면 줄을 지우고 다시 켜면 새 주소다
CREATE TABLE IF NOT EXISTS shares (
  page  TEXT PRIMARY KEY,
  token TEXT NOT NULL UNIQUE,
  at    INTEGER NOT NULL                -- ms
);

-- 외부 AI 가 MCP 로 붙는 키. 키 글은 만들 때 한 번만 보이고 여기에는 해시만 둔다
CREATE TABLE IF NOT EXISTS mcp_keys (
  id           INTEGER PRIMARY KEY,
  user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  name         TEXT NOT NULL,
  prefix       TEXT NOT NULL,             -- 목록에서 구분하는 앞 글자
  hash         TEXT NOT NULL UNIQUE,      -- SHA-256 hex
  scopes       TEXT NOT NULL,             -- JSON [범위]. 쓰기를 고르면 읽기도 들어 있다
  created_at   TEXT NOT NULL DEFAULT (datetime('now')),
  last_used_at TEXT,
  revoked_at   TEXT
);
CREATE INDEX IF NOT EXISTS mcp_keys_user ON mcp_keys (user_id);
