//! 앱 설정 파일. 로그인 시 실행을 처음 한 번만 켜고, 그 뒤로는 사용자가 정한 대로 둔다.

use std::path::PathBuf;

use serde_json::{Map, Value};
use tauri::menu::CheckMenuItem;
use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_autostart::ManagerExt as _;

const FILE: &str = "settings.json";
/// 처음 실행에서 로그인 시 실행을 켰는지. 켠 뒤에는 꺼져 있어도 다시 켜지 않는다.
const AUTOSTART_SET: &str = "autostart_set";

fn path(app: &AppHandle) -> Option<PathBuf> {
    app.path().app_config_dir().ok().map(|dir| dir.join(FILE))
}

fn load(app: &AppHandle) -> Map<String, Value> {
    path(app)
        .and_then(|path| std::fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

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

fn mark_autostart_set(app: &AppHandle) {
    let mut settings = load(app);
    settings.insert(AUTOSTART_SET.into(), Value::Bool(true));
    save(app, &settings);
}

pub fn autostart_first_run(app: &AppHandle) {
    if load(app).get(AUTOSTART_SET) == Some(&Value::Bool(true)) {
        return;
    }
    if app.autolaunch().enable().is_ok() {
        mark_autostart_set(app);
    }
}

/// 메뉴의 체크는 누를 때 이미 뒤집혀 있으므로 그 값대로 켜거나 끈다.
pub fn toggle_autostart(app: &AppHandle, item: &CheckMenuItem<Wry>) {
    let Ok(want) = item.is_checked() else {
        return;
    };
    let autolaunch = app.autolaunch();
    let result = if want {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    match result {
        Ok(()) => mark_autostart_set(app),
        Err(_) => {
            let _ = item.set_checked(autolaunch.is_enabled().unwrap_or(!want));
        }
    }
}
