#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "autotest")]
mod autotest;
mod badge;
mod downloads;
mod files;
mod links;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
mod notify;
mod settings;
mod update;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use linux as platform;
#[cfg(target_os = "macos")]
use macos as platform;
#[cfg(windows)]
use windows as platform;

#[cfg(windows)]
use tauri::menu::CheckMenuItem;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
#[cfg(target_os = "linux")]
use tauri::DragDropEvent;
#[cfg(windows)]
use tauri::Wry;
#[cfg(target_os = "macos")]
use tauri::RunEvent;
use tauri::{AppHandle, Manager, WebviewWindowBuilder, WindowEvent};
#[cfg(windows)]
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_window_state::{AppHandleExt as _, StateFlags};

/// 로그인 시 실행이 주는 인자. 이 인자로 시작하면 창을 만들되 보이지 않는다.
const HIDDEN_ARG: &str = "--hidden";
/// 시험 빌드에서 이 인자로 시작하면 트레이를 누르지 않아도 자동 시험을 돌린다.
#[cfg(feature = "autotest")]
const AUTOTEST_ARG: &str = "--autotest";
/// 시험 빌드에서 `--autotest-save=<주소>` 로 시작하면 그 주소를 받아 본다.
#[cfg(feature = "autotest")]
const AUTOTEST_SAVE_ARG: &str = "--autotest-save=";
/// 시험 빌드에서 `--autotest-script=<파일>` 로 시작하면 그 스크립트를 주 창에서 돌린다.
#[cfg(feature = "autotest")]
const AUTOTEST_SCRIPT_ARG: &str = "--autotest-script=";

/// 창과 트레이, 알림에 보이는 앱 이름.
#[cfg(not(target_os = "linux"))]
pub const APP_NAME: &str = "두노트";
#[cfg(target_os = "linux")]
pub const APP_NAME: &str = "donote";

/// 보일지는 시작 인자와 사용자가 정하므로 창 상태에서 뺀다.
/// 리눅스는 창 관리자(Hyprland 의 타일)가 크기와 자리를 정하고, 타일 창을 최대화로 남겨 다시 켤 때 화면을 다 덮으므로 남기지 않는다.
pub fn window_state_flags() -> StateFlags {
    if cfg!(not(target_os = "linux")) {
        StateFlags::all() - StateFlags::VISIBLE
    } else {
        StateFlags::empty()
    }
}

fn main() {
    let hidden = std::env::args().any(|arg| arg == HIDDEN_ARG);
    let builder = tauri::Builder::default();
    // 리눅스는 데스크톱 환경의 시작 앱 설정으로 켜므로 앱이 정하지 않는다.
    #[cfg(windows)]
    let builder = builder.plugin(
        tauri_plugin_autostart::Builder::new()
            .arg(HIDDEN_ARG)
            .build(),
    );
    builder
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|arg| arg == HIDDEN_ARG) {
                show_main(app);
            }
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(window_state_flags())
                .with_filter(|label| label == "main")
                .build(),
        )
        // 링크 클릭을 페이지 스크립트로 가로채지 않게 해서 새 창 요청이 links 의 처리로 오게 한다.
        .plugin(
            tauri_plugin_opener::Builder::new()
                .open_js_links_on_click(false)
                .build(),
        )
        // 둘은 Rust 에서만 쓰고 페이지에는 권한을 주지 않는다.
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            notify::desktop_front,
            notify::desktop_notify,
            notify::desktop_badge,
            settings::desktop_autostart,
            settings::desktop_set_autostart,
            downloads::desktop_open_file,
            downloads::desktop_open_folder,
            update::desktop_version,
            update::desktop_check_update,
            files::desktop_clipboard_files,
            files::desktop_take_file,
        ])
        .setup(move |app| {
            let app = app.handle();
            #[cfg(windows)]
            settings::autostart_first_run(app);
            #[cfg(target_os = "linux")]
            downloads::clear_opened(app);
            main_window(app)?;
            tray(app)?;
            platform::watch_idle();
            if !hidden {
                show_main(app);
            }
            update::watch(app);
            #[cfg(feature = "autotest")]
            {
                autotest::watch_page(app.clone());
                links::note(|| format!("앱 시작, 숨은 채 {hidden}"));
                autotest::watch_clock();
                if hidden {
                    autotest::measure_hidden_start(app.clone());
                }
                if std::env::args().any(|arg| arg == AUTOTEST_ARG) {
                    autotest::start_later(app.clone());
                }
                if let Some(url) = std::env::args()
                    .find_map(|arg| arg.strip_prefix(AUTOTEST_SAVE_ARG).map(str::to_string))
                {
                    autotest::save_later(app.clone(), url);
                }
                if let Some(path) = std::env::args()
                    .find_map(|arg| arg.strip_prefix(AUTOTEST_SCRIPT_ARG).map(str::to_string))
                {
                    autotest::script_later(app.clone(), path);
                }
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("두노트를 시작하지 못했어요")
        .run(|_app, _event| {
            // 창을 숨긴 뒤 Dock 아이콘을 누르면 창을 다시 보인다.
            #[cfg(target_os = "macos")]
            if let RunEvent::Reopen { .. } = _event {
                show_main(_app);
            }
        });
}

fn main_window(app: &AppHandle) -> tauri::Result<()> {
    let Some(config) = app.config().app.windows.first().cloned() else {
        return Ok(());
    };
    let builder = WebviewWindowBuilder::from_config(app, &config)?
        .visible(false)
        .title(APP_NAME);
    #[cfg(target_os = "linux")]
    let builder = builder
        .initialization_script(files::SCRIPT)
        .initialization_script(platform::PAGE_SCRIPT);
    #[cfg(feature = "autotest")]
    let builder = builder.initialization_script(autotest::CAPTURE);
    let window = links::guard(app, builder).build()?;
    #[cfg(target_os = "linux")]
    platform::watch_keys(&window);
    let handle = app.clone();
    window.on_window_event(move |event| {
        #[cfg(target_os = "linux")]
        if let WindowEvent::DragDrop(drag) = event {
            match drag {
                DragDropEvent::Enter { position, .. } => {
                    files::drag_over(&handle, position.x, position.y, true)
                }
                DragDropEvent::Over { position } => {
                    files::drag_over(&handle, position.x, position.y, false)
                }
                DragDropEvent::Drop { paths, position } => {
                    files::drop_files(&handle, position.x, position.y, paths)
                }
                DragDropEvent::Leave => files::drag_leave(&handle),
                _ => {}
            }
        }
        if let WindowEvent::CloseRequested { api, .. } = event {
            api.prevent_close();
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.hide();
                links::note(|| "창 숨김".to_string());
            }
            // 로그오프나 재부팅으로 끝나면 저장할 기회가 없어 숨길 때마다 남긴다.
            let _ = handle.save_window_state(window_state_flags());
        }
    });
    Ok(())
}

pub fn show_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if !window.is_visible().unwrap_or(true) {
            links::note(|| "창 보임".to_string());
        }
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        notify::restore_overlay(app);
    }
}

/// 트레이에서 연 창은 Wayland 가 초점을 주지 않을 수 있어 알림을 누를 때처럼 앞으로 가져온다.
fn open_from_tray(app: &AppHandle) {
    show_main(app);
    let app = app.clone();
    std::thread::spawn(move || platform::bring_front(&app));
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = Menu::new(app)?;
    menu.append(&MenuItem::with_id(app, "open", "열기", true, None::<&str>)?)?;
    #[cfg(windows)]
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "로그인 시 실행",
        true,
        app.autolaunch().is_enabled().unwrap_or(false),
        None::<&str>,
    )?;
    #[cfg(windows)]
    menu.append(&autostart)?;
    if update::enabled(app) {
        menu.append(&MenuItem::with_id(
            app,
            "update",
            "업데이트 확인",
            true,
            None::<&str>,
        )?)?;
    }
    #[cfg(feature = "autotest")]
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
        "autotest-lock",
        "잠금 시험",
        true,
        None::<&str>,
    )?)?;
    #[cfg(feature = "autotest")]
    menu.append(&MenuItem::with_id(
        app,
        "toast",
        "알림 시험",
        true,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&MenuItem::with_id(app, "quit", "종료", true, None::<&str>)?)?;

    #[cfg(windows)]
    app.manage(settings::AutostartItem(autostart.clone()));
    #[cfg(windows)]
    let (toggle, refresh) = (autostart.clone(), autostart);
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip(APP_NAME)
        .menu(&menu)
        // 맥의 메뉴 막대 아이콘은 누르면 메뉴를 연다.
        .show_menu_on_left_click(cfg!(target_os = "macos"))
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "open" => open_from_tray(app),
            #[cfg(windows)]
            "autostart" => settings::toggle_autostart(app, &toggle),
            "update" => update::check_now(app),
            "quit" => app.exit(0),
            #[cfg(feature = "autotest")]
            "autotest" => autotest::start(app.clone(), false),
            #[cfg(all(windows, feature = "autotest"))]
            "autotest-lock" => autotest::start(app.clone(), true),
            #[cfg(feature = "autotest")]
            "toast" => autotest::toast(app),
            _ => {}
        })
        .on_tray_icon_event(move |tray, event| match event {
            TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } => open_from_tray(tray.app_handle()),
            // 윈도우 설정에서 끈 것도 메뉴를 열 때 맞춰 보인다.
            #[cfg(windows)]
            TrayIconEvent::Click {
                button: MouseButton::Right,
                button_state: MouseButtonState::Down,
                ..
            } => sync_autostart(tray.app_handle(), &refresh),
            _ => {}
        });
    #[cfg(target_os = "macos")]
    {
        builder = builder.icon_templated(tauri::image::Image::from_bytes(include_bytes!(
            "../icons/macos-tray/32x32.png"
        ))?);
    }
    #[cfg(not(target_os = "macos"))]
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg(windows)]
fn sync_autostart(app: &AppHandle, item: &CheckMenuItem<Wry>) {
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        let _ = item.set_checked(enabled);
    }
}
