//! 끌어 놓거나 붙여 넣은 로컬 파일을 페이지에 넘긴다.
//! WebKitGTK 는 파일 관리자에서 온 파일을 파일이 아니라 file:// 주소 글로 넘긴다. 그래서 끌어 놓은 경로나
//! 클립보드의 경로를 껍데기가 읽고, 페이지에서 파일을 실은 끌어 놓기와 붙여 넣기 이벤트를 다시 일으킨다.
//! 페이지는 껍데기가 방금 허락한 번호로만 파일을 받고, 경로는 고르지 못한다.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use tauri::ipc::Response;
#[cfg(target_os = "linux")]
use tauri::AppHandle;
use tauri::{Manager, Webview};

use crate::links::{self, note};

/// 허락한 파일을 받을 수 있는 시간. 한 번 받으면 끝난다.
const GRANT_TTL: Duration = Duration::from_secs(60);
/// 이보다 큰 파일은 넘기지 않는다. 올리기 한도는 이보다 훨씬 작아 페이지가 안내한다.
const MAX_BYTES: u64 = 256 * 1024 * 1024;

struct Grant {
    id: u32,
    path: PathBuf,
    at: Instant,
}

static NEXT: AtomicU32 = AtomicU32::new(1);
static GRANTS: Mutex<Vec<Grant>> = Mutex::new(Vec::new());

#[cfg(target_os = "linux")]
/// 페이지에 넣는 도우미. 껍데기가 부르는 함수와 붙여 넣기 가로채기를 둔다.
pub const SCRIPT: &str = r#"(function () {
  if (window.__donoteFiles) return;
  var invoke = function (cmd, args) { return window.__TAURI_INTERNALS__.invoke(cmd, args); };
  var placeholder = function () {
    var dt = new DataTransfer();
    dt.items.add(new File([], ''));
    return dt;
  };
  var at = function (x, y) { return document.elementFromPoint(x, y) || document.body; };
  var fire = function (target, type, dt, x, y) {
    target.dispatchEvent(new DragEvent(type, { dataTransfer: dt, bubbles: true, cancelable: true, clientX: x, clientY: y, relatedTarget: null }));
  };
  var load = function (list) {
    return Promise.all(list.map(function (f) {
      return invoke('desktop_take_file', { id: f.id }).then(function (bytes) {
        return new File([bytes], f.name, { type: f.type });
      });
    })).then(function (files) {
      var dt = new DataTransfer();
      files.forEach(function (f) { dt.items.add(f); });
      return dt;
    });
  };
  window.__donoteFiles = {
    over: function (x, y, first) {
      var target = at(x, y);
      var dt = placeholder();
      if (first) fire(target, 'dragenter', dt, x, y);
      fire(target, 'dragover', dt, x, y);
    },
    leave: function () {
      document.body.dispatchEvent(new DragEvent('dragleave', { dataTransfer: placeholder(), bubbles: true, cancelable: true, relatedTarget: null }));
    },
    drop: function (x, y, list) {
      if (!list.length) return this.leave();
      load(list).then(function (dt) {
        var target = at(x, y);
        fire(target, 'dragover', dt, x, y);
        fire(target, 'drop', dt, x, y);
      }, function () { window.__donoteFiles.leave(); });
    }
  };
  // 파일 관리자에서 복사한 파일은 주소 글로만 오고, 웹뷰는 그 file:// 주소를 페이지에 비워서 준다.
  // 껍데기가 방금 붙여 넣기 키를 받았고 클립보드에 파일이 있을 때만 파일로 바꿔 다시 붙여 넣는다.
  window.addEventListener('paste', function (e) {
    var data = e.clipboardData;
    if (!e.isTrusted || !data) return;
    var types = Array.prototype.slice.call(data.types);
    if (types.indexOf('Files') !== -1 || types.indexOf('text/uri-list') === -1) return;
    var uris = data.getData('text/uri-list');
    if (uris !== '' && !/^file:\/\//m.test(uris)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    var target = e.target;
    invoke('desktop_clipboard_files', { uris: uris }).then(load).then(function (dt) {
      if (!dt.files.length) return;
      target.dispatchEvent(new ClipboardEvent('paste', { clipboardData: dt, bubbles: true, cancelable: true }));
    }, function () {});
  }, true);
})();"#;

/// 파일 경로를 허락하고 페이지에 넘길 목록을 만든다. 폴더와 너무 큰 파일, 없는 경로는 뺀다.
fn grant(paths: &[PathBuf]) -> Vec<Value> {
    let Ok(mut grants) = GRANTS.lock() else {
        return Vec::new();
    };
    grants.retain(|g| g.at.elapsed() < GRANT_TTL);
    let mut list = Vec::new();
    for path in paths {
        let Ok(meta) = std::fs::metadata(path) else {
            continue;
        };
        if !path.is_absolute() || !meta.is_file() || meta.len() > MAX_BYTES {
            note(|| format!("넘기지 않는 파일 {}", path.display()));
            continue;
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        grants.push(Grant {
            id,
            path: path.clone(),
            at: Instant::now(),
        });
        list.push(json!({
            "id": id,
            "name": path.file_name().map(|n| n.to_string_lossy()).unwrap_or_default(),
            "type": mime_of(path),
        }));
    }
    list
}

fn mime_of(path: &Path) -> &'static str {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "svg" => "image/svg+xml",
        "bmp" => "image/bmp",
        "heic" => "image/heic",
        "avif" => "image/avif",
        "pdf" => "application/pdf",
        "txt" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "json" => "application/json",
        "zip" => "application/zip",
        "mp4" => "video/mp4",
        "mov" => "video/quicktime",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        _ => "",
    }
}

fn file_uri_paths(uris: &str) -> Vec<PathBuf> {
    uris.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| tauri::Url::parse(line).ok())
        .filter(|url| url.scheme() == "file")
        .filter_map(|url| url.to_file_path().ok())
        .collect()
}

#[cfg(target_os = "linux")]
/// 창 위로 파일을 끌어 온 것을 페이지에 알린다. `first` 면 들어온 것이다.
pub fn drag_over(app: &AppHandle, x: f64, y: f64, first: bool) {
    call(app, &format!("over({x}, {y}, {first})"));
}

#[cfg(target_os = "linux")]
pub fn drag_leave(app: &AppHandle) {
    call(app, "leave()");
}

#[cfg(target_os = "linux")]
/// 놓은 파일을 허락하고 페이지에서 놓기 이벤트를 일으킨다.
pub fn drop_files(app: &AppHandle, x: f64, y: f64, paths: &[PathBuf]) {
    let list = grant(paths);
    note(|| format!("파일 놓음 {}개 중 {}개 넘김", paths.len(), list.len()));
    call(app, &format!("drop({x}, {y}, {})", Value::Array(list)));
}

#[cfg(target_os = "linux")]
fn call(app: &AppHandle, body: &str) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.eval(format!(
            "window.__donoteFiles && window.__donoteFiles.{body}"
        ));
    }
}

/// 클립보드의 파일들을 허락한다. 주 창이 방금 붙여 넣기 키를 받았을 때만.
/// 페이지가 받은 주소가 있으면 클립보드와 같아야 한다.
#[tauri::command]
pub async fn desktop_clipboard_files(webview: Webview, uris: String) -> Result<Vec<Value>, String> {
    links::allow(&webview, true)?;
    if !crate::platform::pasted_recently() {
        note(|| "붙여 넣기 키 없이 클립보드 파일을 찾아 넘기지 않음".to_string());
        return Err("붙여 넣은 때가 아니에요".into());
    }
    let held = crate::platform::clipboard_uris(webview.app_handle())?;
    let wanted = file_uri_paths(&held.join("\n"));
    let told = file_uri_paths(&uris);
    if wanted.is_empty() || (!told.is_empty() && told != wanted) {
        note(|| format!("붙여 넣을 파일 없음, 페이지가 받은 주소 {}개", told.len()));
        return Err("클립보드에 파일이 없어요".into());
    }
    let list = grant(&wanted);
    note(|| format!("파일 붙여 넣음 {}개 중 {}개 넘김", wanted.len(), list.len()));
    Ok(list)
}

/// 허락한 파일 하나를 읽어 준다. 한 번만 받는다.
#[tauri::command]
pub async fn desktop_take_file(webview: Webview, id: u32) -> Result<Response, String> {
    links::allow(&webview, true)?;
    let path = {
        let mut grants = GRANTS.lock().map_err(|e| e.to_string())?;
        let at = grants
            .iter()
            .position(|g| g.id == id && g.at.elapsed() < GRANT_TTL)
            .ok_or("허락하지 않은 파일이에요")?;
        grants.remove(at).path
    };
    std::fs::read(&path)
        .map(Response::new)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_file_uris_only() {
        let uris = "# 주석\r\nfile:///home/a/%EB%B3%B4%EA%B3%A0.pdf\r\nhttps://example.com/x\r\n\r\nfile:///tmp/b c.txt\n";
        assert_eq!(
            file_uri_paths(uris),
            vec![
                PathBuf::from("/home/a/보고.pdf"),
                PathBuf::from("/tmp/b c.txt")
            ]
        );
    }

    #[test]
    fn grant_is_taken_once() {
        let dir = std::env::temp_dir().join(format!("donote-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.png");
        std::fs::write(&file, b"x").unwrap();
        let list = grant(&[file.clone(), dir.clone(), dir.join("none")]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["type"], "image/png");
        let id = list[0]["id"].as_u64().unwrap() as u32;
        let mut grants = GRANTS.lock().unwrap();
        let at = grants.iter().position(|g| g.id == id).unwrap();
        assert_eq!(grants.remove(at).path, file);
        std::mem::drop(grants);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
