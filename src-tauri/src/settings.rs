use crate::models::LumaSettings;
use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

pub fn app_data_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| std::env::temp_dir().join("luma"))
}

pub fn settings_path(app: &AppHandle) -> PathBuf {
    app_data_dir(app).join("settings.json")
}

pub fn load_settings(app: &AppHandle) -> LumaSettings {
    let path = settings_path(app);
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(parsed) = serde_json::from_slice::<LumaSettings>(&bytes) {
            return parsed;
        }
    }
    let defaults = LumaSettings::default();
    let _ = save_settings(app, &defaults);
    defaults
}

pub fn save_settings(app: &AppHandle, settings: &LumaSettings) -> Result<(), String> {
    let path = settings_path(app);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let json = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())
}

pub fn clear_cache_dir(dir: &Path) -> Result<u64, String> {
    if !dir.exists() {
        return Ok(0);
    }
    let mut removed_bytes = 0u64;
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            if let Ok(meta) = entry.metadata() {
                removed_bytes += meta.len();
            }
            let _ = fs::remove_file(&path);
        } else if path.is_dir() {
            removed_bytes += clear_cache_dir(&path)?;
            let _ = fs::remove_dir(&path);
        }
    }
    Ok(removed_bytes)
}

#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    html_url: String,
}

pub async fn check_latest_release(current_version: &str) -> Result<Option<(String, String)>, String> {
    let client = reqwest::Client::builder()
        .user_agent("Luma-Desktop-App")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client
        .get("https://api.github.com/repos/luma-app/luma/releases/latest")
        .send()
        .await
        .map_err(|e| e.to_string())?;

    if !resp.status().is_success() {
        return Ok(None);
    }

    let rel: GithubRelease = resp.json().await.map_err(|e| e.to_string())?;
    let latest = rel.tag_name.trim_start_matches('v');
    let current = current_version.trim_start_matches('v');
    if latest != current {
        Ok(Some((rel.tag_name, rel.html_url)))
    } else {
        Ok(None)
    }
}
