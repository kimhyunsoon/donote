//! 리눅스에서만 쓰는 호출. windows.rs 와 같은 이름의 함수를 둔다.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use tauri::Manager as _;

/// 주 창이 마지막으로 붙여 넣기 키를 받은 때.
static PASTED: Mutex<Option<Instant>> = Mutex::new(None);
/// 붙여 넣기 키 뒤 이 안에서만 클립보드의 파일을 넘긴다.
const PASTE_WINDOW: Duration = Duration::from_secs(3);

/// 이 세션의 화면이 잠겼는지. 잠금 화면 도구를 쓰지 않아 알 수 없다.
pub fn session_locked() -> Option<bool> {
    None
}

#[cfg(feature = "autotest")]
pub fn input_desktop_locked() -> bool {
    false
}

/// 마지막 키보드나 마우스 입력에서 지난 밀리초. 잴 수 없으면 0.
pub fn idle_ms() -> u32 {
    0
}

#[cfg(feature = "autotest")]
/// 이 PC 의 지금 시각을 `12-10 13:05:22` 꼴로.
pub fn local_time() -> String {
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    // SAFETY: localtime_r 은 넘긴 구조체에만 쓴다.
    let t = unsafe {
        let mut t: libc::tm = std::mem::zeroed();
        libc::localtime_r(&now, &mut t);
        t
    };
    format!(
        "{:02}-{:02} {:02}:{:02}:{:02}",
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec
    )
}

#[cfg(feature = "autotest")]
pub fn lock_screen() -> bool {
    false
}

/// 알림을 띄운다. 누르면 `activated` 를 부른다.
pub fn toast(
    _app_id: &str,
    _title: &str,
    _body: &str,
    _activated: impl Fn() + Send + 'static,
) -> Result<(), String> {
    Err("아직 알림을 띄우지 않아요".into())
}

/// 클립보드에 있는 파일 주소들. GTK 클립보드는 주 스레드에서만 읽는다.
pub fn clipboard_uris(app: &tauri::AppHandle) -> Result<Vec<String>, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let clipboard = gtk::Clipboard::get(&gtk::gdk::SELECTION_CLIPBOARD);
        let uris = clipboard
            .wait_for_uris()
            .into_iter()
            .map(|u| u.to_string())
            .collect::<Vec<_>>();
        let _ = tx.send(uris);
    })
    .map_err(|e| e.to_string())?;
    rx.recv_timeout(std::time::Duration::from_secs(5))
        .map_err(|e| e.to_string())
}

/// 페이지에 넣는 리눅스 도우미.
/// WebKitGTK 는 편집 칸이 초점을 잃어도 그 안에 남은 선택에 커서를 그린다. 초점이 빈 곳이나 단추로 옮겨 가면 그 선택을 지운다.
/// 입력 칸으로 옮길 때는 서식이나 링크를 넣으려고 선택을 쓸 수 있어 두고, 창이 초점을 잃은 것도 두어 돌아왔을 때 그 자리에서 잇는다.
pub const PAGE_SCRIPT: &str = r#"(function () {
  if (window.__donoteCaret) return;
  window.__donoteCaret = true;
  document.addEventListener('focusout', function (e) {
    var from = e.target;
    if (!(from instanceof HTMLElement) || !from.isContentEditable) return;
    setTimeout(function () {
      var to = document.activeElement;
      if (to === from || !document.hasFocus()) return;
      if (to && to !== document.body && !(to instanceof HTMLButtonElement)) return;
      var s = getSelection();
      if (s && s.rangeCount > 0 && from.contains(s.anchorNode)) s.removeAllRanges();
    }, 0);
  }, true);
})();"#;

/// 배율 단계. 브라우저와 비슷하게 둔다.
const ZOOMS: &[f64] = &[
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.25, 1.5, 1.75, 2.0, 2.5, 3.0,
];
const ZOOM_FILE: &str = "zoom";

fn zoom_path(app: &tauri::AppHandle) -> Option<std::path::PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join(ZOOM_FILE))
}

fn saved_zoom(app: &tauri::AppHandle) -> f64 {
    zoom_path(app)
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| text.trim().parse::<f64>().ok())
        .filter(|z| ZOOMS.contains(z))
        .unwrap_or(1.0)
}

/// 지금 배율에서 한 단계 옮긴 배율. `step` 이 0 이면 처음 배율.
fn next_zoom(now: f64, step: i32) -> f64 {
    let at = ZOOMS
        .iter()
        .position(|z| (z - now).abs() < 0.001)
        .unwrap_or(5) as i32;
    match step {
        0 => 1.0,
        _ => ZOOMS[(at + step).clamp(0, ZOOMS.len() as i32 - 1) as usize],
    }
}

/// 주 창의 웹뷰에서 키를 지켜본다.
/// 붙여 넣기 키(Ctrl+V, Ctrl+Shift+V, Shift+Insert)는 때만 남기고 웹뷰가 그대로 받는다.
/// 배율 키(Ctrl 과 +, -, 0)는 여기서 배율을 바꾸고 기억한다. 페이지에 배율 권한을 주지 않으려고 껍데기가 맡는다.
pub fn watch_keys(window: &tauri::WebviewWindow) {
    let app = window.app_handle().clone();
    let start = saved_zoom(&app);
    let _ = window.set_zoom(start);
    let zoom = std::sync::Arc::new(Mutex::new(start));
    let target = window.clone();
    let _ = window.with_webview(move |webview| {
        webview.inner().connect_key_press_event(move |_, event| {
            use gtk::gdk::keys::constants as key;
            let state = event.state();
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let k = event.keyval();
            if (ctrl && (k == key::v || k == key::V)) || (shift && k == key::Insert) {
                if let Ok(mut at) = PASTED.lock() {
                    *at = Some(Instant::now());
                }
                return gtk::glib::Propagation::Proceed;
            }
            if !ctrl {
                return gtk::glib::Propagation::Proceed;
            }
            let step = if k == key::plus || k == key::equal || k == key::KP_Add {
                1
            } else if k == key::minus || k == key::underscore || k == key::KP_Subtract {
                -1
            } else if k == key::_0 || k == key::KP_0 {
                0
            } else {
                return gtk::glib::Propagation::Proceed;
            };
            let Ok(mut now) = zoom.lock() else {
                return gtk::glib::Propagation::Proceed;
            };
            *now = next_zoom(*now, step);
            let _ = target.set_zoom(*now);
            if let Some(path) = zoom_path(&app) {
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::write(path, now.to_string());
            }
            gtk::glib::Propagation::Stop
        });
    });
}

pub fn pasted_recently() -> bool {
    PASTED
        .lock()
        .ok()
        .and_then(|at| *at)
        .is_some_and(|at| at.elapsed() < PASTE_WINDOW)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_moves_one_step_and_stops_at_ends() {
        assert_eq!(next_zoom(1.0, 1), 1.1);
        assert_eq!(next_zoom(1.0, -1), 0.9);
        assert_eq!(next_zoom(3.0, 1), 3.0);
        assert_eq!(next_zoom(0.5, -1), 0.5);
        assert_eq!(next_zoom(1.5, 0), 1.0);
    }
}
