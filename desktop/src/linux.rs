//! 리눅스에서만 쓰는 호출. windows.rs 와 같은 이름의 함수를 둔다.

/// 이 세션의 화면이 잠겼는지. 잠금 화면 도구를 쓰지 않아 알 수 없다.
pub fn session_locked() -> Option<bool> {
    None
}

#[cfg(feature = "autotest")]
pub fn input_desktop_locked() -> bool {
    false
}

/// 마지막 키보드나 마우스 입력에서 지난 밀리초. 잴 수 없으면 0.
pub fn idle_ms() -> u32 {
    0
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

/// 알림을 띄운다. 누르면 `activated` 를 부른다.
pub fn toast(
    _app_id: &str,
    _title: &str,
    _body: &str,
    _activated: impl Fn() + Send + 'static,
) -> Result<(), String> {
    Err("아직 알림을 띄우지 않아요".into())
}
