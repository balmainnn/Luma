import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { MotionPayload } from "./types";

export function WallpaperApp() {
  const [payload, setPayload] = createSignal<MotionPayload | null>(null);
  const [visible, setVisible] = createSignal(false);

  const applyPayload = (p: MotionPayload | null) => {
    if (!p || p.kind === "none") {
      setVisible(false);
      return;
    }
    setPayload(p);
    requestAnimationFrame(() => setVisible(true));
  };

  onMount(async () => {
    const initial = await invoke<MotionPayload | null>("get_last_motion").catch(() => null);
    if (initial) applyPayload(initial);

    const unlisten = await listen<MotionPayload>("luma://wallpaper-payload", (e) => {
      applyPayload(e.payload);
    });
    onCleanup(() => unlisten());
  });

  return (
    <div
      style={{
        width: "100vw",
        height: "100vh",
        position: "relative",
        overflow: "hidden",
        opacity: visible() ? 1 : 0,
        filter: visible() ? "blur(0px)" : "blur(12px)",
        transition: visible()
          ? "opacity 1200ms ease, filter 1200ms ease"
          : "opacity 1800ms ease, filter 1800ms ease",
        background: payload()?.palette.glow || "#0b0d14",
      }}
    >
      <Show when={payload()?.kind === "youtube" && payload()?.youtubeVideoId}>
        <iframe
          src={`https://www.youtube-nocookie.com/embed/${payload()!.youtubeVideoId}?autoplay=1&mute=1&controls=0&loop=1&playlist=${payload()!.youtubeVideoId}&modestbranding=1&rel=0`}
          allow="autoplay; encrypted-media"
          style={{
            position: "absolute",
            inset: "-6%",
            width: "112%",
            height: "112%",
            border: "none",
            "pointer-events": "none",
          }}
        />
      </Show>

      <Show when={payload()?.kind === "local" && payload()?.localVideoPath}>
        <video
          src={convertFileSrc(payload()!.localVideoPath!)}
          autoplay
          muted
          loop
          playsinline
          style={{
            width: "100%",
            height: "100%",
            "object-fit": "cover",
          }}
        />
      </Show>

      <Show when={payload()?.kind === "kenburns" && payload()?.artworkUrl}>
        <div
          style={{
            position: "absolute",
            inset: 0,
            background: `radial-gradient(circle at 30% 30%, ${payload()!.palette.glow}, #0a0c12 80%)`,
          }}
        />
        <img
          src={payload()!.artworkUrl!}
          alt=""
          style={{
            position: "absolute",
            inset: "-8%",
            width: "116%",
            height: "116%",
            "object-fit": "cover",
            opacity: 0.55,
            filter: "blur(36px) saturate(1.5)",
            animation: "luma-kenburns 28s ease-in-out infinite alternate",
          }}
        />
      </Show>

      <style>{`
        @keyframes luma-kenburns {
          0% { transform: scale(1) translate3d(0, 0, 0); }
          100% { transform: scale(1.09) translate3d(-2%, -1.5%, 0); }
        }
      `}</style>
    </div>
  );
}
