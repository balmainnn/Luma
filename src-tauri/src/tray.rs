use crate::models::{LumaSettings, SourceKind};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

pub fn setup_tray(app: &AppHandle, settings: &LumaSettings) -> tauri::Result<()> {
    let show_player = MenuItem::with_id(app, "show_player", "Show / Hide Player", true, None::<&str>)?;
    let open_search = MenuItem::with_id(app, "open_search", "Search Music...", true, None::<&str>)?;
    let open_settings = MenuItem::with_id(app, "open_settings", "Settings...", true, None::<&str>)?;

    let src_auto = CheckMenuItem::with_id(
        app,
        "src_auto",
        "Auto-Detect Source",
        true,
        settings.auto_switch_source,
        None::<&str>,
    )?;
    let src_spotify = CheckMenuItem::with_id(
        app,
        "src_spotify",
        "Spotify",
        true,
        settings.active_source == Some(SourceKind::Spotify),
        None::<&str>,
    )?;
    let src_apple = CheckMenuItem::with_id(
        app,
        "src_apple",
        "Apple Music",
        true,
        settings.active_source == Some(SourceKind::AppleMusic),
        None::<&str>,
    )?;
    let src_ytm = CheckMenuItem::with_id(
        app,
        "src_ytm",
        "YouTube Music",
        true,
        settings.active_source == Some(SourceKind::YoutubeMusic),
        None::<&str>,
    )?;
    let source_menu = Submenu::with_items(
        app,
        "Music Source",
        true,
        &[&src_auto, &src_spotify, &src_apple, &src_ytm],
    )?;

    let toggle_lyrics = CheckMenuItem::with_id(
        app,
        "toggle_lyrics",
        "Synced Lyrics",
        true,
        settings.enable_lyrics,
        None::<&str>,
    )?;
    let toggle_coverflow = CheckMenuItem::with_id(
        app,
        "toggle_coverflow",
        "Cover Flow",
        true,
        settings.enable_cover_flow,
        None::<&str>,
    )?;
    let toggle_wallpaper = CheckMenuItem::with_id(
        app,
        "toggle_wallpaper",
        "Live Wallpaper",
        true,
        settings.enable_wallpaper,
        None::<&str>,
    )?;

    let clear_cache = MenuItem::with_id(app, "clear_cache", "Clear Cache", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Luma", true, None::<&str>)?;

    let menu = Menu::with_items(
        app,
        &[
            &show_player,
            &open_search,
            &PredefinedMenuItem::separator(app)?,
            &source_menu,
            &toggle_lyrics,
            &toggle_coverflow,
            &toggle_wallpaper,
            &PredefinedMenuItem::separator(app)?,
            &open_settings,
            &clear_cache,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )?;

    let icon = app
        .default_window_icon()
        .cloned()
        .expect("default icon configured");

    TrayIconBuilder::with_id("luma-tray")
        .icon(icon)
        .tooltip("Luma")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id = event.id().as_ref();
            match id {
                "show_player" => {
                    if let Some(win) = app.get_webview_window("main") {
                        let visible = win.is_visible().unwrap_or(false);
                        if visible {
                            let _ = win.hide();
                        } else {
                            let _ = win.show();
                        }
                    }
                }
                "open_search" => {
                    let _ = app.emit("luma://open-search", ());
                }
                "open_settings" => {
                    let _ = app.emit("luma://open-settings", ());
                }
                "src_auto" => {
                    let _ = app.emit("luma://tray-source", "auto");
                }
                "src_spotify" => {
                    let _ = app.emit("luma://tray-source", "spotify");
                }
                "src_apple" => {
                    let _ = app.emit("luma://tray-source", "apple-music");
                }
                "src_ytm" => {
                    let _ = app.emit("luma://tray-source", "youtube-music");
                }
                "toggle_lyrics" => {
                    let _ = app.emit("luma://tray-toggle", "lyrics");
                }
                "toggle_coverflow" => {
                    let _ = app.emit("luma://tray-toggle", "coverflow");
                }
                "toggle_wallpaper" => {
                    let _ = app.emit("luma://tray-toggle", "wallpaper");
                }
                "clear_cache" => {
                    let _ = app.emit("luma://tray-clear-cache", ());
                }
                "quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(win) = app.get_webview_window("main") {
                    let visible = win.is_visible().unwrap_or(false);
                    if visible {
                        let _ = win.hide();
                    } else {
                        let _ = win.show();
                    }
                }
            }
        })
        .build(app)?;

    Ok(())
}
