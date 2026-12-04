use crate::models::{LyricLine, LyricsResult};
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Mutex;

pub struct LyricsService {
    http: reqwest::Client,
    db: Mutex<Connection>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibResponse {
    synced_lyrics: Option<String>,
    plain_lyrics: Option<String>,
}

impl LyricsService {
    pub fn new(db_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS lyrics_cache (
                track_key TEXT PRIMARY KEY,
                synced_lrc TEXT,
                plain_lyrics TEXT,
                offset_ms INTEGER NOT NULL DEFAULT 0,
                updated_at INTEGER NOT NULL
            );",
        )
        .map_err(|e| e.to_string())?;

        let http = reqwest::Client::builder()
            .user_agent("Luma/0.1 (https://github.com/luma-app/luma)")
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Ok(Self {
            http,
            db: Mutex::new(conn),
        })
    }

    pub fn set_offset(&self, track_key: &str, offset_ms: i64) -> Result<(), String> {
        let db = self.db.lock().unwrap();
        db.execute(
            "UPDATE lyrics_cache SET offset_ms = ?1 WHERE track_key = ?2",
            params![offset_ms, track_key],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub async fn get_lyrics(
        &self,
        track_key: &str,
        title: &str,
        artist: &str,
        album: &str,
        duration_ms: u64,
    ) -> Result<LyricsResult, String> {
        {
            let db = self.db.lock().unwrap();
            let mut stmt = db
                .prepare("SELECT synced_lrc, plain_lyrics, offset_ms FROM lyrics_cache WHERE track_key = ?1")
                .map_err(|e| e.to_string())?;
            if let Ok((synced_lrc, plain, offset_ms)) = stmt.query_row(params![track_key], |row| {
                Ok((
                    row.get::<_, Option<String>>(0)?,
                    row.get::<_, Option<String>>(1)?,
                    row.get::<_, i64>(2)?,
                ))
            }) {
                return Ok(LyricsResult {
                    synced: synced_lrc.as_deref().map(parse_lrc).unwrap_or_default(),
                    plain,
                    offset_ms,
                });
            }
        }

        let duration_secs = duration_ms / 1000;
        let url = format!(
            "https://lrclib.net/api/get?artist_name={}&track_name={}&album_name={}&duration={}",
            urlencoding::encode(artist.trim()),
            urlencoding::encode(title.trim()),
            urlencoding::encode(album.trim()),
            duration_secs
        );

        let resp = self.http.get(&url).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Ok(LyricsResult {
                synced: vec![],
                plain: None,
                offset_ms: 0,
            });
        }

        let data: LrclibResponse = resp.json().await.map_err(|e| e.to_string())?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);

        {
            let db = self.db.lock().unwrap();
            let _ = db.execute(
                "INSERT OR REPLACE INTO lyrics_cache (track_key, synced_lrc, plain_lyrics, offset_ms, updated_at)
                 VALUES (?1, ?2, ?3, COALESCE((SELECT offset_ms FROM lyrics_cache WHERE track_key = ?1), 0), ?4)",
                params![track_key, data.synced_lyrics, data.plain_lyrics, now],
            );
        }

        Ok(LyricsResult {
            synced: data
                .synced_lyrics
                .as_deref()
                .map(parse_lrc)
                .unwrap_or_default(),
            plain: data.plain_lyrics,
            offset_ms: 0,
        })
    }

    pub fn clear_cache(&self) -> Result<(), String> {
        let db = self.db.lock().unwrap();
        db.execute("DELETE FROM lyrics_cache", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

pub fn parse_lrc(raw: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with('[') {
            continue;
        }
        let mut rest = trimmed;
        let mut timestamps = Vec::new();
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                let tag = &rest[1..end];
                if let Some(ms) = parse_timestamp_tag(tag) {
                    timestamps.push(ms);
                }
                rest = &rest[end + 1..];
            } else {
                break;
            }
        }
        let text = rest.trim().to_string();
        for ts in timestamps {
            lines.push(LyricLine {
                time_ms: ts,
                text: text.clone(),
            });
        }
    }
    lines.sort_by_key(|l| l.time_ms);
    lines
}

fn parse_timestamp_tag(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;
    let (sec_str, frac_str) = if let Some((s, f)) = sec_part.split_once('.') {
        (s, f)
    } else {
        (sec_part, "0")
    };
    let secs: u64 = sec_str.trim().parse().ok()?;
    let frac_trimmed = &frac_str.trim()[..frac_str.trim().len().min(3)];
    let frac: u64 = match frac_trimmed.len() {
        0 => 0,
        1 => frac_trimmed.parse::<u64>().ok()? * 100,
        2 => frac_trimmed.parse::<u64>().ok()? * 10,
        _ => frac_trimmed.parse::<u64>().ok()?,
    };
    Some(mins * 60_000 + secs * 1_000 + frac)
}

pub fn find_active_line_index(lines: &[LyricLine], position_ms: i64) -> Option<usize> {
    if lines.is_empty() || position_ms < 0 {
        return None;
    }
    let pos = position_ms as u64;
    if pos < lines[0].time_ms {
        return None;
    }
    let idx = lines.partition_point(|l| l.time_ms <= pos);
    if idx == 0 {
        None
    } else {
        Some(idx - 1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_and_binary_searches() {
        let sample = "[00:12.50]First line\n[00:18.250]Second line\n[00:25.00]Third line";
        let parsed = parse_lrc(sample);
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].time_ms, 12500);
        assert_eq!(parsed[1].time_ms, 18250);
        assert_eq!(find_active_line_index(&parsed, 10000), None);
        assert_eq!(find_active_line_index(&parsed, 12500), Some(0));
        assert_eq!(find_active_line_index(&parsed, 18249), Some(0));
        assert_eq!(find_active_line_index(&parsed, 18250), Some(1));
        assert_eq!(find_active_line_index(&parsed, 30000), Some(2));
    }
}
