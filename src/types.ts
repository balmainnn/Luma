export type SourceKind = "spotify" | "apple-music" | "youtube-music";

export interface NowPlaying {
  source: SourceKind;
  title: string;
  artist: string;
  album: string;
  artworkUrl: string | null;
  positionMs: number;
  durationMs: number;
  isPlaying: boolean;
  timestamp: number;
  trackId?: string | null;
}

export type QualityMode = "auto" | "high" | "eco";

export interface LumaSettings {
  activeSource: SourceKind | null;
  autoSwitchSource: boolean;
  enablePlayerBar: boolean;
  enableCoverFlow: boolean;
  enableLyrics: boolean;
  enableWallpaper: boolean;
  launchAtLogin: boolean;
  qualityMode: QualityMode;
  searchHotkey: string;
  togglePlayerHotkey: string;
  wallpaperMonitors: string[];
  checkUpdatesOptIn: boolean;
  localVideoLoops: Record<string, string>;
}

export interface Palette {
  primary: string;
  secondary: string;
  glow: string;
}

export interface LyricLine {
  timeMs: number;
  text: string;
}

export interface LyricsResult {
  synced: LyricLine[];
  plain: string | null;
  offsetMs: number;
}

export interface AlbumSummary {
  collectionId: number;
  collectionName: string;
  artistName: string;
  artworkUrl: string;
  releaseDate: string;
  trackCount: number;
}

export interface AlbumTrack {
  trackId: number;
  trackName: string;
  artistName: string;
  collectionName: string;
  trackNumber: number;
  durationMs: number;
  artworkUrl: string;
}

export interface SearchTrack {
  trackId: number;
  trackName: string;
  artistName: string;
  collectionName: string;
  artworkUrl: string;
  durationMs: number;
}

export interface SearchResults {
  tracks: SearchTrack[];
  albums: AlbumSummary[];
}

export interface MotionPayload {
  kind: "youtube" | "local" | "kenburns" | "none";
  youtubeVideoId: string | null;
  localVideoPath: string | null;
  artworkUrl: string | null;
  palette: Palette;
}

export interface SystemStatus {
  onBattery: boolean;
  fullscreenActive: boolean;
  ecoActive: boolean;
  wsPort: number;
  wsToken: string;
  extensionConnected: boolean;
}
