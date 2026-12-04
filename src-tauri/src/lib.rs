pub mod models;
pub mod now_playing;
pub mod power;
pub mod services;
pub mod settings;
pub mod tray;
pub mod windows_mgr;

use models::{
    AlbumSummary, AlbumTrack, LumaSettings, LyricsResult, MotionPayload, NowPlaying, Palette,
    QualityMode, SearchResults, SourceKind, SystemStatus,
};
use now_playing::{ControlCommand, NowPlayingState};
use rand::Rng;
use services::artwork::ArtworkCache;
use services::itunes::ItunesClient;
use services::lyrics::LyricsService;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub struct AppState {
    pub settings: Mutex<LumaSettings>,
    pub now_playing: Arc<NowPlayingState>,
    pub itunes: ItunesClient,
    pub artwork: ArtworkCache,
    pub lyrics: LyricsService,
    pub last_motion: Mutex<Option<MotionPayload>>,
}

fn generate_token() -> String {
    let mut rng = rand::thread_rng();
    (0..32)
        .map(|_| format!("{:x}", rng.gen_range(0..16)))
        .collect()
}

#[tauri::command]
fn get_now_playing(state: State<'_, AppState>) -> Option<NowPlaying> {
    state.now_playing.current_snapshot()
}

#[tauri::command]
fn get_settings(state: State<'_, AppState>) -> LumaSettings {
    state.settings.lock().unwrap().clone()
}

#[tauri::command]
fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    new_settings: LumaSettings,
) -> Result<LumaSettings, String> {
    let autostart = app.autolaunch();
    if new_settings.launch_at_login {
        let _ = autostart.enable();
    } else {
        let _ = autostart.disable();
    }

    state
        .now_playing
        .select_source(&app, new_settings.active_source, new_settings.auto_switch_source);

    if !new_settings.enable_wallpaper {
        windows_mgr::sync_wallpaper_window(&app, false, None);
    }

    settings::save_settings(&app, &new_settings)?;
    *state.settings.lock().unwrap() = new_settings.clone();
    let _ = app.emit("luma://settings-updated", &new_settings);
    Ok(new_settings)
}

#[tauri::command]
fn select_source(
    app: AppHandle,
    state: State<'_, AppState>,
    source: Option<SourceKind>,
    auto: bool,
) -> Result<(), String> {
    {
        let mut s = state.settings.lock().unwrap();
        s.active_source = source;
        s.auto_switch_source = auto;
        settings::save_settings(&app, &s)?;
    }
    state.now_playing.select_source(&app, source, auto);
    Ok(())
}

#[tauri::command]
fn control_playback(
    state: State<'_, AppState>,
    action: String,
    value: Option<f64>,
) -> Result<(), String> {
    let cmd = match action.as_str() {
        "playPause" => ControlCommand::PlayPause,
        "next" => ControlCommand::Next,
        "previous" => ControlCommand::Previous,
        "seek" => ControlCommand::Seek(value.unwrap_or(0.0).max(0.0) as u64),
        "volume" => ControlCommand::SetVolume(value.unwrap_or(1.0).clamp(0.0, 1.0) as f32),
        _ => return Err("Unknown action".to_string()),
    };
    now_playing::send_control(&state.now_playing, cmd)
}

#[tauri::command]
async fn get_artist_albums(
    state: State<'_, AppState>,
    artist: String,
) -> Result<Vec<AlbumSummary>, String> {
    state.itunes.cancel_inflight_albums();
    state.itunes.fetch_artist_albums(&artist).await
}

#[tauri::command]
async fn get_album_tracks(
    state: State<'_, AppState>,
    collection_id: u64,
) -> Result<Vec<AlbumTrack>, String> {
    state.itunes.fetch_album_tracks(collection_id).await
}

#[tauri::command]
async fn search_music(state: State<'_, AppState>, query: String) -> Result<SearchResults, String> {
    state.itunes.cancel_inflight_search();
    state.itunes.search(&query).await
}

#[tauri::command]
fn play_in_source(
    state: State<'_, AppState>,
    source: Option<SourceKind>,
    track_name: String,
    artist_name: String,
    album_name: String,
) -> Result<String, String> {
    let active = source
        .or_else(|| {
            state
                .now_playing
                .current_snapshot()
                .map(|c| c.source)
        })
        .or_else(|| state.settings.lock().unwrap().active_source)
        .unwrap_or(SourceKind::Spotify);

    now_playing::dispatch_play_in_source(
        &state.now_playing,
        active,
        &track_name,
        &artist_name,
        &album_name,
    )
}

#[tauri::command]
async fn get_lyrics(
    state: State<'_, AppState>,
    track_key: String,
    title: String,
    artist: String,
    album: String,
    duration_ms: u64,
) -> Result<LyricsResult, String> {
    state
        .lyrics
        .get_lyrics(&track_key, &title, &artist, &album, duration_ms)
        .await
}

#[tauri::command]
fn set_lyrics_offset(
    state: State<'_, AppState>,
    track_key: String,
    offset_ms: i64,
) -> Result<(), String> {
    state.lyrics.set_offset(&track_key, offset_ms)
}

#[tauri::command]
async fn get_artwork_and_palette(
    state: State<'_, AppState>,
    url: String,
) -> Result<(String, Palette), String> {
    state.artwork.get_or_fetch_webp_and_palette(&url).await
}

#[tauri::command]
fn set_click_through(app: AppHandle, ignore: bool) {
    windows_mgr::set_main_click_through(&app, ignore);
}

#[tauri::command]
fn open_search_window(app: AppHandle) -> Result<(), String> {
    windows_mgr::open_search_window(&app)
}

#[tauri::command]
fn close_search_window(app: AppHandle) {
    windows_mgr::close_search_window(&app);
}

#[tauri::command]
fn open_settings_window(app: AppHandle) -> Result<(), String> {
    windows_mgr::open_settings_window(&app)
}

#[tauri::command]
fn close_settings_window(app: AppHandle) {
    windows_mgr::close_settings_window(&app);
}

#[tauri::command]
fn sync_wallpaper(
    app: AppHandle,
    state: State<'_, AppState>,
    active: bool,
    np: Option<NowPlaying>,
    palette: Option<Palette>,
) {
    let settings = state.settings.lock().unwrap().clone();
    if !active || !settings.enable_wallpaper {
        *state.last_motion.lock().unwrap() = None;
        windows_mgr::sync_wallpaper_window(&app, false, None);
        return;
    }

    let payload = np.map(|track| {
        services::motion::resolve_motion(&track, &settings, &palette.unwrap_or_default())
    });
    *state.last_motion.lock().unwrap() = payload.clone();
    windows_mgr::sync_wallpaper_window(&app, true, payload);
}

#[tauri::command]
fn get_last_motion(state: State<'_, AppState>) -> Option<MotionPayload> {
    state.last_motion.lock().unwrap().clone()
}

#[tauri::command]
fn clear_all_cache(app: AppHandle, state: State<'_, AppState>) -> Result<u64, String> {
    state.artwork.clear_memory();
    let _ = state.lyrics.clear_cache();
    let cache_root = settings::app_data_dir(&app).join("cache");
    settings::clear_cache_dir(&cache_root)
}

#[tauri::command]
fn get_system_status(state: State<'_, AppState>) -> SystemStatus {
    let on_battery = power::is_on_battery();
    let fullscreen_active = power::is_fullscreen_app_active();
    let qm = state.settings.lock().unwrap().quality_mode;
    let eco_active = match qm {
        QualityMode::Eco => true,
        QualityMode::High => false,
        QualityMode::Auto => on_battery,
    };

    SystemStatus {
        on_battery,
        fullscreen_active,
        eco_active,
        ws_port: *state.now_playing.ws_port.lock().unwrap(),
        ws_token: state.now_playing.ws_token.clone(),
        extension_connected: state.now_playing.extension_connected.load(Ordering::Relaxed),
    }
}

#[tauri::command]
async fn check_updates(app: AppHandle) -> Result<Option<(String, String)>, String> {
    let version = app.package_info().version.to_string();
    settings::check_latest_release(&version).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let handle = app.handle().clone();
            let loaded_settings = settings::load_settings(&handle);
            let data_dir = settings::app_data_dir(&handle);

            let token = generate_token();
            let np_state = NowPlayingState::new(token);
            np_state.auto_switch.store(loaded_settings.auto_switch_source, Ordering::Relaxed);
            *np_state.pinned_source.lock().unwrap() = loaded_settings.active_source;

            let lyrics = LyricsService::new(data_dir.join("luma.db"))
                .expect("failed to open sqlite lyrics cache");

            let app_state = AppState {
                settings: Mutex::new(loaded_settings.clone()),
                now_playing: np_state.clone(),
                itunes: ItunesClient::new(data_dir.join("cache").join("itunes")),
                artwork: ArtworkCache::new(data_dir.join("cache").join("artwork")),
                lyrics,
                last_motion: Mutex::new(None),
            };
            app.manage(app_state);

            windows_mgr::configure_main_window(&handle);
            let _ = tray::setup_tray(&handle, &loaded_settings);
            now_playing::start_now_playing_engine(handle.clone(), np_state);

            // Global hotkeys
            let search_sc = loaded_settings.search_hotkey.clone();
            let toggle_sc = loaded_settings.toggle_player_hotkey.clone();
            let h1 = handle.clone();
            let _ = handle.global_shortcut().on_shortcut(search_sc.as_str(), move |_app, _sc, ev| {
                if ev.state == ShortcutState::Pressed {
                    let _ = windows_mgr::open_search_window(&h1);
                }
            });
            let h2 = handle.clone();
            let _ = handle.global_shortcut().on_shortcut(toggle_sc.as_str(), move |_app, _sc, ev| {
                if ev.state == ShortcutState::Pressed {
                    let _ = h2.emit("luma://toggle-player-visibility", ());
                }
            });

            // Lightweight fullscreen/power monitor (only emits on state change, 2s interval)
            let h_pow = handle.clone();
            std::thread::spawn(move || {
                let mut last_fs = false;
                let mut last_bat = false;
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let fs = power::is_fullscreen_app_active();
                    let bat = power::is_on_battery();
                    if fs != last_fs || bat != last_bat {
                        last_fs = fs;
                        last_bat = bat;
                        let _ = h_pow.emit(
                            "luma://power-state",
                            serde_json::json!({ "fullscreen": fs, "onBattery": bat }),
                        );
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_now_playing,
            get_settings,
            update_settings,
            select_source,
            control_playback,
            get_artist_albums,
            get_album_tracks,
            search_music,
            play_in_source,
            get_lyrics,
            set_lyrics_offset,
            get_artwork_and_palette,
            set_click_through,
            open_search_window,
            close_search_window,
            open_settings_window,
            close_settings_window,
            sync_wallpaper,
            get_last_motion,
            clear_all_cache,
            get_system_status,
            check_updates,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Luma");
}
