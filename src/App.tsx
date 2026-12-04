import { createEffect, createSignal, onCleanup, onMount, Show } from "solid-js";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { CoverFlow } from "./components/CoverFlow";
import { PlayerBar } from "./components/PlayerBar";
import { SyncedLyrics } from "./components/SyncedLyrics";
import type { LumaSettings, LyricsResult, NowPlaying, Palette, SourceKind } from "./types";

const DEFAULT_SETTINGS: LumaSettings = {
  activeSource: null,
  autoSwitchSource: true,
  enablePlayerBar: true,
  enableCoverFlow: true,
  enableLyrics: true,
  enableWallpaper: true,
  launchAtLogin: false,
  qualityMode: "auto",
  searchHotkey: "CommandOrControl+Shift+Space",
  togglePlayerHotkey: "CommandOrControl+Shift+L",
  wallpaperMonitors: ["all"],
  checkUpdatesOptIn: false,
  localVideoLoops: {},
};

export function App() {
  const [nowPlaying, setNowPlaying] = createSignal<NowPlaying | null>(null);
  const [positionMs, setPositionMs] = createSignal(0);
  const [settings, setSettings] = createSignal<LumaSettings>(DEFAULT_SETTINGS);
  const [artworkSrc, setArtworkSrc] = createSignal<string | null>(null);
  const [lyrics, setLyrics] = createSignal<LyricsResult | null>(null);
  const [showCoverFlow, setShowCoverFlow] = createSignal(false);
  const [showLyrics, setShowLyrics] = createSignal(true);
  const [barHidden, setBarHidden] = createSignal(false);
  const [fullscreenActive, setFullscreenActive] = createSignal(false);
  const [ecoActive, setEcoActive] = createSignal(false);
  const [toast, setToast] = createSignal<string | null>(null);

  let idleTimer: number | undefined;
  let rafId: number | undefined;
  let lastTrackKey = "";

  const resetIdleTimer = () => {
    if (barHidden()) {
      setBarHidden(false);
      invoke("set_click_through", { ignore: false }).catch(() => {});
    }
    if (idleTimer) window.clearTimeout(idleTimer);
    idleTimer = window.setTimeout(() => {
      if (!showCoverFlow()) {
        setBarHidden(true);
        invoke("set_click_through", { ignore: true }).catch(() => {});
      }
    }, 3000);
  };

  const applyPalette = (p: Palette) => {
    const root = document.documentElement.style;
    root.setProperty("--luma-primary", p.primary);
    root.setProperty("--luma-secondary", p.secondary);
    root.setProperty("--luma-glow", p.glow);
  };

  const showToast = (msg: string) => {
    setToast(msg);
    window.setTimeout(() => setToast(null), 2400);
  };

  const handleTrackUpdate = async (np: NowPlaying) => {
    setNowPlaying(np);
    setPositionMs(np.positionMs);

    const key = `${np.artist.toLowerCase()}::${np.album.toLowerCase()}::${np.title.toLowerCase()}`;
    if (key === lastTrackKey) return;
    lastTrackKey = key;

    // Resolve artwork + 3-colour palette
    let resolvedPalette: Palette = {
      primary: "rgba(255,255,255,0.94)",
      secondary: "rgba(185,205,255,0.78)",
      glow: "rgba(125,170,255,0.45)",
    };

    if (np.artworkUrl) {
      try {
        const [diskPath, pal] = await invoke<[string, Palette]>("get_artwork_and_palette", {
          url: np.artworkUrl,
        });
        resolvedPalette = pal;
        applyPalette(pal);
        setArtworkSrc(diskPath ? convertFileSrc(diskPath) : np.artworkUrl);
      } catch {
        setArtworkSrc(np.artworkUrl);
      }
    } else {
      setArtworkSrc(null);
    }

    // Fetch synced lyrics
    if (settings().enableLyrics) {
      invoke<LyricsResult>("get_lyrics", {
        trackKey: key,
        title: np.title,
        artist: np.artist,
        album: np.album,
        durationMs: np.durationMs,
      })
        .then((res) => setLyrics(res))
        .catch(() => setLyrics(null));
    }

    // Sync wallpaper layer (lazy create/destroy)
    const shouldWall = settings().enableWallpaper && np.isPlaying && !fullscreenActive() && !ecoActive();
    invoke("sync_wallpaper", {
      active: shouldWall,
      np,
      palette: resolvedPalette,
    }).catch(() => {});
  };

  // Interpolate position ONLY when playing and visible (zero timers when paused)
  createEffect(() => {
    if (rafId) {
      cancelAnimationFrame(rafId);
      rafId = undefined;
    }
    const np = nowPlaying();
    if (!np || !np.isPlaying || fullscreenActive()) return;

    const tick = () => {
      const current = nowPlaying();
      if (!current || !current.isPlaying) return;
      const elapsed = Math.max(0, Date.now() - current.timestamp);
      const nextPos = current.durationMs > 0
        ? Math.min(current.durationMs, current.positionMs + elapsed)
        : current.positionMs + elapsed;
      setPositionMs(nextPos);
      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
  });

  onMount(async () => {
    resetIdleTimer();

    const s = await invoke<LumaSettings>("get_settings").catch(() => DEFAULT_SETTINGS);
    setSettings(s);
    setShowLyrics(s.enableLyrics);

    const initialNp = await invoke<NowPlaying | null>("get_now_playing").catch(() => null);
    if (initialNp) await handleTrackUpdate(initialNp);

    const unlistenNp = await listen<NowPlaying>("luma://now-playing", (e) => {
      handleTrackUpdate(e.payload);
    });
    const unlistenSettings = await listen<LumaSettings>("luma://settings-updated", (e) => {
      setSettings(e.payload);
      setShowLyrics(e.payload.enableLyrics);
    });
    const unlistenPower = await listen<{ fullscreen: boolean; onBattery: boolean }>(
      "luma://power-state",
      (e) => {
        setFullscreenActive(e.payload.fullscreen);
        const qm = settings().qualityMode;
        setEcoActive(qm === "eco" || (qm === "auto" && e.payload.onBattery));
        if (e.payload.fullscreen) {
          invoke("sync_wallpaper", { active: false, np: null, palette: null }).catch(() => {});
        }
      }
    );
    const unlistenToggle = await listen("luma://toggle-player-visibility", () => {
      resetIdleTimer();
    });
    const unlistenOpenSearch = await listen("luma://open-search", () => {
      invoke("open_search_window").catch(() => {});
    });
    const unlistenOpenSettings = await listen("luma://open-settings", () => {
      invoke("open_settings_window").catch(() => {});
    });
    const unlistenToast = await listen<string>("luma://toast", (e) => {
      showToast(e.payload);
    });

    onCleanup(() => {
      if (idleTimer) window.clearTimeout(idleTimer);
      if (rafId) cancelAnimationFrame(rafId);
      unlistenNp();
      unlistenSettings();
      unlistenPower();
      unlistenToggle();
      unlistenOpenSearch();
      unlistenOpenSettings();
      unlistenToast();
    });
  });

  const handleAdjustOffset = (deltaMs: number) => {
    const cur = lyrics();
    const np = nowPlaying();
    if (!cur || !np) return;
    const nextOffset = cur.offsetMs + deltaMs;
    setLyrics({ ...cur, offsetMs: nextOffset });
    const key = `${np.artist.toLowerCase()}::${np.album.toLowerCase()}::${np.title.toLowerCase()}`;
    invoke("set_lyrics_offset", { trackKey: key, offsetMs: nextOffset }).catch(() => {});
  };

  return (
    <Show when={!fullscreenActive() && settings().enablePlayerBar}>
      <div class="luma-stage">
        <Show when={toast()}>
          {(msg) => <div class="toast-pill glass-surface">{msg()}</div>}
        </Show>

        <CoverFlow
          artist={nowPlaying()?.artist || ""}
          visible={showCoverFlow() && settings().enableCoverFlow}
          onPlayTrack={(trackName, artistName, albumName) => {
            invoke<string>("play_in_source", {
              source: null,
              trackName,
              artistName,
              albumName,
            })
              .then((msg) => showToast(msg))
              .catch(() => {});
          }}
        />

        <SyncedLyrics
          lyrics={lyrics()}
          positionMs={positionMs()}
          visible={showLyrics() && settings().enableLyrics && !showCoverFlow()}
          onAdjustOffset={handleAdjustOffset}
        />

        <PlayerBar
          nowPlaying={nowPlaying()}
          positionMs={positionMs()}
          settings={settings()}
          artworkSrc={artworkSrc()}
          hidden={barHidden()}
          showCoverFlow={showCoverFlow()}
          showLyrics={showLyrics()}
          onSelectSource={(source: SourceKind | null, auto: boolean) => {
            invoke("select_source", { source, auto }).catch(() => {});
          }}
          onControl={(action: string, value?: number) => {
            resetIdleTimer();
            invoke("control_playback", { action, value: value ?? null }).catch(() => {});
          }}
          onToggleCoverFlow={() => {
            resetIdleTimer();
            setShowCoverFlow((v) => !v);
          }}
          onToggleLyrics={() => {
            resetIdleTimer();
            setShowLyrics((v) => !v);
          }}
          onOpenSearch={() => {
            resetIdleTimer();
            invoke("open_search_window").catch(() => {});
          }}
          onUserActivity={resetIdleTimer}
        />
      </div>
    </Show>
  );
}
