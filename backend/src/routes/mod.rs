pub mod auth;
pub mod backup;
pub mod docs;
pub mod edit;
pub mod files;
pub mod jobs;

use serde_json::json;

use crate::core::app::{Reply, Routes};

pub fn build() -> Routes {
    let mut r = Routes::new();
    r.add("GET", "", "/api/health", None, |_req| async {
        Ok(Reply::ok(json!({ "ok": true })))
    });
    auth::register(&mut r);
    backup::register(&mut r);
    docs::register(&mut r);
    edit::register(&mut r);
    jobs::register(&mut r);
    r.enable_multipart();
    files::register(&mut r);
    r
}
