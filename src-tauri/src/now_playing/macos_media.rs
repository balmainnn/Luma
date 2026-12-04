#![cfg(target_os = "macos")]

use crate::models::{NowPlaying, SourceKind};
use crate::now_playing::{ControlCommand, NowPlayingState};
use core_foundation::base::TCFType;
use core_foundation::runloop::CFRunLoop;
use core_foundation::string::CFString;
use std::ffi::c_void;
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;

static MACOS_CTX: OnceLock<(AppHandle, Arc<NowPlayingState>)> = OnceLock::new();

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFNotificationCenterGetDistributedCenter() -> *const c_void;
    fn CFNotificationCenterAddObserver(
        center: *const c_void,
        observer: *const c_void,
        callback: extern "C" fn(*const c_void, *const c_void, *const c_void, *const c_void, *const c_void),
        name: *const c_void,
        object: *const c_void,
        suspension_behavior: isize,
    );
}

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

extern "C" fn notification_callback(
    _center: *const c_void,
    _observer: *const c_void,
    name: *const c_void,
    _object: *const c_void,
    _user_info: *const c_void,
) {
    let cf_name = unsafe { CFString::wrap_under_get_rule(name as _) };
    let name_str = cf_name.to_string();
    if let Some((app, state)) = MACOS_CTX.get() {
        let app = app.clone();
        let state = state.clone();
        std::thread::spawn(move || {
            if name_str.contains("spotify") {
                if let Some(np) = query_spotify() {
                    state.update_from_source(&app, np);
                }
            } else if name_str.contains("Music") {
                if let Some(np) = query_apple_music() {
                    state.update_from_source(&app, np);
                }
            }
        });
    }
}

fn run_osascript(script: &str) -> Option<String> {
    let out = Command::new("osascript").args(["-e", script]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn query_spotify() -> Option<NowPlaying> {
    let script = r#"if application "Spotify" is running then
        tell application "Spotify"
            set pState to player state as string
            set tName to name of current track
            set tArtist to artist of current track
            set tAlbum to album of current track
            set tArt to artwork url of current track
            set tDur to duration of current track
            set tPos to (player position * 1000) as integer
            return pState & "||" & tName & "||" & tArtist & "||" & tAlbum & "||" & tArt & "||" & tPos & "||" & tDur
        end tell
    end if"#;
    let raw = run_osascript(script)?;
    let parts: Vec<&str> = raw.split("||").collect();
    if parts.len() < 7 {
        return None;
    }
    Some(NowPlaying {
        source: SourceKind::Spotify,
        is_playing: parts[0] == "playing",
        title: parts[1].to_string(),
        artist: parts[2].to_string(),
        album: parts[3].to_string(),
        artwork_url: if parts[4].is_empty() { None } else { Some(parts[4].to_string()) },
        position_ms: parts[5].parse().unwrap_or(0),
        duration_ms: parts[6].parse().unwrap_or(0),
        timestamp: now_epoch_ms(),
        track_id: None,
    })
}

fn query_apple_music() -> Option<NowPlaying> {
    let script = r#"if application "Music" is running then
        tell application "Music"
            set pState to player state as string
            set tName to name of current track
            set tArtist to artist of current track
            set tAlbum to album of current track
            set tDur to ((duration of current track) * 1000) as integer
            set tPos to ((player position) * 1000) as integer
            return pState & "||" & tName & "||" & tArtist & "||" & tAlbum & "||" & tPos & "||" & tDur
        end tell
    end if"#;
    let raw = run_osascript(script)?;
    let parts: Vec<&str> = raw.split("||").collect();
    if parts.len() < 6 {
        return None;
    }
    Some(NowPlaying {
        source: SourceKind::AppleMusic,
        is_playing: parts[0] == "playing",
        title: parts[1].to_string(),
        artist: parts[2].to_string(),
        album: parts[3].to_string(),
        artwork_url: None, // Enriched via iTunes Lookup API
        position_ms: parts[4].parse().unwrap_or(0),
        duration_ms: parts[5].parse().unwrap_or(0),
        timestamp: now_epoch_ms(),
        track_id: None,
    })
}

pub fn start_macos_listener(app: AppHandle, state: Arc<NowPlayingState>) {
    let _ = MACOS_CTX.set((app.clone(), state.clone()));

    // Initial check
    std::thread::spawn(move || {
        if let Some(np) = query_spotify() {
            state.update_from_source(&app, np);
        }
        if let Some(np) = query_apple_music() {
            state.update_from_source(&app, np);
        }
    });

    // Subscribe to distributed notifications on CFRunLoop
    std::thread::spawn(|| unsafe {
        let center = CFNotificationCenterGetDistributedCenter();
        let spotify_name = CFString::new("com.spotify.client.PlaybackStateChanged");
        let music_name = CFString::new("com.apple.Music.playerInfo");
        CFNotificationCenterAddObserver(
            center,
            std::ptr::null(),
            notification_callback,
            spotify_name.as_concrete_TypeRef() as _,
            std::ptr::null(),
            4, // CFNotificationSuspensionBehaviorDeliverImmediately
        );
        CFNotificationCenterAddObserver(
            center,
            std::ptr::null(),
            notification_callback,
            music_name.as_concrete_TypeRef() as _,
            std::ptr::null(),
            4,
        );
        CFRunLoop::run_current();
    });
}

pub fn send_macos_control(source: SourceKind, cmd: ControlCommand) -> Result<(), String> {
    let app_name = match source {
        SourceKind::Spotify => "Spotify",
        SourceKind::AppleMusic => "Music",
        SourceKind::YoutubeMusic => return Ok(()),
    };

    let script = match cmd {
        ControlCommand::PlayPause => format!(r#"tell application "{app_name}" to playpause"#),
        ControlCommand::Next => format!(r#"tell application "{app_name}" to next track"#),
        ControlCommand::Previous => format!(r#"tell application "{app_name}" to previous track"#),
        ControlCommand::Seek(ms) => {
            let secs = ms as f64 / 1000.0;
            format!(r#"tell application "{app_name}" to set player position to {secs}"#)
        }
        ControlCommand::SetVolume(vol) => {
            let v = (vol.clamp(0.0, 1.0) * 100.0) as u32;
            format!(r#"tell application "{app_name}" to set sound volume to {v}"#)
        }
    };

    run_osascript(&script)
        .map(|_| ())
        .ok_or_else(|| format!("Failed to control {app_name}"))
}

pub fn play_in_apple_music(track_name: &str, artist_name: &str) -> Result<(), String> {
    let safe_track = track_name.replace('"', "\\\"");
    let safe_artist = artist_name.replace('"', "\\\"");
    let script = format!(
        r#"tell application "Music"
            set results to (every track whose name contains "{safe_track}" and artist contains "{safe_artist}")
            if (count of results) > 0 then
                play item 1 of results
            else
                error "Track not in local library"
            end if
        end tell"#
    );
    run_osascript(&script)
        .map(|_| ())
        .ok_or_else(|| "Not found in local Music library".to_string())
}
