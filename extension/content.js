(() => {
  let lastKey = "";
  let debounceTimer = null;

  function readState() {
    const video = document.querySelector("video");
    const meta = navigator.mediaSession?.metadata;
    const titleEl = document.querySelector("ytmusic-player-bar .title");
    const bylineEl = document.querySelector("ytmusic-player-bar .byline");

    const title = meta?.title || titleEl?.textContent?.trim() || "";
    const artist =
      meta?.artist ||
      bylineEl?.textContent?.split("•")[0]?.trim() ||
      "";
    const album = meta?.album || "";
    const artwork =
      meta?.artwork?.[meta.artwork.length - 1]?.src ||
      document.querySelector("ytmusic-player-bar img.image")?.src ||
      null;

    if (!title) return null;

    const positionMs = video ? Math.max(0, Math.round(video.currentTime * 1000)) : 0;
    const durationMs =
      video && Number.isFinite(video.duration)
        ? Math.max(0, Math.round(video.duration * 1000))
        : 0;
    const isPlaying = video ? !video.paused && !video.ended : false;

    return {
      type: "nowPlaying",
      title,
      artist,
      album,
      artworkUrl: artwork,
      positionMs,
      durationMs,
      isPlaying,
      timestamp: Date.now(),
    };
  }

  function pushUpdate(force = false) {
    const state = readState();
    if (!state) return;
    const key = `${state.title}|${state.artist}|${state.isPlaying}|${Math.floor(state.positionMs / 1000)}`;
    if (!force && key === lastKey) return;
    lastKey = key;
    chrome.runtime.sendMessage({ kind: "luma_now_playing", payload: state }).catch(() => {});
  }

  function schedulePush(force = false) {
    if (debounceTimer) clearTimeout(debounceTimer);
    debounceTimer = setTimeout(() => pushUpdate(force), 80);
  }

  function attachVideoListeners() {
    const video = document.querySelector("video");
    if (!video || video.dataset.lumaAttached) return;
    video.dataset.lumaAttached = "1";
    for (const ev of ["play", "pause", "seeked", "loadedmetadata", "durationchange"]) {
      video.addEventListener(ev, () => schedulePush(true), { passive: true });
    }
    schedulePush(true);
  }

  const observer = new MutationObserver(() => {
    attachVideoListeners();
    schedulePush(false);
  });

  observer.observe(document.body, { childList: true, subtree: true });
  attachVideoListeners();

  chrome.runtime.onMessage.addListener((msg) => {
    if (msg?.kind !== "luma_command") return;
    const cmd = msg.payload;
    const video = document.querySelector("video");

    if (cmd.type === "control") {
      if (cmd.action === "playPause") {
        document.querySelector("ytmusic-player-bar #play-pause-button")?.click();
      } else if (cmd.action === "next") {
        document.querySelector("ytmusic-player-bar .next-button")?.click();
      } else if (cmd.action === "previous") {
        document.querySelector("ytmusic-player-bar .previous-button")?.click();
      } else if (cmd.action === "seek" && video && typeof cmd.positionMs === "number") {
        video.currentTime = cmd.positionMs / 1000;
        schedulePush(true);
      } else if (cmd.action === "volume" && video && typeof cmd.volume === "number") {
        video.volume = Math.max(0, Math.min(1, cmd.volume));
      }
    } else if (cmd.type === "playQuery" && cmd.url) {
      window.location.href = cmd.url;
    }
  });
})();
