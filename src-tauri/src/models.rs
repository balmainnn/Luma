use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SourceKind {
    Spotify,
    AppleMusic,
    YoutubeMusic,
}

impl SourceKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            SourceKind::Spotify => "spotify",
            SourceKind::AppleMusic => "apple-music",
            SourceKind::YoutubeMusic => "youtube-music",
        }
    }

    pub fn display_name(&self) -> &'static str {
        match self {
            SourceKind::Spotify => "Spotify",
            SourceKind::AppleMusic => "Apple Music",
            SourceKind::YoutubeMusic => "YouTube Music",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NowPlaying {
    pub source: SourceKind,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub artwork_url: Option<String>,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub is_playing: bool,
    pub timestamp: u64,
    #[serde(default)]
    pub track_id: Option<String>,
}

impl NowPlaying {
    pub fn track_key(&self) -> String {
        format!(
            "{}::{}::{}",
            self.artist.trim().to_lowercase(),
            self.album.trim().to_lowercase(),
            self.title.trim().to_lowercase()
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum QualityMode {
    Auto,
    High,
    Eco,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LumaSettings {
    pub active_source: Option<SourceKind>,
    pub auto_switch_source: bool,
    pub enable_player_bar: bool,
    pub enable_cover_flow: bool,
    pub enable_lyrics: bool,
    pub enable_wallpaper: bool,
    pub launch_at_login: bool,
    pub quality_mode: QualityMode,
    pub search_hotkey: String,
    pub toggle_player_hotkey: String,
    pub wallpaper_monitors: Vec<String>,
    pub check_updates_opt_in: bool,
    pub local_video_loops: std::collections::HashMap<String, String>,
}

impl Default for LumaSettings {
    fn default() -> Self {
        Self {
            active_source: None,
            auto_switch_source: true,
            enable_player_bar: true,
            enable_cover_flow: true,
            enable_lyrics: true,
            enable_wallpaper: true,
            launch_at_login: false,
            quality_mode: QualityMode::Auto,
            search_hotkey: "CommandOrControl+Shift+Space".to_string(),
            toggle_player_hotkey: "CommandOrControl+Shift+L".to_string(),
            wallpaper_monitors: vec!["all".to_string()],
            check_updates_opt_in: false,
            local_video_loops: std::collections::HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    pub primary: String,
    pub secondary: String,
    pub glow: String,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            primary: "rgba(255, 255, 255, 0.92)".to_string(),
            secondary: "rgba(180, 200, 255, 0.72)".to_string(),
            glow: "rgba(130, 175, 255, 0.45)".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LyricsResult {
    pub synced: Vec<LyricLine>,
    pub plain: Option<String>,
    pub offset_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumSummary {
    pub collection_id: u64,
    pub collection_name: String,
    pub artist_name: String,
    pub artwork_url: String,
    pub release_date: String,
    pub track_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumTrack {
    pub track_id: u64,
    pub track_name: String,
    pub artist_name: String,
    pub collection_name: String,
    pub track_number: u32,
    pub duration_ms: u64,
    pub artwork_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchTrack {
    pub track_id: u64,
    pub track_name: String,
    pub artist_name: String,
    pub collection_name: String,
    pub artwork_url: String,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResults {
    pub tracks: Vec<SearchTrack>,
    pub albums: Vec<AlbumSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MotionPayload {
    pub kind: String, // "youtube" | "local" | "kenburns" | "none"
    pub youtube_video_id: Option<String>,
    pub local_video_path: Option<String>,
    pub artwork_url: Option<String>,
    pub palette: Palette,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemStatus {
    pub on_battery: bool,
    pub fullscreen_active: bool,
    pub eco_active: bool,
    pub ws_port: u16,
    pub ws_token: String,
    pub extension_connected: bool,
}
