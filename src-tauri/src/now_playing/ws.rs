use crate::models::{NowPlaying, SourceKind};
use crate::now_playing::NowPlayingState;
use crate::settings::app_data_dir;
use futures_util::{SinkExt, StreamExt};
use serde::Deserialize;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_tungstenite::accept_async;
use tokio_tungstenite::tungstenite::Message;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum WsInbound {
    Hello {
        token: String,
    },
    NowPlaying {
        title: String,
        artist: String,
        album: String,
        #[serde(rename = "artworkUrl")]
        artwork_url: Option<String>,
        #[serde(rename = "positionMs")]
        position_ms: u64,
        #[serde(rename = "durationMs")]
        duration_ms: u64,
        #[serde(rename = "isPlaying")]
        is_playing: bool,
        timestamp: u64,
    },
}

pub fn start_ws_server(app: AppHandle, state: Arc<NowPlayingState>) {
    tauri::async_runtime::spawn(async move {
        let listener = match TcpListener::bind("127.0.0.1:0").await {
            Ok(l) => l,
            Err(e) => {
                log::error!("Failed to bind WebSocket server: {e}");
                return;
            }
        };

        let port = listener.local_addr().map(|a| a.port()).unwrap_or(0);
        *state.ws_port.lock().unwrap() = port;

        // Write ws_info.json in app_data_dir for easy local setup
        let info_path = app_data_dir(&app).join("ws_info.json");
        if let Some(parent) = info_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let info = serde_json::json!({
            "port": port,
            "token": state.ws_token,
        });
        let _ = std::fs::write(&info_path, info.to_string());
        let _ = app.emit("luma://ws-ready", &info);

        while let Ok((stream, _addr)) = listener.accept().await {
            let app_clone = app.clone();
            let state_clone = state.clone();
            tokio::spawn(async move {
                handle_connection(app_clone, state_clone, stream).await;
            });
        }
    });
}

async fn handle_connection(
    app: AppHandle,
    state: Arc<NowPlayingState>,
    stream: tokio::net::TcpStream,
) {
    let ws_stream = match accept_async(stream).await {
        Ok(ws) => ws,
        Err(_) => return,
    };

    let (mut write, mut read) = ws_stream.split();
    let (tx, mut rx) = mpsc::unbounded_channel::<String>();
    let mut authed = false;

    let write_task = tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            if write.send(Message::Text(msg.into())).await.is_err() {
                break;
            }
        }
    });

    while let Some(Ok(msg)) = read.next().await {
        let text = match msg {
            Message::Text(t) => t.to_string(),
            Message::Close(_) => break,
            _ => continue,
        };

        let parsed: WsInbound = match serde_json::from_str(&text) {
            Ok(p) => p,
            Err(_) => continue,
        };

        match parsed {
            WsInbound::Hello { token } => {
                if token == state.ws_token {
                    authed = true;
                    state.extension_connected.store(true, Ordering::Relaxed);
                    *state.ws_tx.lock().unwrap() = Some(tx.clone());
                    let _ = tx.send(r#"{"type":"welcome","ok":true}"#.to_string());
                    let _ = app.emit("luma://extension-status", true);
                } else {
                    break;
                }
            }
            WsInbound::NowPlaying {
                title,
                artist,
                album,
                artwork_url,
                position_ms,
                duration_ms,
                is_playing,
                timestamp,
            } => {
                if !authed {
                    break;
                }
                let np = NowPlaying {
                    source: SourceKind::YoutubeMusic,
                    title,
                    artist,
                    album,
                    artwork_url,
                    position_ms,
                    duration_ms,
                    is_playing,
                    timestamp,
                    track_id: None,
                };
                state.update_from_source(&app, np);
            }
        }
    }

    if authed {
        state.extension_connected.store(false, Ordering::Relaxed);
        *state.ws_tx.lock().unwrap() = None;
        let _ = app.emit("luma://extension-status", false);
    }
    write_task.abort();
}
