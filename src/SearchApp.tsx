import { createSignal, For, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import { emit } from "@tauri-apps/api/event";
import type { SearchResults } from "./types";

export function SearchApp() {
  const [query, setQuery] = createSignal("");
  const [results, setResults] = createSignal<SearchResults>({ tracks: [], albums: [] });
  const [loading, setLoading] = createSignal(false);
  const [selectedIdx, setSelectedIdx] = createSignal(0);

  let inputRef: HTMLInputElement | undefined;
  let debounce: number | undefined;

  onMount(() => {
    inputRef?.focus();
  });

  const runSearch = (q: string) => {
    setQuery(q);
    if (debounce) window.clearTimeout(debounce);
    if (!q.trim()) {
      setResults({ tracks: [], albums: [] });
      return;
    }
    debounce = window.setTimeout(async () => {
      setLoading(true);
      try {
        const res = await invoke<SearchResults>("search_music", { query: q });
        setResults(res);
        setSelectedIdx(0);
      } catch {
        setResults({ tracks: [], albums: [] });
      } finally {
        setLoading(false);
      }
    }, 220);
  };

  const playTrack = async (trackName: string, artistName: string, albumName: string) => {
    try {
      const msg = await invoke<string>("play_in_source", {
        source: null,
        trackName,
        artistName,
        albumName,
      });
      await emit("luma://toast", msg);
    } catch {
      // ignore
    }
    invoke("close_search_window").catch(() => {});
  };

  return (
    <div
      style={{
        width: "100%",
        height: "100%",
        padding: "16px",
        display: "flex",
        "flex-direction": "column",
      }}
      onKeyDown={(e) => {
        const tracks = results().tracks;
        if (e.key === "Escape") {
          invoke("close_search_window").catch(() => {});
        } else if (e.key === "ArrowDown" && tracks.length) {
          e.preventDefault();
          setSelectedIdx((i) => Math.min(tracks.length - 1, i + 1));
        } else if (e.key === "ArrowUp" && tracks.length) {
          e.preventDefault();
          setSelectedIdx((i) => Math.max(0, i - 1));
        } else if (e.key === "Enter" && tracks[selectedIdx()]) {
          const t = tracks[selectedIdx()];
          playTrack(t.trackName, t.artistName, t.collectionName);
        }
      }}
    >
      <div
        class="glass-surface"
        style={{
          "border-radius": "20px",
          padding: "14px",
          display: "flex",
          "flex-direction": "column",
          gap: "10px",
          height: "100%",
        }}
      >
        <input
          ref={inputRef}
          type="text"
          placeholder="Search songs, artists, or albums…"
          value={query()}
          onInput={(e) => runSearch(e.currentTarget.value)}
          style={{
            width: "100%",
            padding: "11px 14px",
            "border-radius": "12px",
            border: "1px solid rgba(255,255,255,0.16)",
            background: "rgba(255,255,255,0.08)",
            color: "var(--luma-text)",
            "font-size": "15px",
            outline: "none",
          }}
        />

        <Show when={loading()}>
          <div style={{ "font-size": "12px", opacity: 0.65, padding: "4px 6px" }}>Searching…</div>
        </Show>

        <div style={{ flex: 1, "overflow-y": "auto", display: "flex", "flex-direction": "column", gap: "4px" }}>
          <For each={results().tracks}>
            {(t, idx) => (
              <button
                class="tracklist-row"
                style={{
                  background: idx() === selectedIdx() ? "rgba(255,255,255,0.16)" : "transparent",
                  gap: "10px",
                }}
                onClick={() => playTrack(t.trackName, t.artistName, t.collectionName)}
              >
                <div style={{ display: "flex", "align-items": "center", gap: "10px", overflow: "hidden" }}>
                  <img
                    src={t.artworkUrl}
                    alt=""
                    style={{ width: "36px", height: "36px", "border-radius": "8px", "object-fit": "cover" }}
                  />
                  <div style={{ overflow: "hidden" }}>
                    <div style={{ "font-weight": 600, "white-space": "nowrap", overflow: "hidden", "text-overflow": "ellipsis" }}>
                      {t.trackName}
                    </div>
                    <div style={{ "font-size": "11px", opacity: 0.65 }}>
                      {t.artistName} • {t.collectionName}
                    </div>
                  </div>
                </div>
                <span style={{ opacity: 0.6, "font-size": "11px" }}>Play ↗</span>
              </button>
            )}
          </For>
        </div>
      </div>
    </div>
  );
}
