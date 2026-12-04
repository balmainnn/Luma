use crate::models::{AlbumSummary, AlbumTrack, SearchResults, SearchTrack};
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::task::AbortHandle;

pub struct ItunesClient {
    http: reqwest::Client,
    cache_dir: PathBuf,
    inflight_albums: Mutex<Option<AbortHandle>>,
    inflight_search: Mutex<Option<AbortHandle>>,
}

#[derive(Debug, Deserialize)]
struct ItunesResponse {
    results: Vec<serde_json::Value>,
}

fn upgrade_artwork(url: &str) -> String {
    url.replace("100x100bb", "512x512bb")
        .replace("60x60bb", "512x512bb")
}

fn sanitize_key(s: &str) -> String {
    s.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect()
}

impl ItunesClient {
    pub fn new(cache_dir: PathBuf) -> Self {
        let _ = std::fs::create_dir_all(&cache_dir);
        let http = reqwest::Client::builder()
            .user_agent("Luma/0.1 (MIT Open Source)")
            .timeout(std::time::Duration::from_secs(8))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            http,
            cache_dir,
            inflight_albums: Mutex::new(None),
            inflight_search: Mutex::new(None),
        }
    }

    pub fn cancel_inflight_albums(&self) {
        if let Some(handle) = self.inflight_albums.lock().unwrap().take() {
            handle.abort();
        }
    }

    pub fn cancel_inflight_search(&self) {
        if let Some(handle) = self.inflight_search.lock().unwrap().take() {
            handle.abort();
        }
    }

    pub async fn fetch_artist_albums(&self, artist: &str) -> Result<Vec<AlbumSummary>, String> {
        let trimmed = artist.trim();
        if trimmed.is_empty() {
            return Ok(vec![]);
        }

        let cache_file = self
            .cache_dir
            .join(format!("albums_{}.json", sanitize_key(trimmed)));
        if let Ok(bytes) = std::fs::read(&cache_file) {
            if let Ok(cached) = serde_json::from_slice::<Vec<AlbumSummary>>(&bytes) {
                return Ok(cached);
            }
        }

        let url = format!(
            "https://itunes.apple.com/search?term={}&entity=album&attribute=artistTerm&limit=25",
            urlencoding::encode(trimmed)
        );

        let resp = self.http.get(&url).send().await.map_err(|e| e.to_string())?;
        let data: ItunesResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut albums = Vec::new();
        for item in data.results {
            let collection_id = item.get("collectionId").and_then(|v| v.as_u64()).unwrap_or(0);
            let collection_name = item
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let artist_name = item
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let artwork_url = item
                .get("artworkUrl100")
                .and_then(|v| v.as_str())
                .map(upgrade_artwork)
                .unwrap_or_default();
            let release_date = item
                .get("releaseDate")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let track_count = item.get("trackCount").and_then(|v| v.as_u64()).unwrap_or(0) as u32;

            if collection_id > 0 && !collection_name.is_empty() {
                albums.push(AlbumSummary {
                    collection_id,
                    collection_name,
                    artist_name,
                    artwork_url,
                    release_date,
                    track_count,
                });
            }
        }

        if let Ok(json) = serde_json::to_vec(&albums) {
            let _ = std::fs::write(&cache_file, json);
        }
        Ok(albums)
    }

    pub async fn fetch_album_tracks(&self, collection_id: u64) -> Result<Vec<AlbumTrack>, String> {
        let cache_file = self.cache_dir.join(format!("tracks_{collection_id}.json"));
        if let Ok(bytes) = std::fs::read(&cache_file) {
            if let Ok(cached) = serde_json::from_slice::<Vec<AlbumTrack>>(&bytes) {
                return Ok(cached);
            }
        }

        let url = format!("https://itunes.apple.com/lookup?id={collection_id}&entity=song");
        let resp = self.http.get(&url).send().await.map_err(|e| e.to_string())?;
        let data: ItunesResponse = resp.json().await.map_err(|e| e.to_string())?;

        let mut tracks = Vec::new();
        for item in data.results {
            if item.get("wrapperType").and_then(|v| v.as_str()) != Some("track") {
                continue;
            }
            let track_id = item.get("trackId").and_then(|v| v.as_u64()).unwrap_or(0);
            let track_name = item
                .get("trackName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let artist_name = item
                .get("artistName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let collection_name = item
                .get("collectionName")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let track_number = item.get("trackNumber").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
            let duration_ms = item.get("trackTimeMillis").and_then(|v| v.as_u64()).unwrap_or(0);
            let artwork_url = item
                .get("artworkUrl100")
                .and_then(|v| v.as_str())
                .map(upgrade_artwork)
                .unwrap_or_default();

            if track_id > 0 && !track_name.is_empty() {
                tracks.push(AlbumTrack {
                    track_id,
                    track_name,
                    artist_name,
                    collection_name,
                    track_number,
                    duration_ms,
                    artwork_url,
                });
            }
        }

        if let Ok(json) = serde_json::to_vec(&tracks) {
            let _ = std::fs::write(&cache_file, json);
        }
        Ok(tracks)
    }

    pub async fn search(&self, query: &str) -> Result<SearchResults, String> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(SearchResults {
                tracks: vec![],
                albums: vec![],
            });
        }

        let enc = urlencoding::encode(trimmed);
        let song_url = format!("https://itunes.apple.com/search?term={enc}&entity=song&limit=12");
        let album_url = format!("https://itunes.apple.com/search?term={enc}&entity=album&limit=8");

        let (song_res, album_res) = tokio::join!(
            self.http.get(&song_url).send(),
            self.http.get(&album_url).send()
        );

        let mut tracks = Vec::new();
        if let Ok(resp) = song_res {
            if let Ok(data) = resp.json::<ItunesResponse>().await {
                for item in data.results {
                    let track_id = item.get("trackId").and_then(|v| v.as_u64()).unwrap_or(0);
                    let track_name = item
                        .get("trackName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let artist_name = item
                        .get("artistName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let collection_name = item
                        .get("collectionName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let artwork_url = item
                        .get("artworkUrl100")
                        .and_then(|v| v.as_str())
                        .map(upgrade_artwork)
                        .unwrap_or_default();
                    let duration_ms = item.get("trackTimeMillis").and_then(|v| v.as_u64()).unwrap_or(0);
                    if track_id > 0 && !track_name.is_empty() {
                        tracks.push(SearchTrack {
                            track_id,
                            track_name,
                            artist_name,
                            collection_name,
                            artwork_url,
                            duration_ms,
                        });
                    }
                }
            }
        }

        let mut albums = Vec::new();
        if let Ok(resp) = album_res {
            if let Ok(data) = resp.json::<ItunesResponse>().await {
                for item in data.results {
                    let collection_id = item.get("collectionId").and_then(|v| v.as_u64()).unwrap_or(0);
                    let collection_name = item
                        .get("collectionName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let artist_name = item
                        .get("artistName")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let artwork_url = item
                        .get("artworkUrl100")
                        .and_then(|v| v.as_str())
                        .map(upgrade_artwork)
                        .unwrap_or_default();
                    let release_date = item
                        .get("releaseDate")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let track_count = item.get("trackCount").and_then(|v| v.as_u64()).unwrap_or(0) as u32;
                    if collection_id > 0 && !collection_name.is_empty() {
                        albums.push(AlbumSummary {
                            collection_id,
                            collection_name,
                            artist_name,
                            artwork_url,
                            release_date,
                            track_count,
                        });
                    }
                }
            }
        }

        Ok(SearchResults { tracks, albums })
    }
}
