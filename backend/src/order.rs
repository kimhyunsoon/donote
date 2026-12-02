//! 맨 위 페이지의 순서. 문서가 아니라 DB 에 하나 두고 모든 사용자가 같이 본다
use std::sync::Mutex;

use serde_json::json;

use crate::core::db;
use crate::docs::library::Snapshot;
use crate::params;

type Error = Box<dyn std::error::Error + Send + Sync>;

/// 읽고 고쳐 쓰는 사이에 다른 요청이 끼지 않게 한다
static LOCK: Mutex<()> = Mutex::new(());

fn stored() -> Result<Vec<String>, Error> {
    let row = db::get(
        &db::conn(),
        "SELECT list FROM page_order WHERE id = 1",
        params![],
    )?;
    let text = row
        .as_ref()
        .and_then(|r| db::text(r, "list"))
        .unwrap_or("[]");
    let list: Vec<String> = serde_json::from_str(text).unwrap_or_default();
    Ok(list)
}

fn store(list: &[String]) -> Result<(), Error> {
    let sql = "INSERT INTO page_order (id, list) VALUES (1, ?) \
               ON CONFLICT (id) DO UPDATE SET list = excluded.list";
    db::run(&db::conn(), sql, params![json!(list).to_string()])?;
    Ok(())
}

/// 지금 맨 위 페이지의 순서. 없어진 것은 빼고 새로 생긴 것은 이름순으로 끝에 붙여 남긴다
pub fn sync(s: &Snapshot) -> Result<Vec<String>, Error> {
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let was = stored()?;
    let roots = s.roots();
    let mut list: Vec<String> = was
        .iter()
        .filter(|id| roots.contains(&id.as_str()))
        .cloned()
        .collect();
    for id in roots {
        if !list.iter().any(|o| o == id) {
            list.push(id.to_string());
        }
    }
    if list != was {
        store(&list)?;
    }
    Ok(list)
}

/// `id` 를 `after` 다음에 둔다. `after` 가 None 이면 맨 앞, 적지 않으면 맨 끝이다
pub fn put(s: &Snapshot, id: &str, after: Option<Option<&str>>) -> Result<(), Error> {
    let mut list = sync(s)?;
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    list.retain(|o| o != id);
    let at = match after {
        None => list.len(),
        Some(None) => 0,
        Some(Some(a)) => list
            .iter()
            .position(|o| o == a)
            .map_or(list.len(), |i| i + 1),
    };
    list.insert(at, id.to_string());
    store(&list)
}
