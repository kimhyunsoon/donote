//! 창 안에서 여는 주소를 정한다. 서버 주소는 앱 창에서, 그 밖은 기본 브라우저에서 연다.

use std::sync::atomic::{AtomicUsize, Ordering};

use tauri::webview::{NewWindowFeatures, NewWindowResponse};
use tauri::{AppHandle, Manager, Url, Webview, WebviewUrl, WebviewWindowBuilder, Wry};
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

/// 페이지가 부른 명령을 받아도 되는지. 서버 주소를 연 앱 창만 받고, 알림 명령은 주 창만 받는다.
/// 권한 설정이 이미 걸러 주지만 지금 주소를 한 번 더 본다.
pub fn allow(webview: &Webview, main_only: bool) -> Result<(), String> {
    let label = webview.label();
    let app_window = label == "main" || (!main_only && label.starts_with("main-created-"));
    let url = webview.url().map_err(|e| e.to_string())?;
    if app_window && same_origin(webview.app_handle(), &url) {
        Ok(())
    } else {
        Err("허용하지 않는 창이에요".into())
    }
}

/// 시험 빌드에서만 결과표에 남긴다.
pub fn note(_line: impl FnOnce() -> String) {
    #[cfg(feature = "autotest")]
    crate::autotest::note(_line());
}

fn open_outside(app: &AppHandle, url: &Url) {
    if matches!(url.scheme(), "http" | "https" | "mailto") {
        let _ = app.opener().open_url(url.as_str(), None::<&str>);
    }
}

/// 창에 이동 제한, 새 창 처리, 받기 처리를 붙인다. 이 창에서 연 새 창에도 똑같이 붙는다.
/// 윈도우에서는 파일 끌어 놓기를 앱이 가로채지 않고 페이지가 받아 올린다.
pub fn guard<'a>(app: &AppHandle, builder: Builder<'a>) -> Builder<'a> {
    let nav_app = app.clone();
    let new_app = app.clone();
    // WebView2 와 WKWebView 는 놓은 파일을 페이지에 그대로 넘긴다. WebKitGTK 는 주소 글로만 넘겨 앱이 받아 파일로 다시 넘긴다(files).
    #[cfg(not(target_os = "linux"))]
    let builder = builder.disable_drag_drop_handler();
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
            // WebKitGTK 의 내장 뷰어 대신 사용자가 정한 앱으로 연다.
            #[cfg(target_os = "linux")]
            if url.path().starts_with("/api/files/")
                && crate::downloads::open_outside(&new_app, &url)
            {
                note(|| format!("새 창 대신 받아서 엶: {url}"));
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
            crate::downloads::event(&webview, event);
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
        .title(crate::APP_NAME)
        .inner_size(1000.0, 750.0)
        .min_inner_size(360.0, 500.0)
        .window_features(features)
        .on_document_title_changed(|window, title| {
            let _ = window.set_title(&title);
        });
    guard(app, builder).build().map_err(|e| e.to_string())
}
