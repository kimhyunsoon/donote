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
    Ok(())
}
