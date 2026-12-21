use crate::config::CONFIG;
use crate::core::db::{self, Result};

const SCHEMA: &str = include_str!("schema.sql");

pub fn open() -> Result<()> {
    db::open(&format!("{}/donote.db", CONFIG.data_dir))
}

/// schema.sql 에 있는 표 하나의 CREATE 문을 다른 이름으로
fn table_sql(name: &str, as_name: &str) -> Result<String> {
    let head = format!("CREATE TABLE IF NOT EXISTS {name} (");
    let start = SCHEMA
        .find(&head)
        .ok_or_else(|| db::DbError::msg(format!("schema 에 {name} 표가 없음")))?;
    let len = SCHEMA[start..]
        .find("\n);")
        .ok_or_else(|| db::DbError::msg(format!("schema 의 {name} 표가 닫히지 않음")))?;
    Ok(SCHEMA[start..start + len + 3].replacen(&head, &format!("CREATE TABLE {as_name} ("), 1))
}

/// Pensieve 계층 기억의 주인을 기억 줄이 아니라 계층의 소속(pv_members)에서 읽게 옮긴다.
/// 계층 기억과 그 이력의 user_id 를 비워 계정을 지워도 함께 지워지지 않게 하고, 쓴 계정을 author_id, by_id 에 둔다.
/// 칸의 NOT NULL 과 ON DELETE 를 바꾸려면 표를 다시 만들어야 하고, 그동안 가리키는 표가 지워지지 않게 외래 키를 끈다
fn pensieve_owners(c: &rusqlite::Connection) -> Result<()> {
    let entries = table_sql("pv_entries", "pv_entries_new")?;
    let history = table_sql("pv_history", "pv_history_new")?;
    let layers = table_sql("pv_layers", "pv_layers_new")?;
    let cols = "kind, subtype, title, body, areas, keys, sources, basis, security, props, review_due, status, rev, created_at, updated_at, layer";
    // 승인으로 반영된 쓰기는 이력 reason 이 '제안 p_..(이름)' 으로 시작한다
    let sql = format!(
        "BEGIN;
         {entries};
         INSERT INTO pv_entries_new (id, user_id, author_id, {cols})
           SELECT e.id,
                  CASE WHEN e.layer = 'personal' THEN e.user_id END,
                  CASE WHEN e.layer = 'personal' THEN e.user_id
                       ELSE COALESCE((SELECT p.user_id FROM pv_proposals p
                                      WHERE p.result_id = e.id AND p.action = 'create' AND p.status = 'approved'),
                                     e.user_id) END,
                  {cols}
           FROM pv_entries e;
         {history};
         INSERT INTO pv_history_new (id, user_id, layer, by_id, entry_id, rev, action, before, reason, key_id, at)
           SELECT h.id,
                  CASE WHEN x.layer = 'personal' THEN h.user_id END,
                  x.layer,
                  COALESCE((SELECT p.user_id FROM pv_proposals p
                            WHERE substr(h.reason, 1, length(p.id) + 4) = '제안 ' || p.id || '('),
                           h.user_id),
                  h.entry_id, h.rev, h.action, h.before, h.reason, h.key_id, h.at
           FROM pv_history h
           JOIN (SELECT h2.id,
                        COALESCE(e.layer,
                                 CASE WHEN json_valid(h2.before) THEN json_extract(h2.before, '$.layer') END,
                                 'personal') AS layer
                 FROM pv_history h2 LEFT JOIN pv_entries e ON e.id = h2.entry_id) x ON x.id = h.id;
         INSERT INTO pv_members (layer, user_id, role, at)
           SELECT id, owner_id, 'owner', strftime('%Y-%m-%dT%H:%M:%S', 'now', '+9 hours') FROM pv_layers WHERE true
           ON CONFLICT (layer, user_id) DO NOTHING;
         {layers};
         INSERT INTO pv_layers_new (id, name, kind) SELECT id, name, 'all' FROM pv_layers;
         DROP TABLE pv_layers;
         ALTER TABLE pv_layers_new RENAME TO pv_layers;
         DROP TABLE pv_entries;
         ALTER TABLE pv_entries_new RENAME TO pv_entries;
         DROP TABLE pv_history;
         ALTER TABLE pv_history_new RENAME TO pv_history;
         CREATE INDEX IF NOT EXISTS pv_entries_user ON pv_entries (user_id, kind, status);
         CREATE INDEX IF NOT EXISTS pv_entries_layer ON pv_entries (layer);
         CREATE INDEX IF NOT EXISTS pv_history_entry ON pv_history (entry_id, id);"
    );
    db::exec(c, "PRAGMA foreign_keys = OFF")?;
    let done = db::exec(c, &sql).and_then(|_| {
        let broken = db::all(c, "PRAGMA foreign_key_check", &[])?;
        if !broken.is_empty() {
            return Err(db::DbError::msg(format!(
                "pensieve 옮기기 뒤 외래 키가 맞지 않음: {}",
                broken.len()
            )));
        }
        db::exec(c, "COMMIT")
    });
    if done.is_err() {
        let _ = db::exec(c, "ROLLBACK");
    }
    db::exec(c, "PRAGMA foreign_keys = ON")?;
    done
}

// 스키마 적용 (IF NOT EXISTS 기반이라 기동할 때마다 실행해도 안전하다)
pub fn migrate() -> Result<()> {
    let c = db::conn();
    db::exec(&c, SCHEMA)?;
    let sql = "SELECT 1 AS n FROM pragma_table_info('pending') WHERE name = 'at'";
    if db::get(&c, sql, &[])?.is_none() {
        db::exec(&c, "ALTER TABLE pending ADD COLUMN at INTEGER")?;
    }
    if !db::columns(&c, "files")?.iter().any(|n| n == "width") {
        db::exec(
            &c,
            "ALTER TABLE files ADD COLUMN width INTEGER; ALTER TABLE files ADD COLUMN height INTEGER",
        )?;
    }
    if !db::columns(&c, "files")?.iter().any(|n| n == "unused_at") {
        db::exec(&c, "ALTER TABLE files ADD COLUMN unused_at TEXT")?;
    }
    if !db::columns(&c, "users")?.iter().any(|n| n == "name") {
        db::exec(
            &c,
            "ALTER TABLE users ADD COLUMN name TEXT NOT NULL DEFAULT ''",
        )?;
    }
    if !db::columns(&c, "users")?.iter().any(|n| n == "emoji") {
        db::exec(&c, "ALTER TABLE users ADD COLUMN emoji TEXT")?;
    }
    if !db::columns(&c, "users")?.iter().any(|n| n == "left_at") {
        db::exec(&c, "ALTER TABLE users ADD COLUMN left_at TEXT")?;
    }
    if !db::columns(&c, "shares")?.iter().any(|n| n == "deep") {
        db::exec(
            &c,
            "ALTER TABLE shares ADD COLUMN deep INTEGER NOT NULL DEFAULT 0",
        )?;
    }
    if !db::columns(&c, "mcp_log")?.iter().any(|n| n == "why") {
        db::exec(&c, "ALTER TABLE mcp_log ADD COLUMN why TEXT")?;
    }
    if !db::columns(&c, "mcp_keys")?
        .iter()
        .any(|n| n == "parent_id")
    {
        db::exec(&c, "ALTER TABLE mcp_keys ADD COLUMN parent_id INTEGER")?;
    }
    db::exec(
        &c,
        "CREATE INDEX IF NOT EXISTS mcp_keys_parent ON mcp_keys (parent_id) WHERE parent_id IS NOT NULL",
    )?;
    if !db::columns(&c, "pv_entries")?.iter().any(|n| n == "layer") {
        db::exec(
            &c,
            "ALTER TABLE pv_entries ADD COLUMN layer TEXT NOT NULL DEFAULT 'personal'",
        )?;
    }
    if db::columns(&c, "pv_entries")?.iter().any(|n| n == "tags") {
        db::exec(&c, "ALTER TABLE pv_entries RENAME COLUMN tags TO keys")?;
    }
    if !db::columns(&c, "pv_entries")?
        .iter()
        .any(|n| n == "author_id")
    {
        pensieve_owners(&c)?;
    }
    if !db::columns(&c, "pv_proposals")?
        .iter()
        .any(|n| n == "decided_by")
    {
        db::exec(
            &c,
            "ALTER TABLE pv_proposals ADD COLUMN decided_by INTEGER REFERENCES users(id) ON DELETE SET NULL",
        )?;
    }
    // 계층 기억은 계정마다 끄지 않는다. 아직 정하지 않은 끄기 제안은 내리기 제안으로 둔다
    if !db::columns(&c, "pv_off")?.is_empty() {
        db::exec(
            &c,
            "BEGIN; \
             UPDATE pv_proposals SET action = 'retire' WHERE action = 'off' AND status IN ('pending', 'rejected'); \
             DROP TABLE pv_off; \
             COMMIT",
        )?;
    }
    db::exec(&c, "UPDATE users SET name = username WHERE name = ''")?;
    // 옛 종류 alert 는 chore 로 둔다. 이력의 옛 줄도 같은 종류로 맞춘다
    db::exec(
        &c,
        "UPDATE pv_entries SET kind = 'chore', subtype = NULL WHERE kind = 'alert'; \
         UPDATE pv_history SET before = json_set(before, '$.kind', 'chore', '$.subtype', NULL) \
         WHERE json_valid(before) AND json_extract(before, '$.kind') = 'alert'",
    )?;
    // 옛 종류 tech 는 case howto 로 두고, tech 에만 걸리던 관계는 지운다. 이력의 옛 줄도 같은 종류로 맞춘다
    db::exec(
        &c,
        "UPDATE pv_entries SET kind = 'case', subtype = 'howto' WHERE kind = 'tech'; \
         DELETE FROM pv_links WHERE rel IN ('uses', 'has_pattern', 'matches'); \
         UPDATE pv_history SET before = json_set(before, '$.kind', 'case', '$.subtype', 'howto') \
         WHERE json_valid(before) AND json_extract(before, '$.kind') = 'tech'",
    )?;
    // 쓰지 않는 표. 가리키는 쪽부터 지운다
    db::exec(
        &c,
        "DROP TABLE IF EXISTS job_events; DROP TABLE IF EXISTS jobs; \
         DROP TABLE IF EXISTS threads; DROP TABLE IF EXISTS claude_login",
    )?;
    // 질의 계획이 색인을 고르게 통계를 채운다. 바뀐 표만 다시 재므로 기동마다 불러도 가볍다
    db::exec(&c, "PRAGMA optimize=0x10002")?;
    Ok(())
}
