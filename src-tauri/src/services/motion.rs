use crate::models::{LumaSettings, MotionPayload, NowPlaying, Palette};

pub trait MotionProvider {
    fn resolve(&self, np: &NowPlaying, settings: &LumaSettings, palette: &Palette) -> Option<MotionPayload>;
}

pub struct LocalLoopProvider;

impl MotionProvider for LocalLoopProvider {
    fn resolve(&self, np: &NowPlaying, settings: &LumaSettings, palette: &Palette) -> Option<MotionPayload> {
        let album_key = np.album.trim().to_lowercase();
        let track_key = np.track_key();
        let path = settings
            .local_video_loops
            .get(&track_key)
            .or_else(|| settings.local_video_loops.get(&album_key))?;

        Some(MotionPayload {
            kind: "local".to_string(),
            youtube_video_id: None,
            local_video_path: Some(path.clone()),
            artwork_url: np.artwork_url.clone(),
            palette: palette.clone(),
        })
    }
}

pub struct YoutubeTrackProvider;

impl MotionProvider for YoutubeTrackProvider {
    fn resolve(&self, np: &NowPlaying, _settings: &LumaSettings, palette: &Palette) -> Option<MotionPayload> {
        let vid = np.track_id.as_ref().filter(|id| !id.is_empty())?;
        Some(MotionPayload {
            kind: "youtube".to_string(),
            youtube_video_id: Some(vid.clone()),
            local_video_path: None,
            artwork_url: np.artwork_url.clone(),
            palette: palette.clone(),
        })
    }
}

pub struct KenBurnsFallbackProvider;

impl MotionProvider for KenBurnsFallbackProvider {
    fn resolve(&self, np: &NowPlaying, _settings: &LumaSettings, palette: &Palette) -> Option<MotionPayload> {
        let art = np.artwork_url.as_ref().filter(|u| !u.is_empty())?;
        Some(MotionPayload {
            kind: "kenburns".to_string(),
            youtube_video_id: None,
            local_video_path: None,
            artwork_url: Some(art.clone()),
            palette: palette.clone(),
        })
    }
}

pub fn resolve_motion(np: &NowPlaying, settings: &LumaSettings, palette: &Palette) -> MotionPayload {
    let providers: [&dyn MotionProvider; 3] = [
        &LocalLoopProvider,
        &YoutubeTrackProvider,
        &KenBurnsFallbackProvider,
    ];
    for p in providers {
        if let Some(payload) = p.resolve(np, settings, palette) {
            return payload;
        }
    }
    MotionPayload {
        kind: "none".to_string(),
        youtube_video_id: None,
        local_video_path: None,
        artwork_url: None,
        palette: palette.clone(),
    }
}
