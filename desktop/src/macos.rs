//! 맥에서만 쓰는 호출. windows.rs 와 같은 이름의 함수를 둔다.

use std::sync::Once;

/// CGEventSourceStateID 의 kCGEventSourceStateCombinedSessionState.
const COMBINED_SESSION: i32 = 0;
/// CGEventType 의 kCGAnyInputEventType.
const ANY_INPUT: u32 = u32::MAX;

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGEventSourceSecondsSinceLastEventType(state: i32, event_type: u32) -> f64;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayIsAsleep(display: u32) -> u32;
}

/// 이 세션의 화면이 잠겼는지. 잠금은 입력이 없는 것으로 걸러져 따로 보지 않는다.
pub fn session_locked() -> Option<bool> {
    None
}

#[cfg(feature = "autotest")]
pub fn input_desktop_locked() -> bool {
    false
}

/// 마지막 키보드나 마우스 입력에서 지난 밀리초.
pub fn idle_ms() -> u32 {
    // SAFETY: 값만 돌려주는 호출이다.
    let seconds = unsafe { CGEventSourceSecondsSinceLastEventType(COMBINED_SESSION, ANY_INPUT) };
    if seconds.is_finite() && seconds > 0.0 {
        (seconds * 1000.0).min(u32::MAX as f64) as u32
    } else {
        0
    }
}

#[cfg(feature = "autotest")]
pub fn idle_source() -> String {
    "CGEventSource".to_string()
}

/// 입력 시각을 그때그때 물어 따로 지켜보지 않는다.
pub fn watch_idle() {}

/// 주 모니터가 잠들었는지.
pub fn screens_off() -> bool {
    // SAFETY: 값만 돌려주는 호출이다.
    unsafe { CGDisplayIsAsleep(CGMainDisplayID()) != 0 }
}

/// 창을 보이며 앱을 앞으로 가져와 따로 할 것이 없다.
pub fn bring_front(_app: &tauri::AppHandle) {}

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

static APP_SET: Once = Once::new();

/// 알림을 띄운다. 누르면 `activated` 를 부른다.
/// 누르기를 기다리는 호출이 막혀 있으므로 알림마다 따로 기다린다.
pub fn toast(
    app_id: &str,
    title: &str,
    body: &str,
    activated: impl Fn() + Send + 'static,
) -> Result<(), String> {
    let app_id = app_id.to_string();
    APP_SET.call_once(|| {
        let _ = mac_notification_sys::set_application(&app_id);
    });
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::Builder::new()
        .name("toast".into())
        .spawn(move || {
            let sent = mac_notification_sys::Notification::new()
                .title(&title)
                .message(&body)
                .wait_for_click(true)
                .send();
            if let Ok(mac_notification_sys::NotificationResponse::Click) = sent {
                activated();
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// WKWebView 는 끌어 놓거나 붙여 넣은 파일을 그대로 페이지에 넘겨 껍데기가 클립보드를 읽지 않는다.
pub fn clipboard_uris(_app: &tauri::AppHandle) -> Result<Vec<String>, String> {
    Err("이 OS 에서는 쓰지 않아요".into())
}

pub fn pasted_recently() -> bool {
    false
}
