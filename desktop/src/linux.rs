//! 리눅스에서만 쓰는 호출. windows.rs 와 같은 이름의 함수를 둔다.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use gtk::prelude::*;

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

/// 주 창의 웹뷰에서 붙여 넣기 키(Ctrl+V, Ctrl+Shift+V, Shift+Insert)를 지켜본다. 키는 웹뷰가 그대로 받는다.
pub fn watch_paste_keys(window: &tauri::WebviewWindow) {
    let _ = window.with_webview(|webview| {
        webview.inner().connect_key_press_event(|_, event| {
            use gtk::gdk::keys::constants as key;
            let state = event.state();
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let k = event.keyval();
            if (ctrl && (k == key::v || k == key::V)) || (shift && k == key::Insert) {
                if let Ok(mut at) = PASTED.lock() {
                    *at = Some(Instant::now());
                }
            }
            gtk::glib::Propagation::Proceed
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
