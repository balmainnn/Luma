pub mod macos_media;
pub mod windows_gsmtc;
pub mod ws;

use crate::models::{NowPlaying, SourceKind};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

#[derive(Debug, Clone)]
pub enum ControlCommand {
    PlayPause,
    Next,
    Previous,
    Seek(u64),
    SetVolume(f32),
}

pub struct NowPlayingState {
    pub by_source: Mutex<HashMap<SourceKind, NowPlaying>>,
    pub current: Mutex<Option<NowPlaying>>,
    pub pinned_source: Mutex<Option<SourceKind>>,
    pub auto_switch: AtomicBool,
    pub extension_connected: AtomicBool,
    pub ws_port: Mutex<u16>,
    pub ws_token: String,
    pub ws_tx: Mutex<Option<mpsc::UnboundedSender<String>>>,
}

impl NowPlayingState {
    pub fn new(ws_token: String) -> Arc<Self> {
        Arc::new(Self {
            by_source: Mutex::new(HashMap::new()),
            current: Mutex::new(None),
            pinned_source: Mutex::new(None),
            auto_switch: AtomicBool::new(true),
            extension_connected: AtomicBool::new(false),
            ws_port: Mutex::new(0),
            ws_token,
            ws_tx: Mutex::new(None),
        })
    }

    pub fn update_from_source(self: &Arc<Self>, app: &AppHandle, np: NowPlaying) {
        {
            let mut map = self.by_source.lock().unwrap();
            map.insert(np.source, np.clone());
        }

        let pinned = *self.pinned_source.lock().unwrap();
        let auto = self.auto_switch.load(Ordering::Relaxed);

        let should_emit = if let Some(pin) = pinned {
            if auto && np.is_playing && pin != np.source {
                *self.pinned_source.lock().unwrap() = Some(np.source);
                true
            } else {
                pin == np.source
            }
        } else {
            *self.pinned_source.lock().unwrap() = Some(np.source);
            true
        };

        if should_emit {
            *self.current.lock().unwrap() = Some(np.clone());
            let _ = app.emit("luma://now-playing", &np);
        }
    }

    pub fn select_source(self: &Arc<Self>, app: &AppHandle, source: Option<SourceKind>, auto: bool) {
        self.auto_switch.store(auto, Ordering::Relaxed);
        *self.pinned_source.lock().unwrap() = source;

        let map = self.by_source.lock().unwrap();
        let chosen = if let Some(s) = source {
            map.get(&s).cloned()
        } else {
            map.values()
                .find(|v| v.is_playing)
                .or_else(|| map.values().next())
                .cloned()
        };

        if let Some(np) = chosen {
            *self.current.lock().unwrap() = Some(np.clone());
            let _ = app.emit("luma://now-playing", &np);
        }
    }

    pub fn current_snapshot(&self) -> Option<NowPlaying> {
        self.current.lock().unwrap().clone()
    }
}

pub fn start_now_playing_engine(app: AppHandle, state: Arc<NowPlayingState>) {
    // Start localhost WebSocket server for YouTube Music WebExtension
    ws::start_ws_server(app.clone(), state.clone());

    #[cfg(windows)]
    windows_gsmtc::start_gsmtc_listener(app, state);

    #[cfg(target_os = "macos")]
    macos_media::start_macos_listener(app, state);
}

pub fn send_control(state: &Arc<NowPlayingState>, cmd: ControlCommand) -> Result<(), String> {
    let current = state.current_snapshot();
    let source = current
        .as_ref()
        .map(|c| c.source)
        .or_else(|| *state.pinned_source.lock().unwrap())
        .unwrap_or(SourceKind::Spotify);

    if source == SourceKind::YoutubeMusic && state.extension_connected.load(Ordering::Relaxed) {
        if let Some(tx) = state.ws_tx.lock().unwrap().as_ref() {
            let msg = match cmd {
                ControlCommand::PlayPause => r#"{"type":"control","action":"playPause"}"#.to_string(),
                ControlCommand::Next => r#"{"type":"control","action":"next"}"#.to_string(),
                ControlCommand::Previous => r#"{"type":"control","action":"previous"}"#.to_string(),
                ControlCommand::Seek(ms) => format!(r#"{{"type":"control","action":"seek","positionMs":{ms}}}"#),
                ControlCommand::SetVolume(v) => format!(r#"{{"type":"control","action":"volume","volume":{v}}}"#),
            };
            let _ = tx.send(msg);
            return Ok(());
        }
    }

    #[cfg(windows)]
    {
        windows_gsmtc::send_gsmtc_control(source, cmd)
    }

    #[cfg(target_os = "macos")]
    {
        macos_media::send_macos_control(source, cmd)
    }

    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = cmd;
        Ok(())
    }
}

pub fn dispatch_play_in_source(
    state: &Arc<NowPlayingState>,
    source: SourceKind,
    track_name: &str,
    artist_name: &str,
    _album_name: &str,
) -> Result<String, String> {
    let query = format!("{track_name} {artist_name}").trim().to_string();
    let encoded = urlencoding::encode(&query);

    match source {
        SourceKind::Spotify => {
            let uri = format!("spotify:search:{encoded}");
            open_uri(&uri)?;
            Ok(format!("Playing in {}", source.display_name()))
        }
        SourceKind::AppleMusic => {
            #[cfg(target_os = "macos")]
            {
                if macos_media::play_in_apple_music(track_name, artist_name).is_ok() {
                    return Ok(format!("Playing in {}", source.display_name()));
                }
            }
            let uri = format!("music://music.apple.com/search?term={encoded}");
            open_uri(&uri)?;
            Ok(format!("Playing in {}", source.display_name()))
        }
        SourceKind::YoutubeMusic => {
            let url = format!("https://music.youtube.com/search?q={encoded}");
            if state.extension_connected.load(Ordering::Relaxed) {
                if let Some(tx) = state.ws_tx.lock().unwrap().as_ref() {
                    let payload = serde_json::json!({
                        "type": "playQuery",
                        "query": query,
                        "url": url,
                    });
                    let _ = tx.send(payload.to_string());
                    return Ok(format!("Playing in {}", source.display_name()));
                }
            }
            open_uri(&url)?;
            Ok(format!("Playing in {}", source.display_name()))
        }
    }
}

fn open_uri(uri: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd")
            .args(["/C", "start", "", uri])
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(uri)
            .spawn()
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = uri;
        Ok(())
    }
}
