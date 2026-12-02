pub mod auth;
pub mod backup;
pub mod files;
pub mod jobs;
pub mod notices;
pub mod pages;
pub mod share;

use serde_json::json;

use crate::core::app::{Reply, Routes};

pub fn build() -> Routes {
    let mut r = Routes::new();
    r.add("GET", "", "/api/health", None, |_req| async {
        Ok(Reply::ok(json!({ "ok": true })))
    });
    auth::register(&mut r);
    backup::register(&mut r);
    pages::register(&mut r);
    jobs::register(&mut r);
    notices::register(&mut r);
    r.enable_multipart();
    files::register(&mut r);
    share::register(&mut r);
    r
}
