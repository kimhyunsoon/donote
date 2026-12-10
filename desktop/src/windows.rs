//! 윈도우에서만 쓰는 호출. 다른 OS 를 붙일 때 같은 이름의 함수를 그 OS 모듈에 둔다.

use std::path::Path;
use std::process::Command;
#[cfg(feature = "autotest")]
use std::ptr::null_mut;

#[cfg(feature = "autotest")]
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
use windows_sys::Win32::System::SystemInformation::GetTickCount;
#[cfg(feature = "autotest")]
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

#[cfg(feature = "autotest")]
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

#[cfg(feature = "autotest")]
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
pub fn lock_screen() -> bool {
    // SAFETY: 인자 없는 호출이다.
    unsafe { LockWorkStation() != 0 }
}

#[cfg(feature = "autotest")]
pub fn toast(app_id: &str, title: &str, body: &str) -> Result<(), String> {
    tauri_winrt_notification::Toast::new(app_id)
        .title(title)
        .text1(body)
        .show()
        .map_err(|e| e.to_string())
}

/// 받은 파일을 탐색기에서 선택한 채로 보인다.
pub fn reveal(path: &Path) {
    use std::os::windows::process::CommandExt;
    let _ = Command::new("explorer.exe")
        .raw_arg(format!("/select,\"{}\"", path.display()))
        .spawn();
}
