//! 리눅스에서만 쓰는 호출. windows.rs 와 같은 이름의 함수를 둔다.

use std::collections::HashMap;
use std::io::{Read as _, Write as _};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant};

use gtk::prelude::*;
use tauri::{AppHandle, Manager as _};
use wayland_client::globals::{registry_queue_init, GlobalListContents};
use wayland_client::protocol::{wl_registry, wl_seat};
use wayland_client::{Connection, Dispatch, QueueHandle};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

use crate::links;
use crate::notify::IDLE_LIMIT_MS;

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

/// 알림과 아이콘에 쓰는 이름. .desktop 과 아이콘 파일 이름이고 Wayland 의 창 이름과 같다.
const DESKTOP_ID: &str = "donote";

/// 자리 비움 알림을 받은 때. 그 전 `IDLE_LIMIT_MS` 동안 입력이 없었다.
static IDLE_SINCE: Mutex<Option<Instant>> = Mutex::new(None);
/// 자리 비움을 어떻게 재는지. 시험 결과표에 보인다.
static IDLE_SOURCE: Mutex<String> = Mutex::new(String::new());

fn set_idle_source(text: String) {
    links::note(|| format!("자리 비움 재기: {text}"));
    if let Ok(mut source) = IDLE_SOURCE.lock() {
        *source = text;
    }
}

/// 마지막 키보드나 마우스 입력에서 지난 밀리초. Wayland 는 정한 시간이 지났다는 알림만 주어
/// 그 전에는 0, 뒤에는 `IDLE_LIMIT_MS` 에 그 뒤로 지난 시간을 더한다. 잴 수 없으면 0.
pub fn idle_ms() -> u32 {
    match IDLE_SINCE.lock().ok().and_then(|since| *since) {
        Some(at) => {
            IDLE_LIMIT_MS.saturating_add(at.elapsed().as_millis().min(u32::MAX as u128) as u32)
        }
        None => 0,
    }
}

#[cfg(feature = "autotest")]
pub fn idle_source() -> String {
    IDLE_SOURCE.lock().map(|s| s.clone()).unwrap_or_default()
}

/// 자리 비움 알림을 받는 Wayland 연결을 따로 열어 둔다. Wayland 가 아니거나 합성기가 알림을 주지 않으면 재지 않는다.
pub fn watch_idle() {
    thread::spawn(|| {
        if let Err(e) = idle_loop() {
            if let Ok(mut since) = IDLE_SINCE.lock() {
                *since = None;
            }
            set_idle_source(format!("못 잼 {e}"));
        }
    });
}

struct IdleState;

impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for IdleState {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for IdleState {
    fn event(
        _: &mut Self,
        _: &wl_seat::WlSeat,
        _: wl_seat::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for IdleState {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotifierV1,
        _: <ExtIdleNotifierV1 as wayland_client::Proxy>::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for IdleState {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let now = match event {
            ext_idle_notification_v1::Event::Idled => Some(Instant::now()),
            ext_idle_notification_v1::Event::Resumed => None,
            _ => return,
        };
        if let Ok(mut since) = IDLE_SINCE.lock() {
            *since = now;
        }
    }
}

fn idle_loop() -> Result<(), String> {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return Err("Wayland 아님".into());
    }
    let conn = Connection::connect_to_env().map_err(|e| e.to_string())?;
    let (globals, mut queue) =
        registry_queue_init::<IdleState>(&conn).map_err(|e| e.to_string())?;
    let qh = queue.handle();
    let seat: wl_seat::WlSeat = globals
        .bind(&qh, 1..=1, ())
        .map_err(|e| format!("seat {e}"))?;
    let notifier: ExtIdleNotifierV1 = globals
        .bind(&qh, 1..=2, ())
        .map_err(|e| format!("ext-idle-notify-v1 {e}"))?;
    let version = wayland_client::Proxy::version(&notifier);
    // 버전 2 는 영상 재생 같은 자리 비움 막기를 무시하고 입력만 본다.
    let _notification = if version >= 2 {
        notifier.get_input_idle_notification(IDLE_LIMIT_MS, &seat, &qh, ())
    } else {
        notifier.get_idle_notification(IDLE_LIMIT_MS, &seat, &qh, ())
    };
    set_idle_source(format!("ext-idle-notify-v1 버전 {version}"));
    let mut state = IdleState;
    loop {
        queue
            .blocking_dispatch(&mut state)
            .map_err(|e| format!("연결 끊김 {e}"))?;
    }
}

/// Hyprland 소켓에 요청을 보내고 답을 받는다. Hyprland 가 아니면 None.
fn hypr(request: &str) -> Option<String> {
    let signature = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR")?;
    let path = std::path::Path::new(&runtime)
        .join("hypr")
        .join(signature)
        .join(".socket.sock");
    let mut stream = UnixStream::connect(path).ok()?;
    // 앞 판단은 주 스레드에서 돌아 오래 기다리지 않는다.
    let limit = Some(Duration::from_millis(300));
    stream.set_read_timeout(limit).ok()?;
    stream.set_write_timeout(limit).ok()?;
    stream.write_all(request.as_bytes()).ok()?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).ok()?;
    Some(answer)
}

/// 모니터가 모두 꺼졌는지(dpms). Hyprland 가 아니거나 알 수 없으면 거짓.
pub fn screens_off() -> bool {
    hypr("j/monitors").is_some_and(|json| all_dpms_off(&json))
}

fn all_dpms_off(json: &str) -> bool {
    let Ok(serde_json::Value::Array(monitors)) = serde_json::from_str(json) else {
        return false;
    };
    !monitors.is_empty()
        && monitors
            .iter()
            .all(|m| m.get("dpmsStatus").and_then(serde_json::Value::as_bool) == Some(false))
}

/// 알림이나 트레이로 연 창이 앞으로 오지 않았으면 Hyprland 에 이 앱의 창으로 초점을 옮겨 달라고 한다.
/// Wayland 는 다른 앱이 초점을 가져가는 것을 막아, 숨은 창이 아니면 보이기만 하고 초점이 오지 않을 수 있다.
pub fn bring_front(app: &AppHandle) {
    let focused = || {
        app.get_webview_window("main")
            .and_then(|main| main.is_focused().ok())
            .unwrap_or(false)
    };
    thread::sleep(Duration::from_millis(300));
    if focused() {
        links::note(|| "앞으로 가져온 뒤 초점 있음".to_string());
        return;
    }
    let pid = std::process::id();
    let ok = |answer: Option<String>| answer.is_some_and(|a| a.trim() == "ok");
    // Lua 설정을 쓰는 Hyprland 는 Lua 꼴만 받는다.
    let moved = ok(hypr(&format!(
        "dispatch hl.dsp.focus({{window=\"pid:{pid}\"}})"
    ))) || ok(hypr(&format!("dispatch focuswindow pid:{pid}")));
    thread::sleep(Duration::from_millis(300));
    links::note(|| {
        format!(
            "앞으로 가져온 뒤 초점 없어 Hyprland 로 옮김 {moved}, 초점 {}",
            focused()
        )
    });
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

type Clicked = Box<dyn Fn() + Send>;

/// 알림 서버에 붙은 연결과 누르기를 기다리는 알림들.
struct Notifier {
    proxy: zbus::blocking::Proxy<'static>,
    waiting: Arc<Mutex<HashMap<u32, Clicked>>>,
}

static NOTIFIER: OnceLock<Notifier> = OnceLock::new();

/// 연결 하나로 모든 알림의 누름과 닫힘을 받는다. 알림마다 기다리면 알림 센터에 쌓인 만큼 연결이 남는다.
fn notifier() -> Result<&'static Notifier, String> {
    if let Some(n) = NOTIFIER.get() {
        return Ok(n);
    }
    let text = |e: zbus::Error| e.to_string();
    let conn = zbus::blocking::connection::Builder::session()
        .map_err(text)?
        .method_timeout(Duration::from_secs(3))
        .build()
        .map_err(text)?;
    let proxy = zbus::blocking::Proxy::new(
        &conn,
        "org.freedesktop.Notifications",
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
    )
    .map_err(text)?;
    let signals = proxy.receive_all_signals().map_err(text)?;
    let waiting: Arc<Mutex<HashMap<u32, Clicked>>> = Arc::default();
    let seen = Arc::clone(&waiting);
    thread::spawn(move || {
        for message in signals {
            let header = message.header();
            let body = message.body();
            match header.member().map(|m| m.as_str()) {
                Some("ActionInvoked") => {
                    let Ok((id, key)) = body.deserialize::<(u32, String)>() else {
                        continue;
                    };
                    if key != "default" {
                        continue;
                    }
                    let clicked = seen.lock().ok().and_then(|mut w| w.remove(&id));
                    if let Some(clicked) = clicked {
                        clicked();
                    }
                }
                Some("NotificationClosed") => {
                    if let Ok((id, _)) = body.deserialize::<(u32, u32)>() {
                        if let Ok(mut w) = seen.lock() {
                            w.remove(&id);
                        }
                    }
                }
                _ => {}
            }
        }
    });
    Ok(NOTIFIER.get_or_init(|| Notifier { proxy, waiting }))
}

/// 알림을 띄운다. 누르면 `activated` 를 부른다.
pub fn toast(
    _app_id: &str,
    title: &str,
    body: &str,
    activated: impl Fn() + Send + 'static,
) -> Result<(), String> {
    let notifier = notifier()?;
    let mut hints = HashMap::new();
    hints.insert("desktop-entry", zbus::zvariant::Value::from(DESKTOP_ID));
    let id: u32 = notifier
        .proxy
        .call(
            "Notify",
            &(
                DESKTOP_ID,
                0u32,
                DESKTOP_ID,
                title,
                body,
                vec!["default", "열기"],
                hints,
                -1i32,
            ),
        )
        .map_err(|e| e.to_string())?;
    if let Ok(mut waiting) = notifier.waiting.lock() {
        waiting.insert(id, Box::new(activated));
    }
    Ok(())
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

/// 글을 쓰는 칸에 초점이 없으면 뒤로 간다.
const BACK_UNLESS_TYPING: &str = "(() => { const e = document.activeElement; if (e && (e.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(e.tagName))) return; history.back(); })()";

/// 주 창의 웹뷰에서 키를 지켜본다.
/// 붙여 넣기 키(Ctrl+V, Ctrl+Shift+V, Shift+Insert)는 때만 남기고 웹뷰가 그대로 받는다.
/// Ctrl+W 는 X 와 같이 창을 숨긴다.
/// Ctrl+R 과 F5 는 다시 읽고, Ctrl+Shift+R 과 Ctrl+F5 는 캐시를 거치지 않고 다시 읽는다. WebKitGTK 에는 이 키가 없다.
/// Alt+왼쪽, Alt+오른쪽과 마우스의 뒤로, 앞으로 단추는 기록에서 옮긴다. WebKitGTK 에는 이 키와 단추도 없다.
/// 단추를 키(XF86Back, XF86Forward)로 바꿔 보내는 마우스도 있어 그 키도 받는다.
/// 백스페이스는 글을 쓰는 칸에 초점이 없을 때만 뒤로 간다. 키는 그대로 페이지에도 간다.
/// 배율 키(Ctrl 과 +, -, 0)는 여기서 배율을 바꾸고 기억한다. 페이지에 배율 권한을 주지 않으려고 껍데기가 맡는다.
pub fn watch_keys(window: &tauri::WebviewWindow) {
    let app = window.app_handle().clone();
    let start = saved_zoom(&app);
    let _ = window.set_zoom(start);
    let zoom = std::sync::Arc::new(Mutex::new(start));
    let target = window.clone();
    let page = window.clone();
    let _ = window.with_webview(move |webview| {
        webview.inner().connect_button_press_event(|view, event| {
            use webkit2gtk::WebViewExt as _;
            match event.button() {
                8 => view.go_back(),
                9 => view.go_forward(),
                _ => return gtk::glib::Propagation::Proceed,
            }
            gtk::glib::Propagation::Stop
        });
        webview.inner().connect_key_press_event(move |view, event| {
            use gtk::gdk::keys::constants as key;
            use webkit2gtk::WebViewExt as _;
            let state = event.state();
            let ctrl = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let alt = state.contains(gtk::gdk::ModifierType::MOD1_MASK);
            let k = event.keyval();
            if k == key::Back || k == key::Forward {
                if k == key::Back {
                    view.go_back();
                } else {
                    view.go_forward();
                }
                return gtk::glib::Propagation::Stop;
            }
            if alt && !ctrl && !shift && (k == key::Left || k == key::Right) {
                if k == key::Left {
                    view.go_back();
                } else {
                    view.go_forward();
                }
                return gtk::glib::Propagation::Stop;
            }
            if k == key::BackSpace && !alt && !ctrl && !shift {
                let _ = page.eval(BACK_UNLESS_TYPING);
                return gtk::glib::Propagation::Proceed;
            }
            if k == key::F5 || (ctrl && (k == key::r || k == key::R)) {
                if (ctrl && k == key::F5) || (ctrl && shift) {
                    view.reload_bypass_cache();
                } else {
                    view.reload();
                }
                return gtk::glib::Propagation::Stop;
            }
            if (ctrl && (k == key::v || k == key::V)) || (shift && k == key::Insert) {
                if let Ok(mut at) = PASTED.lock() {
                    *at = Some(Instant::now());
                }
                return gtk::glib::Propagation::Proceed;
            }
            if !ctrl {
                return gtk::glib::Propagation::Proceed;
            }
            if k == key::w || k == key::W {
                let _ = target.close();
                return gtk::glib::Propagation::Stop;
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
    fn dpms_off_only_when_every_monitor_is_off() {
        assert!(all_dpms_off(
            r#"[{"dpmsStatus": false}, {"dpmsStatus": false}]"#
        ));
        assert!(!all_dpms_off(
            r#"[{"dpmsStatus": false}, {"dpmsStatus": true}]"#
        ));
        assert!(!all_dpms_off("[]"));
        assert!(!all_dpms_off("오류"));
        assert!(!all_dpms_off(r#"[{"name": "DP-1"}]"#));
    }

    #[test]
    fn zoom_moves_one_step_and_stops_at_ends() {
        assert_eq!(next_zoom(1.0, 1), 1.1);
        assert_eq!(next_zoom(1.0, -1), 0.9);
        assert_eq!(next_zoom(3.0, 1), 3.0);
        assert_eq!(next_zoom(0.5, -1), 0.5);
        assert_eq!(next_zoom(1.5, 0), 1.0);
    }
}
