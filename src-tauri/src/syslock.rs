//! The app locks when Windows does (author, 2026-12-04, review finding 1): when the computer goes
//! to sleep or standby, when it wakes, and when Windows is locked (Windows key + L) or the user is
//! switched away. Windows sends these as messages to the main window, so nothing polls: the app
//! only listens, at no cost while idle.
//!
//! How: the main window's message handler gets a small addition (a "subclass") that watches for
//! two messages, then calls `commands::lock_from_system`, the same lock as the Lock button.

#[cfg(windows)]
pub fn watch(app: &tauri::AppHandle) {
    use tauri::Manager;
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::System::Power::RegisterSuspendResumeNotification;
    use windows::Win32::System::RemoteDesktop::{WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION};
    use windows::Win32::UI::Shell::SetWindowSubclass;
    use windows::Win32::UI::WindowsAndMessaging::DEVICE_NOTIFY_WINDOW_HANDLE;

    let Some(w) = app.get_webview_window("main") else { return };
    let Ok(h) = w.hwnd() else { return };
    let hwnd = HWND(h.0 as _);
    // The handle lives as long as the app: one small allocation, handed to Windows.
    let data = Box::into_raw(Box::new(app.clone())) as usize;
    // SAFETY: hwnd is the main window, alive for the whole run; `data` is a leaked AppHandle the
    // subclass procedure only reads. Each call is checked; a failure only means that signal is missed.
    unsafe {
        if !SetWindowSubclass(hwnd, Some(proc), SUBCLASS_ID, data).as_bool() {
            eprintln!("Lock on sleep: could not watch the main window");
            return;
        }
        if let Err(e) = WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION) {
            eprintln!("Lock with Windows: {e}");
        }
        // Modern standby laptops tell only windows that ask.
        if let Err(e) = RegisterSuspendResumeNotification(HANDLE(hwnd.0), DEVICE_NOTIFY_WINDOW_HANDLE) {
            eprintln!("Lock on sleep: {e}");
        }
    }
}

#[cfg(not(windows))]
pub fn watch(_app: &tauri::AppHandle) {}

#[cfg(windows)]
const SUBCLASS_ID: usize = 0x4144_4a56; // "ADJV"

#[cfg(windows)]
unsafe extern "system" fn proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
    _id: usize,
    data: usize,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::UI::Shell::DefSubclassProc;
    use windows::Win32::UI::WindowsAndMessaging::{WM_POWERBROADCAST, WM_WTSSESSION_CHANGE};
    let lock = match msg {
        WM_POWERBROADCAST => is_sleep(wparam.0 as u32),
        WM_WTSSESSION_CHANGE => is_away(wparam.0 as u32),
        _ => false,
    };
    if lock {
        // SAFETY: `data` is the AppHandle leaked in `watch`, never freed.
        let app = unsafe { &*(data as *const tauri::AppHandle) };
        crate::commands::lock_from_system(app);
    }
    // SAFETY: passes the message on to the window's own handler, as every subclass must.
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

/// Power messages that mean sleep or standby, or waking from it (wake is the backstop when the
/// sleep message came too late to act on).
pub fn is_sleep(event: u32) -> bool {
    const PBT_APMSUSPEND: u32 = 0x4;
    const PBT_APMRESUMESUSPEND: u32 = 0x7;
    const PBT_APMRESUMEAUTOMATIC: u32 = 0x12;
    matches!(event, PBT_APMSUSPEND | PBT_APMRESUMESUSPEND | PBT_APMRESUMEAUTOMATIC)
}

/// Session messages that mean the person stepped away: Windows locked, or switched to another user.
pub fn is_away(event: u32) -> bool {
    const WTS_CONSOLE_DISCONNECT: u32 = 0x2;
    const WTS_REMOTE_DISCONNECT: u32 = 0x4;
    const WTS_SESSION_LOCK: u32 = 0x7;
    matches!(event, WTS_CONSOLE_DISCONNECT | WTS_REMOTE_DISCONNECT | WTS_SESSION_LOCK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sleep_wake_and_windows_lock_lock_the_app() {
        assert!(is_sleep(0x4), "going to sleep");
        assert!(is_sleep(0x7) && is_sleep(0x12), "waking up");
        assert!(!is_sleep(0xA), "battery change is not sleep");
        assert!(is_away(0x7), "Windows key + L");
        assert!(is_away(0x2), "switch user");
        assert!(!is_away(0x8), "unlocking Windows does not unlock the app");
    }
}
