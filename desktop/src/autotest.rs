//! 시험 빌드에만 있는 트레이 '자동 시험'. 창 상태를 차례로 바꾸며 값을 재고 결과표를 창에 보인다.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::windows;

static RUNNING: AtomicBool = AtomicBool::new(false);

const IDLE_LIMIT_MS: u32 = 120_000;
const SETTLE: Duration = Duration::from_millis(1500);

const PROBE: &str = r#"(function () {
  try {
    return {
      visibility: document.visibilityState,
      focus: document.hasFocus(),
      push: 'PushManager' in window,
      badge: 'setAppBadge' in navigator,
      sw: 'serviceWorker' in navigator,
      ua: navigator.userAgent
    };
  } catch (e) {
    return { error: String(e) };
  }
})()"#;

const PANEL: &str = r#"(function (text, final) {
  try {
    var old = document.getElementById('donote-autotest');
    if (old) old.remove();
    var box = document.createElement('div');
    box.id = 'donote-autotest';
    var s = box.style;
    s.position = 'fixed'; s.inset = '24px'; s.zIndex = '2147483647';
    s.background = '#fff'; s.color = '#111'; s.border = '2px solid #111';
    s.borderRadius = '8px'; s.padding = '16px'; s.display = 'flex';
    s.flexDirection = 'column'; s.gap = '8px'; s.font = '14px sans-serif';
    var area = document.createElement('textarea');
    area.readOnly = true;
    area.value = text;
    area.style.flex = '1'; area.style.font = '12px monospace'; area.style.whiteSpace = 'pre';
    box.appendChild(area);
    if (final) {
      var row = document.createElement('div');
      row.style.display = 'flex'; row.style.gap = '8px';
      var copy = document.createElement('button');
      copy.textContent = '복사';
      copy.onclick = function () {
        area.select();
        var done = function () { copy.textContent = '복사했어요'; };
        if (navigator.clipboard) navigator.clipboard.writeText(text).then(done, function () { document.execCommand('copy'); done(); });
        else { document.execCommand('copy'); done(); }
      };
      var close = document.createElement('button');
      close.textContent = '닫기';
      close.onclick = function () { box.remove(); };
      row.appendChild(copy); row.appendChild(close);
      box.appendChild(row);
    }
    document.body.appendChild(box);
    return true;
  } catch (e) {
    return String(e);
  }
})"#;

pub fn start(app: AppHandle) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let report = match app.get_webview_window("main") {
            Some(main) => run(&app, &main),
            None => "주 창이 없어요".to_string(),
        };
        save(&app, &report);
        crate::show_main(&app);
        thread::sleep(SETTLE);
        if let Some(main) = app.get_webview_window("main") {
            panel(&main, &report, true);
        }
        RUNNING.store(false, Ordering::SeqCst);
    });
}

fn save(app: &AppHandle, report: &str) {
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::write(dir.join("autotest.txt"), report);
    }
}

pub fn toast(app: &AppHandle) {
    let _ = windows::toast(
        &app.config().identifier,
        "두노트 시험",
        "알림 시험으로 띄운 알림이에요",
    );
}

struct Row {
    state: &'static str,
    page: Value,
    visible: bool,
    minimized: bool,
    focused: bool,
    wts_locked: Option<bool>,
    desktop_locked: bool,
    idle_ms: u32,
}

impl Row {
    fn front(&self) -> bool {
        self.visible
            && !self.minimized
            && self.focused
            && self.wts_locked != Some(true)
            && self.idle_ms < IDLE_LIMIT_MS
    }
}

fn run(app: &AppHandle, main: &WebviewWindow) -> String {
    let mut rows = Vec::new();

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.set_focus();
    thread::sleep(SETTLE);
    rows.push(measure(main, "앞"));

    let mut cover_focused = None;
    match cover(app, main) {
        Ok(cover) => {
            thread::sleep(SETTLE);
            cover_focused = cover.is_focused().ok();
            rows.push(measure(main, "다른 창에 가림"));
            let _ = cover.destroy();
        }
        Err(e) => rows.push(failed("다른 창에 가림", &e)),
    }

    crate::show_main(app);
    thread::sleep(SETTLE);
    panel(
        main,
        "5초 뒤에 화면을 잠가요. 잠긴 뒤 다시 풀어 주세요. 결과표가 나올 때까지 아무것도 누르지 마세요.",
        false,
    );
    thread::sleep(Duration::from_secs(5));
    remove_panel(main);
    let locked = windows::lock_screen();
    thread::sleep(Duration::from_secs(4));
    rows.push(measure(main, "잠김"));
    let unlocked = wait_unlocked(Duration::from_secs(300));
    thread::sleep(SETTLE);
    crate::show_main(app);
    thread::sleep(SETTLE);
    rows.push(measure(main, "잠김 푼 뒤"));

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.minimize();
    thread::sleep(SETTLE);
    rows.push(measure(main, "최소화"));

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.hide();
    thread::sleep(SETTLE);
    rows.push(measure(main, "트레이로 숨김"));

    let app_id = app.config().identifier.clone();
    let toast = windows::toast(&app_id, "두노트 시험", "자동 시험이 띄운 알림이에요");

    let checks = Checks {
        locked,
        unlocked,
        cover_focused,
        toast,
    };
    report(app, &rows, &app_id, &checks)
}

fn failed(state: &'static str, error: &str) -> Row {
    Row {
        state,
        page: serde_json::json!({ "error": error }),
        visible: false,
        minimized: false,
        focused: false,
        wts_locked: None,
        desktop_locked: false,
        idle_ms: 0,
    }
}

fn wait_unlocked(limit: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < limit {
        if windows::session_locked() != Some(true) && !windows::input_desktop_locked() {
            return true;
        }
        thread::sleep(Duration::from_millis(500));
    }
    false
}

fn cover(app: &AppHandle, main: &WebviewWindow) -> Result<WebviewWindow, String> {
    let url = "about:blank".parse().map_err(|e| format!("{e}"))?;
    let scale = main.scale_factor().unwrap_or(1.0);
    let position = main
        .outer_position()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let size = main
        .outer_size()
        .map_err(|e| e.to_string())?
        .to_logical::<f64>(scale);
    let window = WebviewWindowBuilder::new(app, "autotest-cover", WebviewUrl::External(url))
        .title("가리는 창")
        .position(position.x, position.y)
        .inner_size(size.width, size.height)
        .focused(true)
        .build()
        .map_err(|e| e.to_string())?;
    thread::sleep(Duration::from_millis(300));
    let _ = window.set_focus();
    Ok(window)
}

fn measure(main: &WebviewWindow, state: &'static str) -> Row {
    Row {
        state,
        page: probe(main),
        visible: main.is_visible().unwrap_or(false),
        minimized: main.is_minimized().unwrap_or(false),
        focused: main.is_focused().unwrap_or(false),
        wts_locked: windows::session_locked(),
        desktop_locked: windows::input_desktop_locked(),
        idle_ms: windows::idle_ms(),
    }
}

fn probe(main: &WebviewWindow) -> Value {
    let (tx, rx) = mpsc::channel();
    if let Err(e) = main.eval_with_callback(PROBE, move |result| {
        let _ = tx.send(result);
    }) {
        return serde_json::json!({ "error": e.to_string() });
    }
    match rx.recv_timeout(Duration::from_secs(5)) {
        Ok(text) => serde_json::from_str(&text).unwrap_or(Value::String(text)),
        Err(_) => serde_json::json!({ "error": "시간 초과" }),
    }
}

fn panel(main: &WebviewWindow, text: &str, last: bool) {
    let text = serde_json::to_string(text).unwrap_or_default();
    let _ = main.eval(format!("{PANEL}({text}, {last})"));
}

fn remove_panel(main: &WebviewWindow) {
    let _ = main.eval("document.getElementById('donote-autotest')?.remove()");
}

fn yes(value: bool) -> &'static str {
    if value {
        "예"
    } else {
        "아니오"
    }
}

fn page_field(page: &Value, key: &str) -> String {
    if let Some(error) = page.get("error") {
        return format!("오류 {error}");
    }
    match page.get(key) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Bool(b)) => yes(*b).to_string(),
        Some(other) => other.to_string(),
        None => "없음".to_string(),
    }
}

struct Checks {
    locked: bool,
    unlocked: bool,
    cover_focused: Option<bool>,
    toast: Result<(), String>,
}

fn report(app: &AppHandle, rows: &[Row], app_id: &str, checks: &Checks) -> String {
    let mut out = String::new();
    let first = rows.first().map(|r| &r.page);
    out.push_str("두노트 데스크톱 자동 시험\n");
    out.push_str(&format!("판: {}\n", app.package_info().version));
    out.push_str(&format!("앱 ID: {app_id}\n"));
    if let Some(page) = first {
        out.push_str(&format!("PushManager: {}\n", page_field(page, "push")));
        out.push_str(&format!("setAppBadge: {}\n", page_field(page, "badge")));
        out.push_str(&format!("serviceWorker: {}\n", page_field(page, "sw")));
        out.push_str(&format!("UA: {}\n", page_field(page, "ua")));
    }
    out.push_str(&format!(
        "화면 잠그기: {}, 다시 풀림 확인: {}\n",
        yes(checks.locked),
        yes(checks.unlocked)
    ));
    out.push_str(&format!(
        "가리는 창이 초점을 받음: {}\n",
        checks.cover_focused.map(yes).unwrap_or("모름")
    ));
    out.push_str(&format!(
        "시험 토스트 띄우기: {}\n\n",
        match &checks.toast {
            Ok(()) => "성공(화면에 떴는지 따로 적어 주세요)".to_string(),
            Err(e) => format!("실패 {e}"),
        }
    ));
    out.push_str(
        "| 상태 | visibilityState | hasFocus | 보임 | 최소화 | 초점 | 잠김(세션) | 잠김(입력 데스크톱) | 입력 뒤 ms | desktop_front |\n",
    );
    out.push_str("|---|---|---|---|---|---|---|---|---|---|\n");
    for row in rows {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row.state,
            page_field(&row.page, "visibility"),
            page_field(&row.page, "focus"),
            yes(row.visible),
            yes(row.minimized),
            yes(row.focused),
            match row.wts_locked {
                Some(v) => yes(v),
                None => "모름",
            },
            yes(row.desktop_locked),
            row.idle_ms,
            yes(row.front()),
        ));
    }
    out
}
