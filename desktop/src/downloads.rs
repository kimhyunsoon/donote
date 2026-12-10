//! 받기. WebView2 가 정한 다운로드 폴더에 받고, 받는 중과 끝을 페이지에 알린다.
//! 페이지는 받은 파일의 경로를 모르고 번호로만 열기를 부탁한다.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use tauri::webview::DownloadEvent;
use tauri::{Manager, Url, Webview};
use tauri_plugin_opener::OpenerExt as _;

use crate::links::{self, note};

struct Download {
    id: u32,
    label: String,
    url: Url,
    /// 끝나고 파일이 남았을 때만 있다.
    path: Option<PathBuf>,
    done: bool,
}

static NEXT: AtomicU32 = AtomicU32::new(1);
static LIST: Mutex<Vec<Download>> = Mutex::new(Vec::new());
const KEEP: usize = 30;
const WATCH_EVERY: Duration = Duration::from_millis(700);
/// 이보다 오래 걸리는 받기는 끝을 알리지 못한다. 파일은 그대로 받아진다.
const WATCH_LIMIT: Duration = Duration::from_secs(6 * 60 * 60);

/// 페이지에 넘기는 이름. 경로는 넘기지 않는다.
fn name_of(path: Option<&Path>, url: &Url) -> String {
    path.and_then(|p| p.file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .or_else(|| {
            url.path_segments()
                .and_then(|mut s| s.next_back().map(str::to_string))
        })
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "파일".to_string())
}

/// 페이지의 받기 화면에 알린다. 페이지가 받으면 `then(true)`.
fn tell(webview: &Webview, value: serde_json::Value, then: impl Fn(bool) + Send + 'static) {
    let state = value["state"].as_str().unwrap_or_default().to_string();
    let script = format!(
        "(function (d) {{ return typeof window.__donoteDownload === 'function' && window.__donoteDownload(d) === true; }})({value})"
    );
    let sent = webview.eval_with_callback(script, move |result| {
        if state != "progress" {
            note(|| format!("받기 화면 {state}: {result}"));
        }
        then(result == "true")
    });
    if let Err(e) = sent {
        note(|| format!("받기 화면에 알리지 못함 {e}"));
    }
}

pub fn event(webview: &Webview, event: DownloadEvent) {
    match event {
        DownloadEvent::Requested { url, destination } => {
            note(|| {
                format!(
                    "받기 시작 {}: {url} -> {}",
                    webview.label(),
                    destination.display()
                )
            });
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = name_of(Some(destination.as_path()), &url);
            let path = url.path().to_string();
            if let Ok(mut list) = LIST.lock() {
                list.push(Download {
                    id,
                    label: webview.label().to_string(),
                    url,
                    path: None,
                    done: false,
                });
                let extra = list.len().saturating_sub(KEEP);
                list.drain(..extra);
            }
            tell(
                webview,
                json!({ "id": id, "state": "start", "name": name, "path": path }),
                |_| {},
            );
            watch(webview.clone(), id, destination.clone());
        }
        DownloadEvent::Finished { url, path, success } => {
            note(|| format!("받기 끝 {} 성공 {success}: {url}", webview.label()));
            let id = LIST.lock().ok().and_then(|list| {
                list.iter()
                    .find(|d| !d.done && d.label == webview.label() && d.url == url)
                    .map(|d| d.id)
            });
            if let Some(id) = id {
                finish(webview, id, path.filter(|_| success), success);
            }
        }
        _ => {}
    }
}

/// WebView2 가 끝을 알리지 않을 때가 있어 받을 자리를 지켜본다.
/// 받는 동안은 다른 이름에 쓰다가 끝나면 이 이름으로 옮기므로, 파일이 생기고 크기가 그대로면 끝난 것이다.
/// 이름만 미리 잡아 둔 빈 파일은 끝으로 보지 않는다.
fn watch(webview: Webview, id: u32, path: PathBuf) {
    thread::spawn(move || {
        let started = Instant::now();
        let mut last = None;
        // 받는 중인 파일에서 잰 크기. 바뀔 때만 페이지에 알린다.
        let mut sent = None;
        while started.elapsed() < WATCH_LIMIT {
            thread::sleep(WATCH_EVERY);
            if is_done(id) {
                return;
            }
            let size = std::fs::metadata(&path).ok().map(|m| m.len());
            let partial = path.with_file_name(format!(
                "{}.crdownload",
                path.file_name().unwrap_or_default().to_string_lossy()
            ));
            let got = std::fs::metadata(&partial).ok().map(|m| m.len());
            if got.is_some() && got != sent {
                sent = got;
                tell(
                    &webview,
                    json!({ "id": id, "state": "progress", "bytes": got }),
                    |_| {},
                );
            }
            if size.is_some_and(|n| n > 0) && size == last && got.is_none() {
                note(|| format!("받기 끝 지켜봄 {id}"));
                finish(&webview, id, Some(path), true);
                return;
            }
            last = size;
        }
    });
}

fn is_done(id: u32) -> bool {
    LIST.lock()
        .map(|list| list.iter().any(|d| d.id == id && d.done))
        .unwrap_or(true)
}

/// 끝 알림과 지켜보기 가운데 먼저 온 것만 페이지에 알린다.
fn finish(webview: &Webview, id: u32, path: Option<PathBuf>, success: bool) {
    let found = LIST.lock().ok().and_then(|mut list| {
        let found = list.iter_mut().find(|d| d.id == id && !d.done)?;
        found.done = true;
        found.path = path.clone();
        Some(found.url.clone())
    });
    let Some(url) = found else {
        return;
    };
    let value = json!({
        "id": id,
        "state": if success { "done" } else { "fail" },
        "name": name_of(path.as_deref(), &url),
        "open": path.is_some(),
    });
    let app = webview.app_handle().clone();
    // 받기 화면이 없는 페이지면 탐색기에서 받은 파일을 보인다.
    tell(webview, value, move |shown| {
        if let (false, Some(path)) = (shown, &path) {
            let _ = app.opener().reveal_item_in_dir(path);
        }
    });
}

fn path_of(id: u32) -> Result<PathBuf, String> {
    LIST.lock()
        .ok()
        .and_then(|list| list.iter().find(|d| d.id == id)?.path.clone())
        .filter(|p| p.exists())
        .ok_or_else(|| "받은 파일이 없어요".to_string())
}

/// 연 프로그램이 끝날 때까지 기다리는 OS 가 있어 따로 돌린다. 파일이 있는지만 답한다.
fn open_later(webview: &Webview, id: u32, folder: bool) -> Result<(), String> {
    links::allow(webview, false)?;
    let path = path_of(id)?;
    let app = webview.app_handle().clone();
    thread::spawn(move || {
        let opener = app.opener();
        let result = if folder {
            opener.reveal_item_in_dir(&path)
        } else {
            opener.open_path(path.to_string_lossy(), None::<&str>)
        };
        note(|| format!("받은 파일 열기 {id} 폴더 {folder}: {result:?}"));
    });
    Ok(())
}

#[tauri::command]
pub fn desktop_open_file(webview: Webview, id: u32) -> Result<(), String> {
    open_later(&webview, id, false)
}

#[tauri::command]
pub fn desktop_open_folder(webview: Webview, id: u32) -> Result<(), String> {
    open_later(&webview, id, true)
}
