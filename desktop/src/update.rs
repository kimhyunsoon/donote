//! 새 버전 확인과 설치. 켜질 때와 6시간마다, 그리고 트레이의 '업데이트 확인'에서 본다.
//! 새 버전이 있으면 창을 보이고 묻는다. 아니오면 다음 확인 때 다시 묻는다.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_dialog::{
    DialogExt, MessageDialogBuilder, MessageDialogButtons, MessageDialogKind,
};
use tauri_plugin_updater::{Update, UpdaterExt};
use tauri_plugin_window_state::AppHandleExt as _;

use tauri::Webview;

use crate::links;

const EVERY: Duration = Duration::from_secs(6 * 60 * 60);
/// 로그인 직후처럼 아직 연결이 없어 확인하지 못했으면 이만큼 뒤에 다시 본다.
const RETRY: Duration = Duration::from_secs(10 * 60);
const TIMEOUT: Duration = Duration::from_secs(120);

/// 확인이나 묻는 창이 겹치지 않게 한다.
static BUSY: AtomicBool = AtomicBool::new(false);

/// 시험 빌드는 주소 목록을 비워 새 버전을 받지 않는다.
pub fn enabled(app: &AppHandle) -> bool {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|updater| updater.get("endpoints"))
        .and_then(|endpoints| endpoints.as_array())
        .is_some_and(|endpoints| !endpoints.is_empty())
}

/// 켜질 때 한 번 보고 그 뒤로 6시간마다 본다.
pub fn watch(app: &AppHandle) {
    if !enabled(app) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || loop {
        let reached = tauri::async_runtime::block_on(check(&app, false));
        std::thread::sleep(if reached { EVERY } else { RETRY });
    });
}

/// 트레이와 설정의 '업데이트 확인'. 새 버전이 없거나 확인하지 못해도 알린다.
pub fn check_now(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || tauri::async_runtime::block_on(check(&app, true)));
}

/// 버전 정보를 읽지 못했으면 false. 다른 확인이 도는 중이면 그쪽에 맡기고 true.
async fn check(app: &AppHandle, manual: bool) -> bool {
    if BUSY.swap(true, Ordering::SeqCst) {
        if manual {
            crate::show_main(app);
        }
        return true;
    }
    let found = find(app).await;
    let reached = found.is_ok();
    match found {
        Ok(Some(update)) => ask(app, update).await,
        Ok(None) => {
            if manual {
                let version = &app.package_info().version;
                message(app, &format!("지금 버전({version})이 최신이에요."));
            }
        }
        Err(e) => {
            links::note(|| format!("업데이트 확인 실패 {e}"));
            if manual {
                message(
                    app,
                    "새 버전을 확인하지 못했어요. 인터넷 연결을 확인하고 다시 해 주세요.",
                );
            }
        }
    }
    BUSY.store(false, Ordering::SeqCst);
    reached
}

async fn find(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let handle = app.clone();
    app.updater_builder()
        .timeout(TIMEOUT)
        // 로그인 시 실행으로 숨은 채 켜졌어도 바꾼 뒤에는 창을 보인다. 지금 인자를 넘기지 않고 다시 켜게 한다.
        .restart_after_install(false)
        .installer_arg("/R")
        // 설치 프로그램을 띄우고 바로 끝나므로 창 위치를 먼저 남긴다.
        .on_before_exit(move || {
            let _ = handle.save_window_state(crate::window_state_flags());
        })
        .build()?
        .check()
        .await
}

async fn ask(app: &AppHandle, update: Update) {
    crate::show_main(app);
    let question = format!(
        "새 버전({})이 있어요. 지금 업데이트할까요?\n업데이트하는 동안 두노트가 잠시 꺼졌다 다시 켜져요.",
        update.version
    );
    let yes = dialog(app, question)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "지금 업데이트".into(),
            "나중에".into(),
        ))
        .blocking_show();
    if !yes {
        return;
    }
    // 윈도우에서는 받은 설치 프로그램을 띄운 뒤 앱을 끝내므로 돌아오면 실패한 것이다.
    if let Err(e) = update.download_and_install(|_, _| {}, || {}).await {
        links::note(|| format!("업데이트 설치 실패 {e}"));
        dialog(app, "새 버전을 받지 못했어요. 다음에 다시 물어볼게요.")
            .kind(MessageDialogKind::Warning)
            .blocking_show();
    }
}

fn message(app: &AppHandle, text: &str) {
    crate::show_main(app);
    dialog(app, text).blocking_show();
}

/// 주 창에 붙은 안내 창. 다른 창 뒤에 숨지 않는다.
fn dialog(app: &AppHandle, text: impl Into<String>) -> MessageDialogBuilder<Wry> {
    let dialog = app.dialog().message(text).title("두노트");
    match app.get_webview_window("main") {
        Some(window) => dialog.parent(&window),
        None => dialog,
    }
}

#[tauri::command]
pub fn desktop_version(webview: Webview) -> Result<String, String> {
    links::allow(&webview, true)?;
    Ok(webview.app_handle().package_info().version.to_string())
}

/// 설정의 '업데이트 확인'. 결과는 앱의 창으로 알린다. 업데이트를 받지 않는 시험 빌드면 거절한다.
#[tauri::command]
pub fn desktop_check_update(webview: Webview) -> Result<(), String> {
    links::allow(&webview, true)?;
    let app = webview.app_handle();
    if !enabled(app) {
        return Err("disabled".into());
    }
    check_now(app);
    Ok(())
}
