#![cfg(windows)]

use crate::models::{NowPlaying, SourceKind};
use crate::now_playing::{ControlCommand, NowPlayingState};
use std::collections::HashSet;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::AppHandle;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession, GlobalSystemMediaTransportControlsSessionManager,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus,
};
use windows::Storage::Streams::{Buffer, InputStreamOptions};

fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn map_source_id(app_id: &str) -> Option<SourceKind> {
    let lower = app_id.to_lowercase();
    if lower.contains("spotify") {
        Some(SourceKind::Spotify)
    } else if lower.contains("applemusic") || lower.contains("apple.music") || lower.contains("itunes") {
        Some(SourceKind::AppleMusic)
    } else if lower.contains("chrome")
        || lower.contains("msedge")
        || lower.contains("brave")
        || lower.contains("firefox")
        || lower.contains("opera")
        || lower.contains("vivaldi")
        || lower.contains("arc")
    {
        Some(SourceKind::YoutubeMusic)
    } else {
        None
    }
}

fn read_thumbnail_data_url(session: &GlobalSystemMediaTransportControlsSession) -> Option<String> {
    let props = session.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let thumb_ref = props.Thumbnail().ok()?;
    let stream = thumb_ref.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 4 * 1024 * 1024 {
        return None;
    }
    let buf = Buffer::Create(size).ok()?;
    let read_buf = stream
        .ReadAsync(&buf, size, InputStreamOptions::None)
        .ok()?
        .get()
        .ok()?;
    let len = read_buf.Length().ok()? as usize;
    let mut bytes = vec![0u8; len];
    // Copy from IBuffer via DataReader
    let reader = windows::Storage::Streams::DataReader::FromBuffer(&read_buf).ok()?;
    reader.ReadBytes(&mut bytes).ok()?;

    // Encode as base64 data URL (lightweight inline helper)
    Some(format!("data:image/png;base64,{}", base64_encode(&bytes)))
}

fn base64_encode(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

fn emit_session_snapshot(
    app: &AppHandle,
    state: &Arc<NowPlayingState>,
    session: &GlobalSystemMediaTransportControlsSession,
) {
    let app_id = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_default();
    let Some(source) = map_source_id(&app_id) else {
        return;
    };

    let Ok(props_op) = session.TryGetMediaPropertiesAsync() else {
        return;
    };
    let Ok(props) = props_op.get() else {
        return;
    };

    let title = props.Title().map(|s| s.to_string()).unwrap_or_default();
    let artist = props.Artist().map(|s| s.to_string()).unwrap_or_default();
    let album = props.AlbumTitle().map(|s| s.to_string()).unwrap_or_default();

    if title.is_empty() && artist.is_empty() {
        return;
    }

    let is_playing = session
        .GetPlaybackInfo()
        .and_then(|info| info.PlaybackStatus())
        .map(|st| st == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
        .unwrap_or(false);

    let (position_ms, duration_ms) = session
        .GetTimelineProperties()
        .map(|tl| {
            let pos = tl.Position().map(|d| (d.Duration / 10_000).max(0) as u64).unwrap_or(0);
            let end = tl.EndTime().map(|d| (d.Duration / 10_000).max(0) as u64).unwrap_or(0);
            (pos, end)
        })
        .unwrap_or((0, 0));

    let artwork_url = read_thumbnail_data_url(session);

    let np = NowPlaying {
        source,
        title,
        artist,
        album,
        artwork_url,
        position_ms,
        duration_ms,
        is_playing,
        timestamp: now_epoch_ms(),
        track_id: None,
    };

    state.update_from_source(app, np);
}

fn attach_session_handlers(
    app: &AppHandle,
    state: &Arc<NowPlayingState>,
    attached: &Arc<Mutex<HashSet<String>>>,
    session: &GlobalSystemMediaTransportControlsSession,
) {
    let app_id = session
        .SourceAppUserModelId()
        .map(|s| s.to_string())
        .unwrap_or_default();
    if map_source_id(&app_id).is_none() {
        return;
    }

    {
        let mut set = attached.lock().unwrap();
        if set.contains(&app_id) {
            emit_session_snapshot(app, state, session);
            return;
        }
        set.insert(app_id);
    }

    emit_session_snapshot(app, state, session);

    let app1 = app.clone();
    let st1 = state.clone();
    let _ = session.MediaPropertiesChanged(&TypedEventHandler::new(
        move |sender: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(s) = sender {
                emit_session_snapshot(&app1, &st1, s);
            }
            Ok(())
        },
    ));

    let app2 = app.clone();
    let st2 = state.clone();
    let _ = session.PlaybackInfoChanged(&TypedEventHandler::new(
        move |sender: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(s) = sender {
                emit_session_snapshot(&app2, &st2, s);
            }
            Ok(())
        },
    ));

    let app3 = app.clone();
    let st3 = state.clone();
    let _ = session.TimelinePropertiesChanged(&TypedEventHandler::new(
        move |sender: &Option<GlobalSystemMediaTransportControlsSession>, _| {
            if let Some(s) = sender {
                emit_session_snapshot(&app3, &st3, s);
            }
            Ok(())
        },
    ));
}

fn refresh_all_sessions(
    app: &AppHandle,
    state: &Arc<NowPlayingState>,
    attached: &Arc<Mutex<HashSet<String>>>,
    manager: &GlobalSystemMediaTransportControlsSessionManager,
) {
    if let Ok(sessions) = manager.GetSessions() {
        if let Ok(count) = sessions.Size() {
            for i in 0..count {
                if let Ok(session) = sessions.GetAt(i) {
                    attach_session_handlers(app, state, attached, &session);
                }
            }
        }
    }
}

pub fn start_gsmtc_listener(app: AppHandle, state: Arc<NowPlayingState>) {
    std::thread::spawn(move || {
        let Ok(op) = GlobalSystemMediaTransportControlsSessionManager::RequestAsync() else {
            log::error!("GSMTC RequestAsync failed");
            return;
        };
        let Ok(manager) = op.get() else {
            log::error!("GSMTC manager get failed");
            return;
        };

        let attached = Arc::new(Mutex::new(HashSet::new()));
        refresh_all_sessions(&app, &state, &attached, &manager);

        let app_sc = app.clone();
        let st_sc = state.clone();
        let att_sc = attached.clone();
        let _ = manager.SessionsChanged(&TypedEventHandler::new(
            move |sender: &Option<GlobalSystemMediaTransportControlsSessionManager>, _| {
                if let Some(mgr) = sender {
                    refresh_all_sessions(&app_sc, &st_sc, &att_sc, mgr);
                }
                Ok(())
            },
        ));

        let app_cs = app.clone();
        let st_cs = state.clone();
        let att_cs = attached.clone();
        let _ = manager.CurrentSessionChanged(&TypedEventHandler::new(
            move |sender: &Option<GlobalSystemMediaTransportControlsSessionManager>, _| {
                if let Some(mgr) = sender {
                    if let Ok(session) = mgr.GetCurrentSession() {
                        attach_session_handlers(&app_cs, &st_cs, &att_cs, &session);
                    }
                }
                Ok(())
            },
        ));

        // Keep manager alive on this thread without polling
        loop {
            std::thread::park();
        }
    });
}

pub fn send_gsmtc_control(source: SourceKind, cmd: ControlCommand) -> Result<(), String> {
    let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync()
        .map_err(|e| e.to_string())?
        .get()
        .map_err(|e| e.to_string())?;

    let sessions = manager.GetSessions().map_err(|e| e.to_string())?;
    let count = sessions.Size().map_err(|e| e.to_string())?;

    let mut target: Option<GlobalSystemMediaTransportControlsSession> = None;
    for i in 0..count {
        if let Ok(s) = sessions.GetAt(i) {
            let id = s.SourceAppUserModelId().map(|v| v.to_string()).unwrap_or_default();
            if map_source_id(&id) == Some(source) {
                target = Some(s);
                break;
            }
        }
    }

    let session = target
        .or_else(|| manager.GetCurrentSession().ok())
        .ok_or_else(|| "No active media session found".to_string())?;

    match cmd {
        ControlCommand::PlayPause => {
            let _ = session.TryTogglePlayPauseAsync().map_err(|e| e.to_string())?;
        }
        ControlCommand::Next => {
            let _ = session.TrySkipNextAsync().map_err(|e| e.to_string())?;
        }
        ControlCommand::Previous => {
            let _ = session.TrySkipPreviousAsync().map_err(|e| e.to_string())?;
        }
        ControlCommand::Seek(pos_ms) => {
            let ticks = (pos_ms as i64) * 10_000;
            let _ = session
                .TryChangePlaybackPositionAsync(ticks)
                .map_err(|e| e.to_string())?;
        }
        ControlCommand::SetVolume(_vol) => {
            // GSMTC does not expose per-app volume control on Windows; handled gracefully
        }
    }
    Ok(())
}
