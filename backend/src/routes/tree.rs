use serde_json::json;

use crate::core::app::{HResult, Reply, Req, Routes, require_auth};

/// 문서 트리와 현재 커밋. 문서 저장소가 없으면 커밋은 null 이고 트리는 비어 있다
async fn tree(_req: Req) -> HResult {
    Ok(Reply::ok(json!({ "commit": null, "nodes": [] })))
}

pub fn register(r: &mut Routes) {
    r.add("GET", "", "/api/tree", Some(require_auth), tree);
}
