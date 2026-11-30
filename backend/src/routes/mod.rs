pub mod auth;
pub mod tree;

use serde_json::json;

use crate::core::app::{Reply, Routes};

pub fn build() -> Routes {
    let mut r = Routes::new();
    r.add("GET", "", "/api/health", None, |_req| async {
        Ok(Reply::ok(json!({ "ok": true })))
    });
    auth::register(&mut r);
    tree::register(&mut r);
    r
}
