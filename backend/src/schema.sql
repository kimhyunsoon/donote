CREATE TABLE IF NOT EXISTS users (
  id            INTEGER PRIMARY KEY,
  username      TEXT NOT NULL UNIQUE,     -- 로그인 아이디
  password_hash TEXT NOT NULL,            -- argon2id
  name          TEXT NOT NULL DEFAULT '', -- 화면에 보이는 이름. 다른 사용자와 겹치지 않는다
  emoji         TEXT,                     -- 프로필 이모지(페이지 아이콘과 같은 이름). 없으면 기본 모양
  created_at    TEXT NOT NULL DEFAULT (datetime('now')),
  left_at       TEXT                      -- 관리에서 뺀 한국 시각. 뺀 계정은 로그인하지 못하고 글과 이름은 남는다
);

-- 관리 화면에서 바꾼 일. 비밀번호는 바꾼 사실만 남긴다
CREATE TABLE IF NOT EXISTS admin_log (
  id      INTEGER PRIMARY KEY,
  by_user INTEGER NOT NULL,               -- 바꾼 관리자
  user_id INTEGER,                        -- 바뀐 계정. 팀과 회사 이름은 NULL
  action  TEXT NOT NULL,                  -- account_create, account_remove, account_restore, password, team, team_owner, admin, team_create, team_rename, company_rename
  before  TEXT,
  after   TEXT,
  at      TEXT NOT NULL                   -- 한국 시각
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

-- 멘션과 리마인더 알림. place 는 블럭 id 이거나 '표 행 열' 이다
CREATE TABLE IF NOT EXISTS notices (
  id         INTEGER PRIMARY KEY AUTOINCREMENT,
  user_id    INTEGER NOT NULL REFERENCES users(id),
  type       TEXT NOT NULL,               -- mention, remind, pensieve(place 와 page 에 화면 주소 #/pensieve/proposals/p_..)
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

-- 로그인 없이 읽는 페이지 주소. 끄면 줄을 지우고 다시 켜면 새 주소다
CREATE TABLE IF NOT EXISTS shares (
  page  TEXT PRIMARY KEY,
  token TEXT NOT NULL UNIQUE,
  at    INTEGER NOT NULL,               -- ms
  deep  INTEGER NOT NULL DEFAULT 0      -- 1 이면 하위 페이지도 읽는다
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
  revoked_at   TEXT,
  parent_id    INTEGER                    -- 기기 토큰이면 딸린 키. 목록에는 그 키의 기기 수로만 보인다
);
CREATE INDEX IF NOT EXISTS mcp_keys_user ON mcp_keys (user_id);

-- 외부 AI 의 쓰기 호출. 화면에는 보이지 않고 90일 뒤 지운다
CREATE TABLE IF NOT EXISTS mcp_log (
  id         INTEGER PRIMARY KEY,
  key_id     INTEGER NOT NULL,
  user_id    INTEGER NOT NULL,
  tool       TEXT NOT NULL,
  pages      TEXT NOT NULL,             -- JSON [바뀐 페이지와 표 id]
  commit_id  TEXT,                      -- 만든 커밋. 실패했거나 바뀐 것이 없으면 NULL
  ok         INTEGER NOT NULL,
  why        TEXT,                      -- 거절된 호출의 오류 문구(200자까지). 인자는 남기지 않는다
  at         TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX IF NOT EXISTS mcp_log_at ON mcp_log (at);

-- Pensieve: 계정마다 외부 AI 가 쓰는 기억. 사람은 열람만 한다
CREATE TABLE IF NOT EXISTS pv_entries (
  id          TEXT PRIMARY KEY,           -- m_ + 영숫자
  user_id     INTEGER REFERENCES users(id) ON DELETE CASCADE, -- 개인 기억의 주인. 계층 기억은 NULL 이고 주인은 pv_members 에 있다
  author_id   INTEGER REFERENCES users(id) ON DELETE SET NULL, -- 처음 쓴 계정(승인된 제안이면 제안한 계정)
  kind        TEXT NOT NULL,              -- rule, case, project, chore
  subtype     TEXT,
  title       TEXT NOT NULL,
  body        TEXT NOT NULL DEFAULT '[]', -- JSON [페이지 블럭]
  areas       TEXT NOT NULL,              -- JSON [dev, ops, tools, work, life]
  keys        TEXT NOT NULL DEFAULT '[]', -- JSON [찾기 열쇠말]. 띄어쓰기 없음
  sources     TEXT NOT NULL,              -- JSON [{kind, ref, at, note}]
  basis       TEXT NOT NULL,              -- user, ai
  security    INTEGER NOT NULL DEFAULT 0,
  props       TEXT NOT NULL DEFAULT '{}',
  review_due  TEXT NOT NULL,              -- 한국 날짜. 지나면 읽을 때 overdue 로 보인다
  status      TEXT NOT NULL DEFAULT 'valid', -- valid, retired, superseded
  rev         INTEGER NOT NULL DEFAULT 1,
  created_at  TEXT NOT NULL,              -- 한국 시각
  updated_at  TEXT NOT NULL,
  layer       TEXT NOT NULL DEFAULT 'personal', -- personal(그 계정만), all(모든 계정이 읽음)
  CHECK ((layer = 'personal') = (user_id IS NOT NULL))
);
CREATE INDEX IF NOT EXISTS pv_entries_user ON pv_entries (user_id, kind, status);
-- 보이는 기억 조건의 전체 계층 쪽
CREATE INDEX IF NOT EXISTS pv_entries_layer ON pv_entries (layer);

-- 개인이 아닌 Pensieve 계층
CREATE TABLE IF NOT EXISTS pv_layers (
  id   TEXT PRIMARY KEY,                  -- all 이나 팀 id
  name TEXT NOT NULL,                     -- all 은 회사 이름, 팀은 팀 이름. 서로 겹치지 않는다
  kind TEXT NOT NULL DEFAULT 'all'        -- all(모든 계정이 읽음), team(구성원만)
);

-- 계층의 주인과 구성원. 주인은 여럿일 수 있고 그 계층의 기억을 바로 고친다
CREATE TABLE IF NOT EXISTS pv_members (
  layer   TEXT NOT NULL REFERENCES pv_layers(id) ON DELETE CASCADE,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  role    TEXT NOT NULL,                  -- owner, member
  at      TEXT NOT NULL,                  -- 한국 시각
  PRIMARY KEY (layer, user_id)
);
CREATE INDEX IF NOT EXISTS pv_members_user ON pv_members (user_id);

-- 어느 계층의 마지막 주인인 계정은 지울 수 없다(그 계층을 고칠 사람이 없어진다)
CREATE TRIGGER IF NOT EXISTS pv_last_owner BEFORE DELETE ON users
WHEN EXISTS (
  SELECT 1 FROM pv_members m WHERE m.user_id = OLD.id AND m.role = 'owner'
  AND NOT EXISTS (SELECT 1 FROM pv_members o WHERE o.layer = m.layer AND o.role = 'owner' AND o.user_id != OLD.id)
)
BEGIN
  SELECT RAISE(ABORT, 'pensieve 계층의 마지막 주인');
END;

-- 주인이 아닌 계정이 계층 기억에 낸 덧붙이기, 고치기, 내리기. 주인이 승인하거나 반려한다
CREATE TABLE IF NOT EXISTS pv_proposals (
  id           TEXT PRIMARY KEY,          -- p_ + 영숫자
  layer        TEXT NOT NULL,             -- all 이나 팀 id
  user_id      INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE, -- 제안한 계정
  key_id       INTEGER,
  action       TEXT NOT NULL,             -- create, update, off
  entry_id     TEXT,                      -- update, off 의 대상
  base_rev     INTEGER,                   -- update 때 본 rev
  payload      TEXT NOT NULL,             -- JSON. 비밀값 검사를 통과한 쓰기 인자
  reason       TEXT,
  status       TEXT NOT NULL DEFAULT 'pending', -- pending, approved, rejected, withdrawn
  decided_at   TEXT,
  decided_note TEXT,                      -- 반려 사유
  result_id    TEXT,                      -- 승인으로 만든 기억
  created_at   TEXT NOT NULL,
  decided_by   INTEGER REFERENCES users(id) ON DELETE SET NULL -- 승인하거나 반려한 주인
);

-- 기억 사이의 관계. 지우지 않고 닫는다
CREATE TABLE IF NOT EXISTS pv_links (
  src        TEXT NOT NULL REFERENCES pv_entries(id) ON DELETE CASCADE,
  dst        TEXT NOT NULL REFERENCES pv_entries(id) ON DELETE CASCADE,
  rel        TEXT NOT NULL,
  props      TEXT NOT NULL DEFAULT '{}',
  created_at TEXT NOT NULL,
  retired_at TEXT,
  PRIMARY KEY (src, dst, rel)
);
CREATE INDEX IF NOT EXISTS pv_links_dst ON pv_links (dst);

-- 기억의 모든 쓰기. 지운 기억은 지웠다는 줄과 이유만 남는다
CREATE TABLE IF NOT EXISTS pv_history (
  id       INTEGER PRIMARY KEY,
  user_id  INTEGER REFERENCES users(id) ON DELETE CASCADE, -- 개인 기억의 주인. 계층 기억은 NULL
  layer    TEXT NOT NULL DEFAULT 'personal', -- 그 기억의 계층
  by_id    INTEGER REFERENCES users(id) ON DELETE SET NULL, -- 그 쓰기를 낸 계정(승인된 제안이면 제안한 계정)
  entry_id TEXT NOT NULL,
  rev      INTEGER NOT NULL,
  action   TEXT NOT NULL,                 -- create, update, link, unlink, retire, supersede, extend, forget
  before   TEXT,                          -- 바뀌기 전 줄(JSON). 관계는 그 관계
  reason   TEXT,
  key_id   INTEGER,                       -- 쓴 키
  at       TEXT NOT NULL                  -- 한국 시각
);
CREATE INDEX IF NOT EXISTS pv_history_entry ON pv_history (entry_id, id);

-- Pensieve 읽기 도구 호출. 쓰임 신호(무엇이 읽혔고 어떤 찾기가 빗나갔는지)로 보고 90일 뒤 지운다
CREATE TABLE IF NOT EXISTS pv_reads (
  id      INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  key_id  INTEGER,
  tool    TEXT NOT NULL,
  args    TEXT NOT NULL DEFAULT '{}',     -- JSON. 남길 인자만 짧게
  words   INTEGER NOT NULL DEFAULT 0,     -- 찾기 낱말 수
  ids     TEXT NOT NULL DEFAULT '[]',     -- JSON [돌려준 기억 id]
  total   INTEGER,                        -- 찾기의 맞은 수
  full    INTEGER,                        -- 찾기에서 낱말이 모두 맞은 수
  at      TEXT NOT NULL                   -- 한국 시각
);
CREATE INDEX IF NOT EXISTS pv_reads_user ON pv_reads (user_id, at);
-- 오래된 줄 지우기
CREATE INDEX IF NOT EXISTS pv_reads_at ON pv_reads (at);

-- Pensieve 도구가 DB 연결을 기다린 시간과 쥔 시간(마이크로초). 연결을 늘릴지 판단하는 데 보고 90일 뒤 지운다
CREATE TABLE IF NOT EXISTS pv_waits (
  id      INTEGER PRIMARY KEY,
  tool    TEXT NOT NULL,
  wait_us INTEGER NOT NULL,
  held_us INTEGER NOT NULL,
  at      TEXT NOT NULL                   -- 한국 시각
);
CREATE INDEX IF NOT EXISTS pv_waits_at ON pv_waits (at);

-- Pensieve 처음 설정. 줄이 없으면 아직 묻지 않았다
CREATE TABLE IF NOT EXISTS pv_setup (
  user_id INTEGER PRIMARY KEY REFERENCES users(id) ON DELETE CASCADE,
  state   TEXT NOT NULL,                -- done, declined
  at      TEXT NOT NULL                 -- 한국 시각
);

-- 외부 출처에서 마지막으로 읽은 지점. 슬랙 채널 같은 것
CREATE TABLE IF NOT EXISTS pv_cursors (
  user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  source     TEXT NOT NULL,
  at         TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  PRIMARY KEY (user_id, source)
);

-- 기기 훅이 알린 작업 폴더(git 최상위, 홈은 ~)와 그 원격 저장소(owner/name). 시작 묶음이 작업 폴더의 프로젝트를 repo 로 고르는 데 쓴다.
-- 기기에서 다시 알리는 값이라 백업하지 않는다
CREATE TABLE IF NOT EXISTS pv_dirs (
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  dir     TEXT NOT NULL,
  repo    TEXT NOT NULL,
  at      TEXT NOT NULL,                -- 한국 시각
  PRIMARY KEY (user_id, dir)
);

-- Pensieve 뜻 찾기 벡터. 기억에서 다시 만들 수 있어 백업하지 않는다. rev 가 기억과 다르면 다시 보고 글(hash)이 바뀌었을 때만 새로 만든다
CREATE TABLE IF NOT EXISTS pv_vecs (
  entry_id TEXT NOT NULL REFERENCES pv_entries(id) ON DELETE CASCADE,
  model    TEXT NOT NULL,
  rev      INTEGER NOT NULL,
  hash     TEXT NOT NULL,
  vec      BLOB NOT NULL,                 -- f32 리틀 엔디언, 길이 1
  PRIMARY KEY (entry_id, model)
);
