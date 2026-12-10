#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(all(windows, feature = "autotest"))]
mod autotest;
#[cfg(windows)]
mod windows;

use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::webview::DownloadEvent;
use tauri::{AppHandle, Manager, WebviewWindowBuilder};

fn main() {
    tauri::Builder::default()
        .setup(|app| {
            main_window(app.handle())?;
            tray(app.handle())?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("두노트를 시작하지 못했어요");
}

fn main_window(app: &AppHandle) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.first().cloned() else {
        return Ok(());
    };
    WebviewWindowBuilder::from_config(app, &config)?
        .on_download(|_, event| {
            if let DownloadEvent::Finished {
                path: Some(path),
                success: true,
                ..
            } = event
            {
                #[cfg(windows)]
                windows::reveal(&path);
                #[cfg(not(windows))]
                let _ = path;
            }
            true
        })
        .build()?;
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "open", "열기", true, None::<&str>)?)?;
    #[cfg(all(windows, feature = "autotest"))]
    menu.append(&MenuItem::with_id(
        app,
        "autotest",
        "자동 시험",
        true,
        None::<&str>,
    )?)?;
    #[cfg(all(windows, feature = "autotest"))]
    menu.append(&MenuItem::with_id(
        app,
        "toast",
        "알림 시험",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?)?;

    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("두노트")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_main(app),
            "quit" => app.exit(0),
            #[cfg(all(windows, feature = "autotest"))]
            "autotest" => autotest::start(app.clone()),
            #[cfg(all(windows, feature = "autotest"))]
            "toast" => autotest::toast(app),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}
