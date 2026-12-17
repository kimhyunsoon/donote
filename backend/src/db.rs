use crate::config::CONFIG;
use crate::core::db::{self, Result};

const SCHEMA: &str = include_str!("schema.sql");

pub fn open() -> Result<()> {
    db::open(&format!("{}/donote.db", CONFIG.data_dir))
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
