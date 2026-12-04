import { createMemo, Show } from "solid-js";
import type { LyricsResult } from "../types";
import { findActiveLineIndex } from "../utils/lrc";

interface SyncedLyricsProps {
  lyrics: LyricsResult | null;
  positionMs: number;
  visible: boolean;
  onAdjustOffset: (deltaMs: number) => void;
}

export function SyncedLyrics(props: SyncedLyricsProps) {
  const activeIdx = createMemo(() => {
    const res = props.lyrics;
    if (!res || !res.synced.length) return -1;
    return findActiveLineIndex(res.synced, props.positionMs + res.offsetMs);
  });

  const prevLine = () => {
    const idx = activeIdx();
    if (idx <= 0 || !props.lyrics) return "";
    return props.lyrics.synced[idx - 1]?.text || "";
  };

  const activeLine = () => {
    const idx = activeIdx();
    if (idx < 0 || !props.lyrics) return "";
    return props.lyrics.synced[idx]?.text || "♪";
  };

  const nextLine = () => {
    const idx = activeIdx();
    if (!props.lyrics) return "";
    const target = idx < 0 ? 0 : idx + 1;
    return props.lyrics.synced[target]?.text || "";
  };

  return (
    <Show when={props.visible && props.lyrics && (props.lyrics.synced.length > 0 || props.lyrics.plain)}>
      <div class="lyrics-container" aria-live="polite">
        <Show
          when={props.lyrics!.synced.length > 0}
          fallback={
            <div
              style={{
                "max-height": "120px",
                "overflow-y": "auto",
                "font-size": "13px",
                "line-height": "1.55",
                opacity: 0.85,
                "white-space": "pre-line",
              }}
            >
              {props.lyrics!.plain}
            </div>
          }
        >
          <div class="lyric-line lyric-prev">{prevLine()}</div>
          <div class="lyric-line lyric-active">{activeLine()}</div>
          <div class="lyric-line lyric-next">{nextLine()}</div>
          <div class="lyrics-offset-controls">
            <button
              class="offset-chip"
              title="Delay lyrics -100ms"
              onClick={() => props.onAdjustOffset(-100)}
            >
              -100ms
            </button>
            <span class="offset-chip">{props.lyrics!.offsetMs}ms</span>
            <button
              class="offset-chip"
              title="Advance lyrics +100ms"
              onClick={() => props.onAdjustOffset(100)}
            >
              +100ms
            </button>
          </div>
        </Show>
      </div>
    </Show>
  );
}
