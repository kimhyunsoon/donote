//! 윈도우에서만 쓰는 호출. 다른 OS 를 붙일 때 같은 이름의 함수를 그 OS 모듈에 둔다.

use std::ptr::null_mut;

use windows_sys::Win32::System::RemoteDesktop::{
    WTSFreeMemory, WTSQuerySessionInformationW, WTSSessionInfoEx, WTSINFOEXW,
    WTS_CURRENT_SERVER_HANDLE, WTS_CURRENT_SESSION, WTS_SESSIONSTATE_LOCK, WTS_SESSIONSTATE_UNLOCK,
};
#[cfg(feature = "autotest")]
use windows_sys::Win32::System::Shutdown::LockWorkStation;
#[cfg(feature = "autotest")]
use windows_sys::Win32::System::StationsAndDesktops::{
    CloseDesktop, OpenInputDesktop, SwitchDesktop, DESKTOP_SWITCHDESKTOP,
};
#[cfg(feature = "autotest")]
use windows_sys::Win32::System::SystemInformation::GetLocalTime;
use windows_sys::Win32::System::SystemInformation::GetTickCount;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

/// 이 세션의 화면이 잠겼는지. 알 수 없으면 None.
pub fn session_locked() -> Option<bool> {
    let mut buffer = null_mut();
    let mut bytes = 0u32;
    // SAFETY: 성공하면 buffer 는 WTSINFOEXW 를 담은 시스템 메모리이고 WTSFreeMemory 로 돌려준다.
    unsafe {
        if WTSQuerySessionInformationW(
            WTS_CURRENT_SERVER_HANDLE,
            WTS_CURRENT_SESSION,
            WTSSessionInfoEx,
            &mut buffer,
            &mut bytes,
        ) == 0
            || buffer.is_null()
        {
            return None;
        }
        let info = &*(buffer as *const WTSINFOEXW);
        let flags = if info.Level == 1 {
            Some(info.Data.WTSInfoExLevel1.SessionFlags as u32)
        } else {
            None
        };
        WTSFreeMemory(buffer.cast());
        match flags {
            Some(WTS_SESSIONSTATE_LOCK) => Some(true),
            Some(WTS_SESSIONSTATE_UNLOCK) => Some(false),
            _ => None,
        }
    }
}

#[cfg(feature = "autotest")]
/// 입력 데스크톱으로 바꿀 수 없으면 잠금 화면이 앞에 있는 것이다.
pub fn input_desktop_locked() -> bool {
    // SAFETY: 연 핸들은 바로 닫는다.
    unsafe {
        let desktop = OpenInputDesktop(0, 0, DESKTOP_SWITCHDESKTOP);
        if desktop.is_null() {
            return true;
        }
        let switched = SwitchDesktop(desktop) != 0;
        CloseDesktop(desktop);
        !switched
    }
}

/// 마지막 키보드나 마우스 입력에서 지난 밀리초.
pub fn idle_ms() -> u32 {
    let mut info = LASTINPUTINFO {
        cbSize: size_of::<LASTINPUTINFO>() as u32,
        dwTime: 0,
    };
    // SAFETY: cbSize 를 채운 구조체를 넘긴다.
    unsafe {
        if GetLastInputInfo(&mut info) == 0 {
            return 0;
        }
        GetTickCount().wrapping_sub(info.dwTime)
    }
}

#[cfg(feature = "autotest")]
pub fn idle_source() -> String {
    "GetLastInputInfo".to_string()
}

/// 입력 시각을 그때그때 물어 따로 지켜보지 않는다.
pub fn watch_idle() {}

/// 화면이 꺼져도 입력이 없으면 자리 비움으로 걸러져 따로 보지 않는다.
pub fn screens_off() -> bool {
    false
}

/// 토스트나 트레이를 누르면 윈도우가 앱에 앞으로 올 권한을 주어 따로 할 것이 없다.
pub fn bring_front(_app: &tauri::AppHandle) {}

#[cfg(feature = "autotest")]
/// 이 PC 의 지금 시각을 `12-10 13:05:22` 꼴로.
pub fn local_time() -> String {
    // SAFETY: 돌려받을 구조체를 넘긴다.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!(
        "{:02}-{:02} {:02}:{:02}:{:02}",
        t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    )
}

#[cfg(feature = "autotest")]
pub fn lock_screen() -> bool {
    // SAFETY: 인자 없는 호출이다.
    unsafe { LockWorkStation() != 0 }
}

/// 토스트를 띄운다. 누르면 `activated` 를 부른다.
pub fn toast(
    app_id: &str,
    title: &str,
    body: &str,
    activated: impl Fn() + Send + 'static,
) -> Result<(), String> {
    tauri_winrt_notification::Toast::new(app_id)
        .title(title)
        .text1(body)
        .on_activated(move |_| {
            activated();
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

/// WebView2 는 끌어 놓거나 붙여 넣은 파일을 그대로 페이지에 넘겨 껍데기가 클립보드를 읽지 않는다.
pub fn clipboard_uris(_app: &tauri::AppHandle) -> Result<Vec<String>, String> {
    Err("이 OS 에서는 쓰지 않아요".into())
}

pub fn pasted_recently() -> bool {
    false
}
