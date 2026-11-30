use crate::config::CONFIG;
use crate::core::db::{self, Result};

const SCHEMA: &str = include_str!("schema.sql");

pub fn open() -> Result<()> {
    db::open(&format!("{}/donote.db", CONFIG.data_dir))
}

// 스키마 적용 (IF NOT EXISTS 기반이라 기동할 때마다 실행해도 안전하다)
pub fn migrate() -> Result<()> {
    db::exec(&db::conn(), SCHEMA)
}
