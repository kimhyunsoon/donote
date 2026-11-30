use crate::backup;
use crate::core::app::{HResult, Reply, Req, Routes, require_auth};

async fn state(_req: Req) -> HResult {
    Ok(Reply::ok(backup::view()?))
}

pub fn register(r: &mut Routes) {
    r.add("GET", "", "/api/backup", Some(require_auth), state);
}
