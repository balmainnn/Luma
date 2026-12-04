import { createSignal, For, Show } from "solid-js";
import type { LumaSettings, NowPlaying, SourceKind } from "../types";
import { formatTime } from "../utils/lrc";

interface PlayerBarProps {
  nowPlaying: NowPlaying | null;
  positionMs: number;
  settings: LumaSettings;
  artworkSrc: string | null;
  hidden: boolean;
  showCoverFlow: boolean;
  showLyrics: boolean;
  onSelectSource: (source: SourceKind | null, auto: boolean) => void;
  onControl: (action: string, value?: number) => void;
  onToggleCoverFlow: () => void;
  onToggleLyrics: () => void;
  onOpenSearch: () => void;
  onUserActivity: () => void;
}

const SOURCE_LABELS: Record<SourceKind, string> = {
  spotify: "Spotify",
  "apple-music": "Apple Music",
  "youtube-music": "YouTube Music",
};

export function PlayerBar(props: PlayerBarProps) {
  const [menuOpen, setMenuOpen] = createSignal(false);
  const [volume, setVolume] = createSignal(0.85);

  const activeSourceLabel = () => {
    if (props.settings.autoSwitchSource && !props.nowPlaying) return "Auto";
    const s = props.nowPlaying?.source ?? props.settings.activeSource;
    return s ? SOURCE_LABELS[s] : "Auto";
  };

  const duration = () => props.nowPlaying?.durationMs || 0;

  return (
    <div
      class={`player-bar glass-surface ${props.hidden ? "hidden-bar" : ""}`}
      onMouseMove={() => props.onUserActivity()}
      onMouseEnter={() => props.onUserActivity()}
      role="region"
      aria-label="Music player controls"
    >
      {/* Source Picker (left) */}
      <div class="source-picker">
        <button
          class="source-btn"
          aria-label="Select music source"
          aria-expanded={menuOpen()}
          onClick={() => {
            props.onUserActivity();
            setMenuOpen((v) => !v);
          }}
        >
          <span>{activeSourceLabel()}</span>
          <span aria-hidden="true">▾</span>
        </button>

        <Show when={menuOpen()}>
          <div class="source-menu glass-surface" role="menu">
            <button
              class={`source-menu-item ${props.settings.autoSwitchSource ? "active" : ""}`}
              role="menuitem"
              onClick={() => {
                props.onSelectSource(null, true);
                setMenuOpen(false);
              }}
            >
              <span>Auto-Detect</span>
              <Show when={props.settings.autoSwitchSource}>
                <span>✓</span>
              </Show>
            </button>
            <For each={["spotify", "apple-music", "youtube-music"] as SourceKind[]}>
              {(src) => (
                <button
                  class={`source-menu-item ${
                    !props.settings.autoSwitchSource && props.settings.activeSource === src
                      ? "active"
                      : ""
                  }`}
                  role="menuitem"
                  onClick={() => {
                    props.onSelectSource(src, false);
                    setMenuOpen(false);
                  }}
                >
                  <span>{SOURCE_LABELS[src]}</span>
                  <Show when={!props.settings.autoSwitchSource && props.settings.activeSource === src}>
                    <span>✓</span>
                  </Show>
                </button>
              )}
            </For>
          </div>
        </Show>
      </div>

      {/* Artwork + Meta */}
      <Show
        when={props.artworkSrc}
        fallback={<div class="art-thumb" aria-hidden="true" />}
      >
        {(src) => <img class="art-thumb" src={src()} alt="Album artwork" />}
      </Show>

      <div class="track-meta">
        <div class="track-title" title={props.nowPlaying?.title || "Nothing Playing"}>
          {props.nowPlaying?.title || "Nothing Playing"}
        </div>
        <div class="track-artist" title={props.nowPlaying?.artist || "Open Spotify, Apple Music or YT Music"}>
          {props.nowPlaying?.artist || "Waiting for music..."}
        </div>
      </div>

      {/* Transport */}
      <div class="transport-group">
        <button
          class="icon-btn"
          aria-label="Previous track"
          onClick={() => props.onControl("previous")}
        >
          ⏮
        </button>
        <button
          class="icon-btn primary"
          aria-label={props.nowPlaying?.isPlaying ? "Pause" : "Play"}
          onClick={() => props.onControl("playPause")}
        >
          {props.nowPlaying?.isPlaying ? "❚❚" : "▶"}
        </button>
        <button
          class="icon-btn"
          aria-label="Next track"
          onClick={() => props.onControl("next")}
        >
          ⏭
        </button>
      </div>

      {/* Scrubber */}
      <div class="scrubber-wrap">
        <span class="time-label">{formatTime(props.positionMs)}</span>
        <input
          type="range"
          class="luma-slider scrubber-slider"
          aria-label="Seek position"
          min={0}
          max={Math.max(1, duration())}
          value={Math.min(props.positionMs, duration())}
          onInput={(e) => props.onControl("seek", Number(e.currentTarget.value))}
        />
        <span class="time-label">{formatTime(duration())}</span>
      </div>

      {/* Volume */}
      <input
        type="range"
        class="luma-slider volume-slider"
        aria-label="Volume"
        min={0}
        max={1}
        step={0.02}
        value={volume()}
        onInput={(e) => {
          const val = Number(e.currentTarget.value);
          setVolume(val);
          props.onControl("volume", val);
        }}
      />

      {/* Feature toggles */}
      <button
        class={`icon-btn ${props.showCoverFlow ? "active-toggle" : ""}`}
        aria-label="Toggle cover flow"
        title="Cover Flow"
        onClick={() => props.onToggleCoverFlow()}
      >
        ❐
      </button>
      <button
        class={`icon-btn ${props.showLyrics ? "active-toggle" : ""}`}
        aria-label="Toggle synced lyrics"
        title="Lyrics"
        onClick={() => props.onToggleLyrics()}
      >
        ♪
      </button>
      <button
        class="icon-btn"
        aria-label="Search music"
        title="Search (Ctrl/Cmd+Shift+Space)"
        onClick={() => props.onOpenSearch()}
      >
        ⌕
      </button>
    </div>
  );
}
