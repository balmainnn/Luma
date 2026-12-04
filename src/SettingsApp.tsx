import { createSignal, onMount, Show } from "solid-js";
import { invoke } from "@tauri-apps/api/core";
import type { LumaSettings, QualityMode, SourceKind, SystemStatus } from "./types";

export function SettingsApp() {
  const [settings, setSettings] = createSignal<LumaSettings | null>(null);
  const [status, setStatus] = createSignal<SystemStatus | null>(null);
  const [message, setMessage] = createSignal<string | null>(null);

  onMount(async () => {
    const [s, st] = await Promise.all([
      invoke<LumaSettings>("get_settings"),
      invoke<SystemStatus>("get_system_status"),
    ]);
    setSettings(s);
    setStatus(st);
  });

  const save = async (next: LumaSettings) => {
    setSettings(next);
    await invoke("update_settings", { newSettings: next });
    setMessage("Saved");
    window.setTimeout(() => setMessage(null), 1500);
  };

  return (
    <div
      style={{
        width: "100%",
        height: "100%",
        background: "#12151f",
        color: "#f2f5fc",
        padding: "20px",
        "overflow-y": "auto",
        "font-size": "13px",
      }}
    >
      <div style={{ display: "flex", "justify-content": "space-between", "align-items": "center" }}>
        <h2 style={{ margin: 0, "font-size": "18px" }}>Luma Settings</h2>
        <Show when={message()}>
          {(m) => <span style={{ color: "#7db2ff", "font-size": "12px" }}>{m()}</span>}
        </Show>
      </div>

      <Show when={settings()}>
        {(s) => (
          <div style={{ display: "flex", "flex-direction": "column", gap: "14px", "margin-top": "16px" }}>
            <section style={{ background: "rgba(255,255,255,0.05)", padding: "12px", "border-radius": "12px" }}>
              <div style={{ "font-weight": 600, "margin-bottom": "8px" }}>Music Source</div>
              <label style={{ display: "flex", "justify-content": "space-between", "margin-bottom": "6px" }}>
                <span>Auto-detect active source</span>
                <input
                  type="checkbox"
                  checked={s().autoSwitchSource}
                  onChange={(e) => save({ ...s(), autoSwitchSource: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Preferred source</span>
                <select
                  value={s().activeSource || ""}
                  onChange={(e) => {
                    const v = e.currentTarget.value as SourceKind | "";
                    save({ ...s(), activeSource: v || null });
                  }}
                >
                  <option value="">None (Auto)</option>
                  <option value="spotify">Spotify</option>
                  <option value="apple-music">Apple Music</option>
                  <option value="youtube-music">YouTube Music</option>
                </select>
              </label>
            </section>

            <section style={{ background: "rgba(255,255,255,0.05)", padding: "12px", "border-radius": "12px", display: "flex", "flex-direction": "column", gap: "8px" }}>
              <div style={{ "font-weight": 600 }}>Features</div>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Floating Player Bar</span>
                <input
                  type="checkbox"
                  checked={s().enablePlayerBar}
                  onChange={(e) => save({ ...s(), enablePlayerBar: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Glass Cover Flow</span>
                <input
                  type="checkbox"
                  checked={s().enableCoverFlow}
                  onChange={(e) => save({ ...s(), enableCoverFlow: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Synced Lyrics (LRCLIB)</span>
                <input
                  type="checkbox"
                  checked={s().enableLyrics}
                  onChange={(e) => save({ ...s(), enableLyrics: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Live Wallpaper Layer</span>
                <input
                  type="checkbox"
                  checked={s().enableWallpaper}
                  onChange={(e) => save({ ...s(), enableWallpaper: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Launch at login</span>
                <input
                  type="checkbox"
                  checked={s().launchAtLogin}
                  onChange={(e) => save({ ...s(), launchAtLogin: e.currentTarget.checked })}
                />
              </label>
              <label style={{ display: "flex", "justify-content": "space-between" }}>
                <span>Quality Mode</span>
                <select
                  value={s().qualityMode}
                  onChange={(e) => save({ ...s(), qualityMode: e.currentTarget.value as QualityMode })}
                >
                  <option value="auto">Auto (Eco on battery)</option>
                  <option value="high">High</option>
                  <option value="eco">Eco</option>
                </select>
              </label>
            </section>

            <Show when={status()}>
              {(st) => (
                <section style={{ background: "rgba(255,255,255,0.05)", padding: "12px", "border-radius": "12px", display: "flex", "flex-direction": "column", gap: "6px" }}>
                  <div style={{ "font-weight": 600 }}>YouTube Music WebExtension Bridge</div>
                  <div style={{ "font-size": "12px", opacity: 0.75 }}>
                    Status: {st().extensionConnected ? "Connected" : "Not connected"}
                  </div>
                  <div style={{ "font-size": "12px", "font-family": "monospace" }}>
                    Port: {st().wsPort}
                  </div>
                  <div style={{ "font-size": "11px", "font-family": "monospace", "word-break": "break-all", opacity: 0.85 }}>
                    Token: {st().wsToken}
                  </div>
                </section>
              )}
            </Show>

            <section style={{ display: "flex", gap: "10px" }}>
              <button
                style={{
                  flex: 1,
                  padding: "9px",
                  "border-radius": "10px",
                  border: "none",
                  background: "rgba(255,255,255,0.12)",
                  color: "#fff",
                  cursor: "pointer",
                }}
                onClick={async () => {
                  const bytes = await invoke<number>("clear_all_cache");
                  setMessage(`Cleared ${(bytes / 1024).toFixed(1)} KB`);
                }}
              >
                Clear Cache
              </button>
              <button
                style={{
                  flex: 1,
                  padding: "9px",
                  "border-radius": "10px",
                  border: "none",
                  background: "#4c7df0",
                  color: "#fff",
                  cursor: "pointer",
                }}
                onClick={async () => {
                  const res = await invoke<[string, string] | null>("check_updates");
                  setMessage(res ? `Update available: ${res[0]}` : "Up to date");
                }}
              >
                Check for Updates
              </button>
            </section>
          </div>
        )}
      </Show>
    </div>
  );
}
