//! 창 안에서 여는 주소를 정한다. 서버 주소는 앱 창에서, 그 밖은 기본 브라우저에서 연다.

use std::sync::atomic::{AtomicUsize, Ordering};

use tauri::webview::{DownloadEvent, NewWindowFeatures, NewWindowResponse};
use tauri::{AppHandle, Manager, Url, WebviewUrl, WebviewWindowBuilder, Wry};
use tauri_plugin_opener::OpenerExt as _;

type Builder<'a> = WebviewWindowBuilder<'a, Wry, AppHandle>;

static CREATED: AtomicUsize = AtomicUsize::new(0);

/// 주 창 설정의 주소. 빌드 때 다른 서버 주소로 바꿀 수 있어 설정에서 읽는다.
fn server(app: &AppHandle) -> Option<Url> {
    match &app.config().app.windows.first()?.url {
        WebviewUrl::External(url) => Some(url.clone()),
        _ => None,
    }
}

fn same_origin(app: &AppHandle, url: &Url) -> bool {
    server(app).is_some_and(|server| server.origin() == url.origin())
}

/// 시험 빌드에서만 결과표에 남긴다.
fn note(_line: impl FnOnce() -> String) {
    #[cfg(all(windows, feature = "autotest"))]
    crate::autotest::note(_line());
}

fn open_outside(app: &AppHandle, url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// 창에 이동 제한, 새 창 처리, 받기 처리를 붙인다. 이 창에서 연 새 창에도 똑같이 붙는다.
pub fn guard<'a>(app: &AppHandle, builder: Builder<'a>) -> Builder<'a> {
    let nav_app = app.clone();
    let new_app = app.clone();
    builder
        .on_navigation(move |url| {
            if same_origin(&nav_app, url) || url.as_str() == "about:blank" {
                return true;
            }
            note(|| format!("이동 막고 밖에서 엶: {url}"));
            open_outside(&nav_app, url);
            false
        })
        .on_new_window(move |url, features| {
            if !same_origin(&new_app, &url) {
                note(|| format!("새 창 밖에서 엶: {url}"));
                open_outside(&new_app, &url);
                return NewWindowResponse::Deny;
            }
            match child(&new_app, features) {
                Ok(window) => {
                    note(|| format!("새 창 {}: {url}", window.label()));
                    NewWindowResponse::Create { window }
                }
                Err(e) => {
                    note(|| format!("새 창 만들기 실패 {e}: {url}"));
                    NewWindowResponse::Deny
                }
            }
        })
        .on_download(|webview, event| {
            match &event {
                DownloadEvent::Requested { url, destination } => note(|| {
                    format!(
                        "받기 시작 {}: {url} -> {}",
                        webview.label(),
                        destination.display()
                    )
                }),
                DownloadEvent::Finished { url, success, .. } => {
                    note(|| format!("받기 끝 {} 성공 {success}: {url}", webview.label()))
                }
                _ => {}
            }
            if let DownloadEvent::Finished {
                path: Some(path),
                success: true,
                ..
            } = event
            {
                #[cfg(windows)]
                crate::windows::reveal(&path);
                #[cfg(not(windows))]
                let _ = path;
            }
            true
        })
}

/// 페이지가 새 창으로 연 서버 주소를 담을 앱 창. 로그인이 이어지도록 주 창과 같은 환경을 쓴다.
fn child(app: &AppHandle, features: NewWindowFeatures) -> Result<tauri::WebviewWindow, String> {
    let label = loop {
        let label = format!("main-created-{}", CREATED.fetch_add(1, Ordering::Relaxed));
        if app.get_webview_window(&label).is_none() {
            break label;
        }
    };
    let blank = "about:blank".parse().map_err(|e| format!("{e}"))?;
    let builder = WebviewWindowBuilder::new(app, label, WebviewUrl::External(blank))
        .title("두노트")
        .inner_size(1000.0, 750.0)
        .min_inner_size(360.0, 500.0)
        .window_features(features)
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        });
    guard(app, builder).build().map_err(|e| e.to_string())
}
