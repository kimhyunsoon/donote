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
    let jobs = db::columns(&c, "jobs")?;
    for (name, kind) in [
        ("user_id", "INTEGER"),
        ("c", "TEXT"),
        ("page", "TEXT"),
        ("block", "TEXT"),
        ("kept", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        if !jobs.iter().any(|n| n == name) {
            db::exec(&c, &format!("ALTER TABLE jobs ADD COLUMN {name} {kind}"))?;
        }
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
    db::exec(&c, "UPDATE users SET name = username WHERE name = ''")?;
    Ok(())
}
