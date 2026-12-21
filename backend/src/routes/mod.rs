pub mod admin;
pub mod auth;
pub mod backup;
pub mod files;
pub mod mcp;
pub mod notices;
pub mod pages;
pub mod pensieve;
pub mod share;

use serde_json::json;

use crate::core::app::{Reply, Routes};

pub fn build() -> Routes {
    let mut r = Routes::new();
    r.add("GET", "", "/api/health", None, |_req| async {
        Ok(Reply::ok(json!({ "ok": true })))
    });
    auth::register(&mut r);
    admin::register(&mut r);
    backup::register(&mut r);
    pages::register(&mut r);
    notices::register(&mut r);
    // 파일 하나와 multipart 머리에 여유를 둔다
    r.enable_multipart(crate::files::MAX_SIZE + 1024 * 1024);
    files::register(&mut r);
    share::register(&mut r);
    mcp::register(&mut r);
    pensieve::register(&mut r);
    r
}
