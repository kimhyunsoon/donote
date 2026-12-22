//! 받기. 다운로드 폴더에 받고, 시작과 끝을 페이지에 알린다.
//! 페이지는 받은 파일의 경로를 모르고 번호로만 열기를 부탁한다.
//! 리눅스는 앱 창으로 파일을 보이지 않고 캐시 폴더에 받아 기본 앱으로 연다.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread;
#[cfg(windows)]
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
    /// 받은 뒤 기본 앱으로 열 것. 페이지의 받기 화면에 알리지 않는다.
    open: bool,
}

static NEXT: AtomicU32 = AtomicU32::new(1);
static LIST: Mutex<Vec<Download>> = Mutex::new(Vec::new());
/// 받아서 열기로 한 주소. 받기가 시작되면 빠진다.
static TO_OPEN: Mutex<Vec<Url>> = Mutex::new(Vec::new());
/// 열려고 받은 파일을 두는 캐시 안의 폴더.
const OPEN_DIR: &str = "open";
const KEEP: usize = 30;
#[cfg(windows)]
const WATCH_EVERY: Duration = Duration::from_millis(700);
#[cfg(windows)]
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
        note(|| format!("받기 화면 {state}: {result}"));
        then(result == "true")
    });
    if let Err(e) = sent {
        note(|| format!("받기 화면에 알리지 못함 {e}"));
    }
}

pub fn event(webview: &Webview, event: DownloadEvent) {
    match event {
        DownloadEvent::Requested { url, destination } => {
            let open = take_to_open(&url);
            place(webview, destination, open);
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
                    open,
                });
                let extra = list.len().saturating_sub(KEEP);
                list.drain(..extra);
            }
            if open {
                return;
            }
            tell(
                webview,
                json!({ "id": id, "state": "start", "name": name, "path": path }),
                |_| {},
            );
            #[cfg(windows)]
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

fn take_to_open(url: &Url) -> bool {
    let Ok(mut list) = TO_OPEN.lock() else {
        return false;
    };
    match list.iter().position(|u| u == url) {
        Some(at) => {
            list.remove(at);
            true
        }
        None => false,
    }
}

/// WebKitGTK 는 받을 자리를 실행한 폴더 기준으로 주므로 다운로드 폴더나 캐시 폴더로 옮긴다.
/// WebView2 는 사용자의 다운로드 폴더를 주므로 열 파일만 옮긴다. 같은 이름이 있으면 ` (1)` 을 붙인다.
fn place(webview: &Webview, destination: &mut PathBuf, open: bool) {
    if cfg!(windows) && !open {
        return;
    }
    let paths = webview.app_handle().path();
    let dir = if open {
        paths.app_cache_dir().map(|d| d.join(OPEN_DIR))
    } else {
        // 사용자 폴더 설정(user-dirs.dirs)이 없으면 다운로드 폴더를 몰라 집의 Downloads 를 쓴다.
        paths
            .download_dir()
            .or_else(|_| paths.home_dir().map(|d| d.join("Downloads")))
    };
    let (Ok(dir), Some(name)) = (dir, destination.file_name().map(|n| n.to_owned())) else {
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let name = Path::new(&name);
    let stem = name
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let ext = name
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default();
    let mut path = dir.join(name);
    let mut n = 1;
    while path.exists() {
        path = dir.join(format!("{stem} ({n}){ext}"));
        n += 1;
    }
    *destination = path;
}

#[cfg(target_os = "linux")]
/// 앱 창 대신 기본 앱으로 열 파일을 주 창에서 받기 시작한다.
pub fn open_outside(app: &tauri::AppHandle, url: &Url) -> bool {
    let Some(main) = app.get_webview_window("main") else {
        return false;
    };
    let Ok(href) = serde_json::to_string(url.as_str()) else {
        return false;
    };
    if let Ok(mut list) = TO_OPEN.lock() {
        list.push(url.clone());
    }
    main.eval(format!(
        "(function (h) {{ var a = document.createElement('a'); a.href = h; a.download = ''; document.body.appendChild(a); a.click(); a.remove(); }})({href})"
    ))
    .is_ok()
}

#[cfg(target_os = "linux")]
/// 지난 실행에서 열려고 받은 파일을 지운다. 연 앱은 이미 읽었다.
pub fn clear_opened(app: &tauri::AppHandle) {
    if let Ok(dir) = app.path().app_cache_dir() {
        let _ = std::fs::remove_dir_all(dir.join(OPEN_DIR));
    }
}

/// WebView2 가 끝을 알리지 않을 때가 있어 받을 자리를 지켜본다.
/// 받는 동안은 다른 이름에 쓰다가 끝나면 이 이름으로 옮기므로, 파일이 생기고 크기가 그대로면 끝난 것이다.
/// 이름만 미리 잡아 둔 빈 파일은 끝으로 보지 않는다.
#[cfg(windows)]
fn watch(webview: Webview, id: u32, path: PathBuf) {
    thread::spawn(move || {
        let started = Instant::now();
        let mut last = None;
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
            if size.is_some_and(|n| n > 0) && size == last && !partial.exists() {
                note(|| format!("받기 끝 지켜봄 {id}"));
                finish(&webview, id, Some(path), true);
                return;
            }
            last = size;
        }
    });
}

#[cfg(windows)]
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
        Some((found.url.clone(), found.open))
    });
    let Some((url, open)) = found else {
        return;
    };
    if open {
        if let Some(path) = path {
            let app = webview.app_handle().clone();
            thread::spawn(move || {
                let opener = app.opener();
                let result = if safe_to_open(&path) {
                    opener.open_path(path.to_string_lossy(), None::<&str>)
                } else {
                    opener.reveal_item_in_dir(&path)
                };
                note(|| format!("받아서 열기 {id}: {result:?}"));
            });
        }
        return;
    }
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

/// 누르기 한 번으로 바로 열어도 되는 문서와 이미지. 그 밖의 파일은 폴더에서 보인다.
fn safe_to_open(path: &std::path::Path) -> bool {
    const SAFE: &[&str] = &[
        "pdf", "png", "jpg", "jpeg", "gif", "webp", "txt", "md", "csv", "docx", "xlsx", "pptx",
        "odt", "ods", "odp", "hwp", "hwpx",
    ];
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| SAFE.contains(&e.to_ascii_lowercase().as_str()))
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
