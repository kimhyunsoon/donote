//! 페이지가 부르는 알림 명령. 창이 앞에 있는지는 페이지가 아니라 여기서 정한다.

use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::Duration;

use tauri::{AppHandle, Manager, Webview};

use crate::links;

/// 마지막 입력에서 이만큼 지나면 자리에 없는 것으로 본다.
pub const IDLE_LIMIT_MS: u32 = 120_000;
/// 마지막으로 받은 안 읽은 수. 숨은 창에는 작업 표시줄 단추가 없어 다시 보일 때 겹침 아이콘을 다시 건다.
static UNREAD: AtomicU32 = AtomicU32::new(0);
const TITLE_MAX: usize = 100;
const BODY_MAX: usize = 300;

/// 창이 보이고 최소화가 아니고 초점이 있고, 화면이 잠기지도 모두 꺼지지도 않았고 최근 입력이 있다.
pub fn is_front(
    visible: bool,
    minimized: bool,
    focused: bool,
    locked: Option<bool>,
    idle_ms: u32,
    screens_off: bool,
) -> bool {
    visible
        && !minimized
        && focused
        && locked != Some(true)
        && idle_ms < IDLE_LIMIT_MS
        && !screens_off
}

pub fn front(app: &AppHandle) -> bool {
    let Some(main) = app.get_webview_window("main") else {
        return false;
    };
    let (locked, idle) = (
        crate::platform::session_locked(),
        crate::platform::idle_ms(),
    );
    is_front(
        main.is_visible().unwrap_or(false),
        main.is_minimized().unwrap_or(false),
        main.is_focused().unwrap_or(false),
        locked,
        idle,
        crate::platform::screens_off(),
    )
}

fn cut(text: &str, max: usize) -> String {
    match text.char_indices().nth(max) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.to_string(),
    }
}

/// 주 창을 보이고 알림 자리로 옮긴다. 묶은 알림이면 첫 화면으로.
fn open_notice(app: &AppHandle, id: Option<u64>) {
    crate::show_main(app);
    let hash = match id {
        Some(id) => format!("#/notice/{id}"),
        None => "#/".to_string(),
    };
    if let (Some(main), Ok(hash)) = (app.get_webview_window("main"), serde_json::to_string(&hash)) {
        let _ = main.eval(format!("location.hash = {hash}"));
    }
}

/// 시험 기록에 남기는 주 창의 상태.
fn window_state(app: &AppHandle) -> &'static str {
    match app.get_webview_window("main") {
        Some(main) if !main.is_visible().unwrap_or(false) => "창 숨음",
        Some(main) if main.is_minimized().unwrap_or(false) => "창 최소화",
        Some(main) if main.is_focused().unwrap_or(false) => "창 초점",
        Some(_) => "창 보임",
        None => "창 없음",
    }
}

/// 앞에 있지 않을 때만 토스트를 띄우고 띄웠는지 돌려준다.
pub fn notify(app: &AppHandle, id: Option<u64>, title: &str, body: &str) -> bool {
    if front(app) {
        links::note(|| format!("알림 앞이라 띄우지 않음 {id:?}"));
        return false;
    }
    let (title, body) = (cut(title, TITLE_MAX), cut(body, BODY_MAX));
    {
        let handle = app.clone();
        let shown = crate::platform::toast(&app.config().identifier, &title, &body, move || {
            links::note(|| format!("알림 누름 {id:?}"));
            open_notice(&handle, id);
            crate::platform::bring_front(&handle);
        });
        links::note(|| format!("알림 띄움 {id:?} {title}, {}: {shown:?}", window_state(app)));
        shown.is_ok()
    }
}

/// 작업 표시줄 겹침 아이콘(리눅스는 트레이 아이콘의 점, 맥은 Dock 배지)과 트레이 풍선 글에 안 읽은 수를 보인다. 0 이면 지운다.
pub fn badge(app: &AppHandle, count: u32) {
    links::note(|| format!("배지 {count}"));
    UNREAD.store(count, Ordering::Relaxed);
    overlay(app, count);
    if let Some(tray) = app.tray_by_id("main") {
        let tip = match count {
            0 => crate::APP_NAME.to_string(),
            n => format!("{}, 안 읽은 알림 {n}개", crate::APP_NAME),
        };
        let _ = tray.set_tooltip(Some(tip));
    }
}

#[cfg(windows)]
fn overlay(app: &AppHandle, count: u32) {
    if let Some(main) = app.get_webview_window("main") {
        let icon = crate::badge::rgba(count)
            .map(|px| tauri::image::Image::new_owned(px, crate::badge::SIZE, crate::badge::SIZE));
        let _ = main.set_overlay_icon(icon);
    }
}

/// 맥은 Dock 아이콘에 안 읽은 수를 붙인다.
#[cfg(target_os = "macos")]
fn overlay(app: &AppHandle, count: u32) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.set_badge_count((count > 0).then_some(count as i64));
    }
}

/// 리눅스는 안 읽은 것이 있으면 트레이 아이콘에 점을 붙인다. 숫자는 보이지 않는다.
#[cfg(target_os = "linux")]
fn overlay(app: &AppHandle, count: u32) {
    use std::sync::atomic::AtomicBool;
    use std::sync::OnceLock;
    use tauri::image::Image;

    static DOTTED: AtomicBool = AtomicBool::new(false);
    static ICONS: OnceLock<Option<(Image<'static>, Image<'static>)>> = OnceLock::new();
    let dot = count > 0;
    if DOTTED.swap(dot, Ordering::Relaxed) == dot {
        return;
    }
    let icons = ICONS.get_or_init(|| {
        let icon = app.default_window_icon()?;
        let (width, height) = (icon.width(), icon.height());
        let plain = Image::new_owned(icon.rgba().to_vec(), width, height);
        let dotted = Image::new_owned(
            crate::badge::with_dot(icon.rgba(), width, height),
            width,
            height,
        );
        Some((plain, dotted))
    });
    if let (Some((plain, dotted)), Some(tray)) = (icons, app.tray_by_id("main")) {
        let icon = if dot { dotted } else { plain };
        let _ = tray.set_icon(Some(icon.clone()));
    }
}

/// 창을 보인 뒤 작업 표시줄 단추가 생길 때를 기다려 겹침 아이콘을 다시 건다.
pub fn restore_overlay(app: &AppHandle) {
    let count = UNREAD.load(Ordering::Relaxed);
    if count == 0 || cfg!(not(windows)) {
        return;
    }
    let app = app.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(500));
        overlay(&app, UNREAD.load(Ordering::Relaxed));
    });
}

#[tauri::command]
pub fn desktop_front(webview: Webview) -> Result<bool, String> {
    links::allow(&webview, true)?;
    Ok(front(webview.app_handle()))
}

#[tauri::command]
pub fn desktop_notify(
    webview: Webview,
    id: Option<u64>,
    title: String,
    body: String,
) -> Result<bool, String> {
    links::allow(&webview, true)?;
    Ok(notify(webview.app_handle(), id, &title, &body))
}

#[tauri::command]
pub fn desktop_badge(webview: Webview, count: u32) -> Result<(), String> {
    links::allow(&webview, true)?;
    badge(webview.app_handle(), count);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_needs_everything() {
        assert!(is_front(true, false, true, Some(false), 0, false));
        assert!(is_front(true, false, true, None, 1000, false));
        assert!(!is_front(false, false, true, Some(false), 0, false));
        assert!(!is_front(true, true, true, Some(false), 0, false));
        assert!(!is_front(true, false, false, Some(false), 0, false));
        assert!(!is_front(true, false, true, Some(true), 0, false));
        assert!(!is_front(
            true,
            false,
            true,
            Some(false),
            IDLE_LIMIT_MS,
            false
        ));
        assert!(!is_front(true, false, true, None, 0, true));
    }

    #[test]
    fn cut_keeps_whole_chars() {
        assert_eq!(cut("가나다", 5), "가나다");
        assert_eq!(cut("가나다", 2), "가나…");
    }
}
