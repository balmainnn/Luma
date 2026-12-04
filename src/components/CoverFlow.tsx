import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import type { AlbumSummary, AlbumTrack } from "../types";

interface CoverFlowProps {
  artist: string;
  visible: boolean;
  onPlayTrack: (trackName: string, artistName: string, albumName: string) => void;
}

export function CoverFlow(props: CoverFlowProps) {
  const [albums, setAlbums] = createSignal<AlbumSummary[]>([]);
  const [activeIndex, setActiveIndex] = createSignal(0);
  const [openAlbum, setOpenAlbum] = createSignal<AlbumSummary | null>(null);
  const [tracks, setTracks] = createSignal<AlbumTrack[]>([]);
  const [loadingTracks, setLoadingTracks] = createSignal(false);

  let dragStartX: number | null = null;

  createEffect(() => {
    const artist = props.artist.trim();
    if (!props.visible || !artist) return;
    setOpenAlbum(null);
    invoke<AlbumSummary[]>("get_artist_albums", { artist })
      .then((res) => {
        setAlbums(res);
        setActiveIndex(Math.floor(res.length / 2));
      })
      .catch(() => setAlbums([]));
  });

  // Virtualize to +/- 5 items around activeIndex
  const visibleItems = createMemo(() => {
    const list = albums();
    const center = activeIndex();
    const start = Math.max(0, center - 5);
    const end = Math.min(list.length - 1, center + 5);
    const out: { album: AlbumSummary; index: number; offset: number }[] = [];
    for (let i = start; i <= end; i++) {
      out.push({ album: list[i], index: i, offset: i - center });
    }
    return out;
  });

  const step = (delta: number) => {
    const len = albums().length;
    if (!len) return;
    setActiveIndex((i) => Math.max(0, Math.min(len - 1, i + delta)));
  };

  const openAlbumTracks = async (album: AlbumSummary) => {
    setOpenAlbum(album);
    setLoadingTracks(true);
    try {
      const list = await invoke<AlbumTrack[]>("get_album_tracks", {
        collectionId: album.collectionId,
      });
      setTracks(list);
    } catch {
      setTracks([]);
    } finally {
      setLoadingTracks(false);
    }
  };

  return (
    <Show when={props.visible && albums().length > 0}>
      <div
        class="coverflow-shell"
        tabIndex={0}
        aria-label="Artist album cover flow"
        onKeyDown={(e) => {
          if (e.key === "ArrowLeft") step(-1);
          else if (e.key === "ArrowRight") step(1);
          else if (e.key === "Escape") setOpenAlbum(null);
          else if (e.key === "Enter" && !openAlbum()) {
            const cur = albums()[activeIndex()];
            if (cur) openAlbumTracks(cur);
          }
        }}
        onWheel={(e) => {
          if (openAlbum()) return;
          if (Math.abs(e.deltaY) > 10 || Math.abs(e.deltaX) > 10) {
            step(e.deltaY + e.deltaX > 0 ? 1 : -1);
          }
        }}
        onPointerDown={(e) => {
          dragStartX = e.clientX;
        }}
        onPointerUp={(e) => {
          if (dragStartX === null) return;
          const dx = e.clientX - dragStartX;
          dragStartX = null;
          if (Math.abs(dx) > 36) step(dx < 0 ? 1 : -1);
        }}
      >
        <Show
          when={!openAlbum()}
          fallback={
            <div class="coverflow-tracklist glass-surface">
              <div style={{ display: "flex", "justify-content": "space-between", "align-items": "center" }}>
                <strong style={{ "font-size": "13px" }}>{openAlbum()?.collectionName}</strong>
                <button class="offset-chip" onClick={() => setOpenAlbum(null)}>
                  ← Back
                </button>
              </div>
              <Show when={!loadingTracks()} fallback={<div style={{ "font-size": "12px", opacity: 0.7 }}>Loading tracks…</div>}>
                <div class="tracklist-scroll">
                  <For each={tracks()}>
                    {(t) => (
                      <button
                        class="tracklist-row"
                        onClick={() =>
                          props.onPlayTrack(t.trackName, t.artistName, t.collectionName)
                        }
                      >
                        <span>
                          {t.trackNumber}. {t.trackName}
                        </span>
                        <span style={{ opacity: 0.6 }}>▶</span>
                      </button>
                    )}
                  </For>
                </div>
              </Show>
            </div>
          }
        >
          <div class="coverflow-track">
            <For each={visibleItems()}>
              {({ album, index, offset }) => {
                const abs = Math.abs(offset);
                const translateX = offset * 112;
                const translateZ = abs === 0 ? 40 : -90 - abs * 36;
                const rotateY = offset === 0 ? 0 : offset > 0 ? -55 : 55;
                const opacity = Math.max(0.25, 1 - abs * 0.16);
                return (
                  <div
                    class="coverflow-card glass-surface"
                    style={{
                      transform: `translateX(${translateX}px) translateZ(${translateZ}px) rotateY(${rotateY}deg)`,
                      opacity,
                      "z-index": 20 - abs,
                    }}
                    onClick={() => {
                      if (index === activeIndex()) {
                        openAlbumTracks(album);
                      } else {
                        setActiveIndex(index);
                      }
                    }}
                  >
                    <img src={album.artworkUrl} alt={album.collectionName} loading="lazy" />
                  </div>
                );
              }}
            </For>
          </div>
          <div class="coverflow-caption">{albums()[activeIndex()]?.collectionName}</div>
        </Show>
      </div>
    </Show>
  );
}
