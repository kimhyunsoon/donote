//! 앱 설정 파일과 로그인 시 실행. 처음 한 번만 켜고, 그 뒤로는 사용자가 트레이나 웹 설정에서 정한 대로 둔다.
//! 리눅스는 데스크톱 환경의 시작 앱 설정으로 켜므로 앱이 정하지 않고, 웹 설정은 이 줄을 숨긴다.

#[cfg(windows)]
use std::path::PathBuf;

#[cfg(windows)]
use serde_json::{Map, Value};
#[cfg(windows)]
use tauri::menu::CheckMenuItem;
#[cfg(windows)]
use tauri::Wry;
use tauri::{AppHandle, Manager, Webview};
#[cfg(windows)]
use tauri_plugin_autostart::ManagerExt as _;

use crate::links;

#[cfg(windows)]
const FILE: &str = "settings.json";
#[cfg(windows)]
/// 처음 실행에서 로그인 시 실행을 켰는지. 켠 뒤에는 꺼져 있어도 다시 켜지 않는다.
const AUTOSTART_SET: &str = "autostart_set";

#[cfg(windows)]
fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(FILE))
}

#[cfg(windows)]
fn load(app: &AppHandle) -> Map<String, Value> {
    path(app)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

#[cfg(windows)]
fn save(app: &AppHandle, settings: &Map<String, Value>) {
    let Some(path) = path(app) else {
        return;
    };
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_vec_pretty(settings) {
        let _ = std::fs::write(path, text);
    }
}

#[cfg(windows)]
fn mark_autostart_set(app: &AppHandle) {
    let mut settings = load(app);
    settings.insert(AUTOSTART_SET.into(), Value::Bool(true));
    save(app, &settings);
}

#[cfg(windows)]
pub fn autostart_first_run(app: &AppHandle) {
    if load(app).get(AUTOSTART_SET) == Some(&Value::Bool(true)) {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        mark_autostart_set(app);
    }
}

#[cfg(windows)]
/// 트레이 메뉴의 '로그인 시 실행' 체크. 웹 설정에서 바꿔도 맞춰 보인다.
pub struct AutostartItem(pub CheckMenuItem<Wry>);

#[cfg(windows)]
/// 로그인 시 실행을 켜거나 끄고 트레이 체크를 맞춘다. 바뀐 뒤의 값을 돌려준다.
pub fn set_autostart(app: &AppHandle, want: bool) -> bool {
    let autolaunch = app.autolaunch();
    let result = if want {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    if result.is_ok() {
        mark_autostart_set(app);
    }
    let now = autolaunch.is_enabled().unwrap_or(want && result.is_ok());
    if let Some(item) = app.try_state::<AutostartItem>() {
        let _ = item.0.set_checked(now);
    }
    now
}

#[cfg(windows)]
/// 메뉴의 체크는 누를 때 이미 뒤집혀 있으므로 그 값대로 켜거나 끈다.
pub fn toggle_autostart(app: &AppHandle, item: &CheckMenuItem<Wry>) {
    if let Ok(want) = item.is_checked() {
        set_autostart(app, want);
    }
}

#[cfg(not(windows))]
const NOT_HERE: &str = "이 OS 에서는 앱이 로그인 시 실행을 정하지 않아요";

/// 로그인 시 실행이 켜져 있는지. 앱이 정하지 않는 OS 면 거절한다.
pub fn autostart_enabled(app: &AppHandle) -> Result<bool, String> {
    #[cfg(windows)]
    return app.autolaunch().is_enabled().map_err(|e| e.to_string());
    #[cfg(not(windows))]
    {
        let _ = app;
        Err(NOT_HERE.into())
    }
}

#[tauri::command]
pub fn desktop_autostart(webview: Webview) -> Result<bool, String> {
    links::allow(&webview, true)?;
    autostart_enabled(webview.app_handle())
}

#[tauri::command]
pub fn desktop_set_autostart(webview: Webview, on: bool) -> Result<bool, String> {
    links::allow(&webview, true)?;
    #[cfg(windows)]
    return Ok(set_autostart(webview.app_handle(), on));
    #[cfg(not(windows))]
    {
        let _ = on;
        Err(NOT_HERE.into())
    }
}
