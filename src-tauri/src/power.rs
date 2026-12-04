#[cfg(windows)]
pub fn is_on_battery() -> bool {
    use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            // ACLineStatus == 0 means offline (on battery)
            // SystemStatusFlag == 1 means Battery Saver is on
            return status.ACLineStatus == 0 || status.SystemStatusFlag == 1;
        }
    }
    false
}

#[cfg(target_os = "macos")]
pub fn is_on_battery() -> bool {
    // Use pmset -g batt (lightweight, called infrequently on power state checks)
    if let Ok(out) = std::process::Command::new("pmset")
        .args(["-g", "batt"])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        return s.contains("Battery Power");
    }
    false
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_on_battery() -> bool {
    false
}

#[cfg(windows)]
pub fn is_fullscreen_app_active() -> bool {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{
        GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetClassNameW, GetForegroundWindow, GetWindowRect, IsWindowVisible,
    };

    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }

        // Ignore desktop windows (Progman / WorkerW / Shell_TrayWnd)
        let mut class_buf = [0u16; 128];
        let len = GetClassNameW(hwnd, &mut class_buf);
        if len > 0 {
            let cls = String::from_utf16_lossy(&class_buf[..len as usize]);
            if cls == "Progman" || cls == "WorkerW" || cls == "Shell_TrayWnd" {
                return false;
            }
        }

        let mut win_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_err() {
            return false;
        }

        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return false;
        }

        let mon = mi.rcMonitor;
        win_rect.left <= mon.left
            && win_rect.top <= mon.top
            && win_rect.right >= mon.right
            && win_rect.bottom >= mon.bottom
    }
}

#[cfg(target_os = "macos")]
pub fn is_fullscreen_app_active() -> bool {
    // Check frontmost app's AXFullScreen attribute via lightweight osascript
    let script = r#"tell application "System Events"
        set frontApp to first application process whose frontmost is true
        if (count of windows of frontApp) > 0 then
            return value of attribute "AXFullScreen" of window 1 of frontApp
        end if
    end tell
    return false"#;
    if let Ok(out) = std::process::Command::new("osascript")
        .args(["-e", script])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return s == "true";
    }
    false
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn is_fullscreen_app_active() -> bool {
    false
}
