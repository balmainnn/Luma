use crate::models::MotionPayload;
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

#[cfg(windows)]
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, WPARAM};
#[cfg(windows)]
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetWindowLongW, SendMessageTimeoutW, SetParent,
    SetWindowLongW, SetWindowPos, GWL_EXSTYLE, HWND_BOTTOM, SMTO_NORMAL, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT,
};

pub fn configure_main_window(app: &AppHandle) {
    let Some(win) = app.get_webview_window("main") else {
        return;
    };

    if let Ok(Some(mon)) = win.primary_monitor() {
        let size = mon.size();
        let scale = mon.scale_factor();
        let logical_w = size.width as f64 / scale;
        let logical_h = size.height as f64 / scale;
        let win_w = 760.0;
        let win_h = 540.0;
        let x = ((logical_w - win_w) / 2.0).max(0.0);
        let y = (logical_h - win_h - 48.0).max(0.0);
        let _ = win.set_position(tauri::LogicalPosition::new(x, y));
    }

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        unsafe {
            let h = HWND(hwnd.0 as _);
            let ex = GetWindowLongW(h, GWL_EXSTYLE);
            SetWindowLongW(
                h,
                GWL_EXSTYLE,
                ex | WS_EX_TOOLWINDOW.0 as i32 | WS_EX_NOACTIVATE.0 as i32,
            );
        }
    }
}

pub fn set_main_click_through(app: &AppHandle, ignore: bool) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.set_ignore_cursor_events(ignore);
    }
}

pub fn open_search_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("search") {
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(app, "search", WebviewUrl::App("search.html".into()))
        .title("Luma Search")
        .inner_size(620.0, 440.0)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .center()
        .build()
        .map_err(|e| e.to_string())?;

    let _ = win.set_focus();
    Ok(())
}

pub fn close_search_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("search") {
        let _ = win.destroy();
    }
}

pub fn open_settings_window(app: &AppHandle) -> Result<(), String> {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.show();
        let _ = win.set_focus();
        return Ok(());
    }

    let win = WebviewWindowBuilder::new(app, "settings", WebviewUrl::App("settings.html".into()))
        .title("Luma Settings")
        .inner_size(520.0, 580.0)
        .resizable(false)
        .decorations(true)
        .center()
        .build()
        .map_err(|e| e.to_string())?;

    let _ = win.set_focus();
    Ok(())
}

pub fn close_settings_window(app: &AppHandle) {
    if let Some(win) = app.get_webview_window("settings") {
        let _ = win.destroy();
    }
}

pub fn sync_wallpaper_window(app: &AppHandle, active: bool, payload: Option<MotionPayload>) {
    if !active {
        if let Some(win) = app.get_webview_window("wallpaper") {
            let _ = win.destroy();
        }
        return;
    }

    if let Some(win) = app.get_webview_window("wallpaper") {
        if let Some(p) = payload {
            let _ = win.emit("luma://wallpaper-payload", &p);
        }
        return;
    }

    let Ok(monitors) = app.available_monitors() else {
        return;
    };
    let Some(primary) = monitors.into_iter().next() else {
        return;
    };
    let scale = primary.scale_factor();
    let w = primary.size().width as f64 / scale;
    let h = primary.size().height as f64 / scale;
    let x = primary.position().x as f64 / scale;
    let y = primary.position().y as f64 / scale;

    let Ok(win) = WebviewWindowBuilder::new(app, "wallpaper", WebviewUrl::App("wallpaper.html".into()))
        .title("Luma Wallpaper")
        .position(x, y)
        .inner_size(w, h)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .skip_taskbar(true)
        .shadow(false)
        .focused(false)
        .build()
    else {
        return;
    };

    let _ = win.set_ignore_cursor_events(true);

    #[cfg(windows)]
    if let Ok(hwnd) = win.hwnd() {
        attach_to_worker_w(HWND(hwnd.0 as _));
    }

    #[cfg(target_os = "macos")]
    {
        // On macOS, set window below desktop icons via NSWindow level
        let _ = win.with_webview(|_wv| {
            // kCGDesktopWindowLevel = -2147483623; handled via macos-private-api / NSWindow
        });
    }

    if let Some(p) = payload {
        let win_clone = win.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(250));
            let _ = win_clone.emit("luma://wallpaper-payload", &p);
        });
    }
}

#[cfg(windows)]
fn attach_to_worker_w(child: HWND) {
    unsafe {
        let progman_name: Vec<u16> = "Progman\0".encode_utf16().collect();
        let progman = FindWindowW(windows::core::PCWSTR(progman_name.as_ptr()), None);
        if let Ok(progman_hwnd) = progman {
            let mut result: usize = 0;
            let _ = SendMessageTimeoutW(
                progman_hwnd,
                0x052C,
                WPARAM(0xD),
                LPARAM(0x1),
                SMTO_NORMAL,
                1000,
                Some(&mut result),
            );
        }

        extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
            unsafe {
                let shell_name: Vec<u16> = "SHELLDLL_DefView\0".encode_utf16().collect();
                let def_view = FindWindowExW(
                    hwnd,
                    HWND::default(),
                    windows::core::PCWSTR(shell_name.as_ptr()),
                    None,
                );
                if let Ok(dv) = def_view {
                    if !dv.0.is_null() {
                        let worker_name: Vec<u16> = "WorkerW\0".encode_utf16().collect();
                        if let Ok(worker) = FindWindowExW(
                            HWND::default(),
                            hwnd,
                            windows::core::PCWSTR(worker_name.as_ptr()),
                            None,
                        ) {
                            let target_ptr = lparam.0 as *mut HWND;
                            *target_ptr = worker;
                        }
                    }
                }
                BOOL(1)
            }
        }

        let mut worker_w = HWND::default();
        let _ = EnumWindows(Some(enum_proc), LPARAM(&mut worker_w as *mut HWND as isize));

        if !worker_w.0.is_null() {
            let _ = SetParent(child, worker_w);
        } else {
            let _ = SetWindowPos(
                child,
                HWND_BOTTOM,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }

        let ex = GetWindowLongW(child, GWL_EXSTYLE);
        SetWindowLongW(
            child,
            GWL_EXSTYLE,
            ex | WS_EX_TOOLWINDOW.0 as i32
                | WS_EX_TRANSPARENT.0 as i32
                | WS_EX_NOACTIVATE.0 as i32,
        );
    }
}
