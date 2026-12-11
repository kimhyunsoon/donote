//! 시험 빌드에만 있는 트레이 '자동 시험'. 창 상태를 차례로 바꾸며 값을 재고 결과표를 창에 보인다.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

use crate::platform;

static RUNNING: AtomicBool = AtomicBool::new(false);
/// 로그인 시 실행으로 숨은 채 시작했을 때 잰 값. 이번 실행에서만 남는다.
static HIDDEN_START: Mutex<Option<HiddenStart>> = Mutex::new(None);
/// 숨은 시작을 재는 중인지. 자동 시험은 이 측정이 끝난 뒤 창을 보인다.
static HIDDEN_PENDING: AtomicBool = AtomicBool::new(false);
/// 새 창 요청, 막은 이동, 받기, 알림 기록. 결과표 끝에 붙인다.
static LINKS: Mutex<Vec<String>> = Mutex::new(Vec::new());
/// 기록을 이어 쓰는 파일. 결과표를 기다리지 않고 볼 수 있다.
static LOG: std::sync::OnceLock<std::path::PathBuf> = std::sync::OnceLock::new();
/// 페이지 기록을 가져오는 간격.
const PAGE_EVERY: Duration = Duration::from_secs(2);
const LINKS_KEEP: usize = 300;
/// 시계를 보는 간격과, 이보다 크게 건너뛰면 절전이나 멈춤으로 보는 기준.
const CLOCK_EVERY: Duration = Duration::from_secs(5);
const CLOCK_JUMP: Duration = Duration::from_secs(60);

/// 끌어 놓기와 붙여 넣기 때 페이지가 받은 것을 남긴다. 페이지마다 처음 읽힐 때 붙는다.
pub const CAPTURE: &str = r#"(function () {
  if (window.__donoteCapture) return;
  window.__donoteCapture = [];
  var seen = {};
  var describe = function (e, phase) {
    var dt = e.dataTransfer || e.clipboardData;
    var items = [];
    if (dt && dt.items) for (var i = 0; i < dt.items.length; i++) items.push(dt.items[i].kind + ':' + dt.items[i].type);
    var files = [];
    if (dt && dt.files) for (var j = 0; j < dt.files.length; j++) files.push(dt.files[j].name + '(' + dt.files[j].size + ')');
    var t = e.target;
    window.__donoteCapture.push(phase + ' ' + e.type + ' types=' + (dt ? JSON.stringify(Array.prototype.slice.call(dt.types || [])) : 'none') +
      ' items=' + JSON.stringify(items) + (e.type === 'paste' && dt ? ' uri-list=' + JSON.stringify(dt.getData('text/uri-list').slice(0, 80)) + ' plain=' + JSON.stringify(dt.getData('text/plain').slice(0, 80)) : '') + ' files=' + JSON.stringify(files) + ' prevented=' + e.defaultPrevented +
      ' target=' + (t && t.tagName ? t.tagName.toLowerCase() + (t.className && typeof t.className === 'string' ? '.' + t.className.split(' ')[0] : '') : String(t)));
    if (window.__donoteCapture.length > 50) window.__donoteCapture.shift();
  };
  ['dragenter', 'drop', 'paste'].forEach(function (type) {
    window.addEventListener(type, function (e) { describe(e, '앞'); }, true);
    window.addEventListener(type, function (e) { describe(e, '뒤'); }, false);
  });
  window.addEventListener('dragover', function (e) {
    var key = (e.dataTransfer ? Array.prototype.slice.call(e.dataTransfer.types || []).join(',') : '') + e.defaultPrevented;
    if (seen[key]) return;
    seen[key] = true;
    describe(e, '뒤');
  }, false);
})();"#;

const SETTLE: Duration = Duration::from_millis(1500);
/// 숨은 창에서 타이머가 도는지 볼 때 기다리는 시간.
const HIDDEN_WAIT: Duration = Duration::from_secs(10);
/// 숨은 채 시작한 뒤 페이지가 읽히기를 기다리는 시간.
const HIDDEN_START_WAIT: Duration = Duration::from_secs(20);

const PROBE: &str = r#"(function () {
  try {
    if (!window.__donoteTicks) {
      window.__donoteTicks = { n: 0 };
      setInterval(function () { window.__donoteTicks.n++; }, 1000);
    }
    return {
      href: location.href,
      label: (window.__TAURI_INTERNALS__ && window.__TAURI_INTERNALS__.metadata && window.__TAURI_INTERNALS__.metadata.currentWindow) ? window.__TAURI_INTERNALS__.metadata.currentWindow.label : null,
      ready: document.readyState,
      app: !!document.getElementById('app'),
      ticks: window.__donoteTicks.n,
      uptime: Math.round(performance.now()),
      visibility: document.visibilityState,
      focus: document.hasFocus(),
      push: 'PushManager' in window,
      badge: 'setAppBadge' in navigator,
      sw: 'serviceWorker' in navigator,
      ua: navigator.userAgent,
      notifyOn: localStorage.getItem('donote.desktop.notify'),
      told: (function () {
        for (var i = 0; i < localStorage.length; i++) {
          var k = localStorage.key(i);
          if (k && k.indexOf('donote.desktop.told.') === 0) return localStorage.getItem(k);
        }
        return null;
      })()
    };
  } catch (e) {
    return { error: String(e) };
  }
})()"#;

/// 페이지에서 앱 명령을 부르고 답을 window.__donoteIpc 에 남긴다. 답은 따로 읽는다.
/// 명령이 ipc 주소(윈도우는 http://ipc.localhost, 리눅스는 ipc://localhost)로 갔는지 보려고 fetch 를 세고, 세지 않았거나 실패했으면 postMessage 로 간 것이다.
const IPC_CALL: &str = r#"(function () {
  window.__donoteIpc = null;
  try {
    if (!window.__donoteFetch) {
      var count = { n: 0, failed: null };
      var real = window.fetch;
      window.fetch = function (input) {
        var url = typeof input === 'string' ? input : (input && input.url) || '';
        var p = real.apply(this, arguments);
        url = String(url);
        if (url.indexOf('ipc.localhost') !== -1 || url.indexOf('ipc://localhost') === 0) {
          count.n++;
          p.catch(function (e) { count.failed = String(e); });
        }
        return p;
      };
      window.__donoteFetch = count;
      window.__donoteRealFetch = real;
    }
    var before = window.__donoteFetch.n;
    var path = function () {
      return window.__donoteFetch.n > before && !window.__donoteFetch.failed ? 'ipc' : 'postMessage';
    };
    window.__TAURI_INTERNALS__.invoke('desktop_front').then(
      function (v) { window.__donoteIpc = { ok: v, path: path() }; },
      function (e) { window.__donoteIpc = { error: String(e), path: path() }; });
  } catch (e) {
    window.__donoteIpc = { error: String(e) };
  }
  return true;
})()"#;
const IPC_READ: &str = "window.__donoteIpc";
/// 페이지의 CSP 가 ipc 주소 연결을 막는지 직접 본다. 답은 window.__donoteCsp 로 따로 읽는다.
/// 명령을 돌리지 않는 GET 을 preflight 없이 보내므로 응답이 오기만 하면 CSP 를 지난 것이다.
const CSP_CALL: &str = r#"(function () {
  window.__donoteCsp = null;
  var seen = [];
  var listen = function (e) {
    if (String(e.blockedURI).indexOf('ipc') !== -1) seen.push(e.violatedDirective || e.effectiveDirective);
  };
  document.addEventListener('securitypolicyviolation', listen);
  try {
    (window.__donoteRealFetch || window.fetch)(IPC_URL + 'desktop_front', { mode: 'no-cors' }).then(
      function () { window.__donoteCsp = { ok: true, seen: seen }; },
      function (e) { window.__donoteCsp = { ok: false, error: String(e), seen: seen }; });
  } catch (e) {
    window.__donoteCsp = { ok: false, error: String(e), seen: seen };
  }
  return true;
})()"#;
/// 페이지가 명령을 보내는 주소.
#[cfg(windows)]
const IPC_URL: &str = "http://ipc.localhost/";
#[cfg(not(windows))]
const IPC_URL: &str = "ipc://localhost/";
const CSP_READ: &str = "window.__donoteCsp";
/// 다른 사이트에서 명령이 거부되는지 볼 때 여는 주소.
const OTHER_SITE: &str = "https://example.com/";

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

/// 시작 인자 `--autotest-save=<주소>` 로 그 주소를 받기로 받아 본다. 받은 자리는 기록에 남는다.
pub fn save_later(app: AppHandle, url: String) {
    thread::spawn(move || {
        thread::sleep(HIDDEN_START_WAIT);
        let Some(main) = app.get_webview_window("main") else {
            return;
        };
        let Ok(href) = serde_json::to_string(&url) else {
            return;
        };
        note(format!("받기 시험 {url}"));
        let _ = main.eval(format!(
            "(function (h) {{ var a = document.createElement('a'); a.href = h; a.download = ''; document.body.appendChild(a); a.click(); a.remove(); }})({href})"
        ));
    });
}

/// 시작 인자 `--autotest-script=<파일>` 로 그 스크립트를 주 창에서 돌리고 답을 기록에 남긴다.
pub fn script_later(app: AppHandle, path: String) {
    thread::spawn(move || {
        thread::sleep(HIDDEN_START_WAIT);
        let (Some(main), Ok(script)) = (
            app.get_webview_window("main"),
            std::fs::read_to_string(&path),
        ) else {
            note(format!("시험 스크립트를 돌리지 못함 {path}"));
            return;
        };
        note(format!("시험 스크립트 {path}: {}", eval(&main, &script)));
    });
}

/// 시작 인자로 부른 자동 시험. 페이지가 읽힐 때를 기다렸다가 돌린다.
pub fn start_later(app: AppHandle) {
    thread::spawn(move || {
        thread::sleep(HIDDEN_START_WAIT);
        start(app, false);
    });
}

/// `lock` 이면 중간에 화면을 잠그고 풀기를 기다리는 과정까지 한다.
pub fn start(app: AppHandle, lock: bool) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    thread::spawn(move || {
        let started = Instant::now();
        while HIDDEN_PENDING.load(Ordering::SeqCst) && started.elapsed() < Duration::from_secs(90) {
            thread::sleep(Duration::from_millis(500));
        }
        let report = match app.get_webview_window("main") {
            Some(main) => run(&app, &main, lock),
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

/// 트레이 '알림 시험'. 앞에 있는지와 상관없이 띄우고, 누르면 첫 화면으로 간다.
pub fn toast(app: &AppHandle) {
    let handle = app.clone();
    let shown = platform::toast(
        &app.config().identifier,
        &format!("{} 시험", crate::APP_NAME),
        &format!(
            "알림 시험으로 띄운 알림이에요. 누르면 {}가 열려요.",
            crate::APP_NAME
        ),
        move || {
            note("알림 시험 누름".to_string());
            crate::show_main(&handle);
            platform::bring_front(&handle);
        },
    );
    note(format!("알림 시험 띄움: {shown:?}"));
}

#[derive(Clone)]
struct Row {
    state: &'static str,
    page: Value,
    visible: bool,
    minimized: bool,
    focused: bool,
    wts_locked: Option<bool>,
    desktop_locked: bool,
    idle_ms: u32,
    screens_off: bool,
    /// 페이지에서 부른 desktop_front 의 답.
    ipc: Value,
    /// 이 상태에서 알림을 띄웠는지. 앞이면 띄우지 않아야 한다.
    notified: bool,
}

impl Row {
    fn front(&self) -> bool {
        crate::notify::is_front(
            self.visible,
            self.minimized,
            self.focused,
            self.wts_locked,
            self.idle_ms,
            self.screens_off,
        )
    }
}

fn run(app: &AppHandle, main: &WebviewWindow, lock: bool) -> String {
    let mut rows = Vec::new();

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.set_focus();
    thread::sleep(SETTLE);
    rows.push(measure(main, "앞"));
    let csp = csp_check(main);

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

    let lock_result = if lock {
        crate::show_main(app);
        thread::sleep(SETTLE);
        panel(
            main,
            "5초 뒤에 화면을 잠가요. 잠긴 뒤 다시 풀어 주세요. 결과표가 나올 때까지 아무것도 누르지 마세요.",
            false,
        );
        thread::sleep(Duration::from_secs(5));
        remove_panel(main);
        let locked = platform::lock_screen();
        thread::sleep(Duration::from_secs(4));
        rows.push(measure(main, "잠김"));
        let unlocked = wait_unlocked(Duration::from_secs(300));
        thread::sleep(SETTLE);
        crate::show_main(app);
        thread::sleep(SETTLE);
        rows.push(measure(main, "잠김 푼 뒤"));
        Some((locked, unlocked))
    } else {
        None
    };

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.minimize();
    thread::sleep(SETTLE);
    rows.push(measure(main, "최소화"));

    crate::show_main(app);
    thread::sleep(SETTLE);
    let _ = main.close();
    thread::sleep(SETTLE);
    let closed = measure(main, "X 로 숨김");
    let hidden_ticks = ticks_over(main, HIDDEN_WAIT);
    let main_alive = app.get_webview_window("main").is_some();
    rows.push(closed);

    let other_site = other_site(app);
    let app_id = app.config().identifier.clone();
    let toast = platform::toast(&app_id, "두노트 시험", "자동 시험이 띄운 알림이에요", || {});

    let checks = Checks {
        lock: lock_result,
        cover_focused,
        toast,
        main_alive,
        hidden_ticks,
        other_site,
        csp,
        autostart: crate::settings::autostart_enabled(app),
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
        screens_off: false,
        ipc: Value::Null,
        notified: false,
    }
}

fn wait_unlocked(limit: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < limit {
        if platform::session_locked() != Some(true) && !platform::input_desktop_locked() {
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
    measure_with(main, state, true)
}

/// `toast` 가 거짓이면 알림을 띄우지 않고 잰다.
fn measure_with(main: &WebviewWindow, state: &'static str, toast: bool) -> Row {
    Row {
        state,
        ipc: ipc_front(main),
        notified: toast
            && crate::notify::notify(main.app_handle(), None, "두노트 자동 시험", state),
        page: probe(main),
        visible: main.is_visible().unwrap_or(false),
        minimized: main.is_minimized().unwrap_or(false),
        focused: main.is_focused().unwrap_or(false),
        wts_locked: platform::session_locked(),
        desktop_locked: platform::input_desktop_locked(),
        idle_ms: platform::idle_ms(),
        screens_off: platform::screens_off(),
    }
}

fn ipc_front(window: &WebviewWindow) -> Value {
    if let Some(error) = eval(window, IPC_CALL).get("error") {
        return serde_json::json!({ "error": error });
    }
    thread::sleep(Duration::from_secs(1));
    eval(window, IPC_READ)
}

fn ipc_text(value: &Value) -> String {
    let path = value
        .get("path")
        .and_then(Value::as_str)
        .map(|p| format!(" ({p})"))
        .unwrap_or_default();
    match (value.get("ok"), value.get("error")) {
        (Some(Value::Bool(v)), _) => format!("{}{path}", yes(*v)),
        (_, Some(e)) => format!("거부 {}", e.as_str().unwrap_or_default()),
        _ => "답 없음".to_string(),
    }
}

/// 페이지에서 ipc 주소로 직접 연결해 CSP 에 막히는지 본다.
fn csp_check(main: &WebviewWindow) -> String {
    let script = CSP_CALL.replace("IPC_URL", &format!("'{IPC_URL}'"));
    if let Some(error) = eval(main, &script).get("error") {
        return format!("잴 수 없음 {error}");
    }
    thread::sleep(Duration::from_secs(2));
    let value = eval(main, CSP_READ);
    let blocked = value
        .get("seen")
        .and_then(Value::as_array)
        .is_some_and(|seen| !seen.is_empty());
    match (value.get("ok"), blocked) {
        (_, true) => format!("CSP 에 막힘 {value}"),
        (Some(Value::Bool(true)), false) => "통과".to_string(),
        (Some(Value::Bool(false)), false) => format!(
            "연결 실패 {}",
            value
                .get("error")
                .and_then(Value::as_str)
                .unwrap_or_default()
        ),
        _ => "답 없음".to_string(),
    }
}

/// 다른 사이트를 연 앱 창에서 명령을 부른다. 거부되어야 한다.
fn other_site(app: &AppHandle) -> String {
    let Ok(url) = OTHER_SITE.parse() else {
        return "주소 오류".to_string();
    };
    let window =
        match WebviewWindowBuilder::new(app, "main-created-autotest", WebviewUrl::External(url))
            .title("다른 사이트")
            .inner_size(600.0, 400.0)
            .focused(false)
            .build()
        {
            Ok(window) => window,
            Err(e) => return format!("창을 열지 못함 {e}"),
        };
    thread::sleep(Duration::from_secs(5));
    let href = page_field(&probe(&window), "href");
    let answer = ipc_text(&ipc_front(&window));
    let _ = window.destroy();
    format!("{answer} (주소 {href})")
}

fn probe(main: &WebviewWindow) -> Value {
    eval(main, PROBE)
}

fn eval(main: &WebviewWindow, script: &str) -> Value {
    let (tx, rx) = mpsc::channel();
    if let Err(e) = main.eval_with_callback(script, move |result| {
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
    /// 화면을 잠갔는지와 다시 풀린 것을 확인했는지. 잠그지 않았으면 None.
    lock: Option<(bool, bool)>,
    cover_focused: Option<bool>,
    toast: Result<(), String>,
    main_alive: bool,
    hidden_ticks: Option<u64>,
    other_site: String,
    csp: String,
    autostart: Result<bool, String>,
}

fn ticks_text(ticks: Option<u64>) -> String {
    match ticks {
        Some(n) => format!("{}초에 {n}번", HIDDEN_WAIT.as_secs()),
        None => "잴 수 없음".to_string(),
    }
}

#[derive(Clone)]
struct HiddenStart {
    row: Row,
    ticks: Option<u64>,
    /// 측정이 끝날 때까지 창이 숨어 있었는지. 아니면 숨은 동안의 값이 아니다.
    stayed_hidden: bool,
}

/// 로그인 시 실행으로 숨은 채 시작했으면 페이지가 읽힌 뒤 한 번 재어 둔다.
pub fn measure_hidden_start(app: AppHandle) {
    HIDDEN_PENDING.store(true, Ordering::SeqCst);
    thread::spawn(move || {
        thread::sleep(HIDDEN_START_WAIT);
        if let Some(main) = app.get_webview_window("main") {
            // 켤 때 오는 묶음 알림과 헷갈리지 않게 시험 알림은 띄우지 않는다.
            let row = measure_with(&main, "로그인 시 실행으로 숨은 채 시작", false);
            let ticks = ticks_over(&main, HIDDEN_WAIT);
            let stayed_hidden = !row.visible && !main.is_visible().unwrap_or(true);
            let start = HiddenStart {
                row,
                ticks,
                stayed_hidden,
            };
            note(format!(
                "숨은 채 시작 측정 끝, 창이 계속 숨어 있었음 {}",
                yes(stayed_hidden)
            ));
            save_hidden_start(&app, &start);
            if let Ok(mut slot) = HIDDEN_START.lock() {
                *slot = Some(start);
            }
        }
        HIDDEN_PENDING.store(false, Ordering::SeqCst);
    });
}

/// 앱을 끈 뒤에도 볼 수 있게 숨은 시작 측정을 파일로 남긴다.
fn save_hidden_start(app: &AppHandle, start: &HiddenStart) {
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let text = format!("{}\n{}\n", platform::local_time(), hidden_start_text(start));
        let _ = std::fs::write(dir.join("hidden-start.txt"), text);
    }
}

fn hidden_start_text(start: &HiddenStart) -> String {
    format!(
        "숨은 채 시작: 주소 {}, 앱 화면 {}, 숨은 동안 1초 타이머 {}, 측정 끝까지 창이 숨어 있었음 {}",
        page_field(&start.row.page, "href"),
        page_field(&start.row.page, "app"),
        ticks_text(start.ticks),
        yes(start.stayed_hidden)
    )
}

/// 시계가 크게 건너뛰면 절전이나 멈춤에서 깨어난 것으로 보고 남긴다.
pub fn watch_clock() {
    thread::spawn(|| {
        let mut last = SystemTime::now();
        loop {
            thread::sleep(CLOCK_EVERY);
            let now = SystemTime::now();
            if let Ok(gap) = now.duration_since(last) {
                if gap > CLOCK_JUMP {
                    note(format!(
                        "절전이나 멈춤에서 깨어남, 시계가 {}분 건너뜀",
                        gap.as_secs() / 60
                    ));
                }
            }
            last = now;
        }
    });
}

/// 기록 파일을 정하고 페이지의 끌어 놓기와 붙여 넣기 기록을 주기적으로 가져온다.
pub fn watch_page(app: AppHandle) {
    if let Ok(dir) = app.path().app_local_data_dir() {
        let _ = std::fs::create_dir_all(&dir);
        let _ = LOG.set(dir.join("notes.txt"));
    }
    thread::spawn(move || loop {
        thread::sleep(PAGE_EVERY);
        let Some(main) = app.get_webview_window("main") else {
            continue;
        };
        if let Value::Array(lines) = eval(
            &main,
            "window.__donoteCapture ? window.__donoteCapture.splice(0) : []",
        ) {
            for line in lines {
                if let Value::String(line) = line {
                    note(format!("페이지 {line}"));
                }
            }
        }
    });
}

/// 링크와 받기 처리에서 일어난 일을 시각과 함께 남긴다.
pub fn note(line: String) {
    let line = format!("{} {line}", platform::local_time());
    if let Some(path) = LOG.get() {
        use std::io::Write as _;
        if let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
        {
            let _ = writeln!(file, "{line}");
        }
    }
    if let Ok(mut links) = LINKS.lock() {
        links.push(line);
        let extra = links.len().saturating_sub(LINKS_KEEP);
        links.drain(..extra);
    }
}

/// 기다리는 동안 페이지의 1초 타이머가 몇 번 돌았는지.
fn ticks_over(main: &WebviewWindow, wait: Duration) -> Option<u64> {
    let before = probe(main).get("ticks")?.as_u64()?;
    thread::sleep(wait);
    let after = probe(main).get("ticks")?.as_u64()?;
    Some(after.saturating_sub(before))
}

fn report(app: &AppHandle, rows: &[Row], app_id: &str, checks: &Checks) -> String {
    let mut out = String::new();
    let first = rows.first().map(|r| &r.page);
    out.push_str("두노트 데스크톱 자동 시험\n");
    out.push_str(&format!("버전: {}\n", app.package_info().version));
    out.push_str(&format!("잰 시각: {}\n", platform::local_time()));
    out.push_str(&format!(
        "로그인 시 실행 등록: {}\n",
        match &checks.autostart {
            Ok(v) => yes(*v).to_string(),
            Err(e) => format!("모름 {e}"),
        }
    ));
    if let Some(page) = first {
        out.push_str(&format!(
            "이 기기에서 알림 받기: {}\n",
            match page.get("notifyOn").and_then(Value::as_str) {
                Some("false") => "끔",
                Some(_) => "켬",
                None => "켬(기본)",
            }
        ));
        out.push_str(&format!(
            "켤 때 묶음 알림의 기준 번호: {}\n",
            match page.get("told").and_then(Value::as_str) {
                Some(n) => n.to_string(),
                None => "없음(이번에 처음 켠 것이라 묶음 알림 없음)".to_string(),
            }
        ));
    }
    out.push_str(&format!("CSP 에서 {IPC_URL} 연결: {}\n", checks.csp));
    out.push_str(&format!("앱 ID: {app_id}\n"));
    out.push_str(&format!("입력 뒤 시간 재기: {}\n", platform::idle_source()));
    if let Some(page) = first {
        out.push_str(&format!("PushManager: {}\n", page_field(page, "push")));
        out.push_str(&format!("setAppBadge: {}\n", page_field(page, "badge")));
        out.push_str(&format!("serviceWorker: {}\n", page_field(page, "sw")));
        out.push_str(&format!("UA: {}\n", page_field(page, "ua")));
        out.push_str(&format!(
            "페이지가 본 창 이름: {}\n",
            page_field(page, "label")
        ));
    }
    match checks.lock {
        Some((locked, unlocked)) => out.push_str(&format!(
            "화면 잠그기: {}, 다시 풀림 확인: {}\n",
            yes(locked),
            yes(unlocked)
        )),
        None => out.push_str("화면 잠그기: 하지 않음\n"),
    }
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
    out.push_str(&format!(
        "X 뒤에 주 창이 남음: {}\n",
        yes(checks.main_alive)
    ));
    out.push_str(&format!(
        "X 로 숨은 동안 1초 타이머: {}\n",
        ticks_text(checks.hidden_ticks)
    ));
    let hidden_start = HIDDEN_START.lock().ok().and_then(|slot| slot.clone());
    match &hidden_start {
        Some(start) => {
            out.push_str(&hidden_start_text(start));
            out.push('\n');
        }
        None => out.push_str("숨은 채 시작: 이번 실행은 측정 없음\n"),
    }
    out.push_str(&format!(
        "다른 사이트에서 desktop_front 부르기: {}\n",
        checks.other_site
    ));
    out.push_str("새 창, 받기, 알림 기록:\n");
    match LINKS.lock() {
        Ok(links) if !links.is_empty() => {
            for line in links.iter() {
                out.push_str(&format!("  {line}\n"));
            }
        }
        _ => out.push_str("  없음\n"),
    }
    out.push('\n');
    out.push_str(
        "| 상태 | 읽힘 | 앱 화면 | 페이지 ms | visibilityState | hasFocus | 보임 | 최소화 | 초점 | 잠김(세션) | 잠김(입력 데스크톱) | 입력 뒤 ms | 화면 모두 꺼짐 | desktop_front | 페이지에서 부른 desktop_front | 알림 띄움 |\n",
    );
    out.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for row in rows
        .iter()
        .chain(hidden_start.as_ref().map(|start| &start.row))
    {
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            row.state,
            page_field(&row.page, "ready"),
            page_field(&row.page, "app"),
            page_field(&row.page, "uptime"),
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
            yes(row.screens_off),
            yes(row.front()),
            ipc_text(&row.ipc),
            yes(row.notified),
        ));
    }
    out
}
