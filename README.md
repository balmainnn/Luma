# Luma

> A completely free, open-source (MIT), no-account, no-telemetry aesthetic music companion for **macOS 12+ (Apple Silicon + Intel)** and **Windows 10/11**.

Luma follows whatever is playing on your desktop — **Spotify**, **Apple Music**, or **YouTube Music** — and turns your screen into a frosted-glass player, a 3D cover flow, time-synced desktop lyrics, and a dynamic live wallpaper.

---

## Features

- **Event-Driven NowPlaying Engine**:
  - **Windows 10/11**: Native `GlobalSystemMediaTransportControlsSessionManager` (GSMTC) via `windows-rs` (zero polling).
  - **macOS 12+**: Distributed notifications (`com.spotify.client.PlaybackStateChanged`, `com.apple.Music.playerInfo`) + AppleScript position/control (never uses private `MediaRemote`).
  - **YouTube Music**: Lightweight MV3 WebExtension (`extension/`) reading the Media Session API over a localhost-only WebSocket with a per-session token handshake.
- **Floating Glass Player Bar**: Slim ~72px pill docked bottom-centre, auto-fades after 3s of mouse inactivity, click-through when hidden, never steals focus, skips Alt-Tab/Dock/taskbar, hides automatically when a fullscreen app is active.
- **3D Glass Cover Flow**: Virtualized (`±5` items) frosted-glass album carousel with spring physics, inertial scroll/drag/keyboard navigation, and inline album tracklists via the free iTunes Search/Lookup API.
- **Spotlight Search (`Ctrl/Cmd+Shift+Space`)**: Search tracks and albums and dispatch playback directly inside your active source app (Spotify URI, Apple Music link/AppleScript, or YouTube Music tab).
- **Time-Synced Lyrics**: Fetched from [LRCLIB](https://lrclib.net) (no API key), cached locally in SQLite, binary-searched per frame with per-song `±` offset controls.
- **Live Wallpaper Layer**: Click-through window pinned below desktop icons (`WorkerW` on Windows, `kCGDesktopWindowLevel` on macOS) supporting YouTube embeds, local video loops, or a Ken-Burns + blurred-colour fallback. Destroyed completely when unused.
- **Dynamic Palette & Eco Mode**: Extracts a 3-colour palette from 64×64 downscaled artwork off-main-thread, respects reduced motion and system light/dark mode, and auto-switches to Eco Mode on battery.

---

## Privacy & Network Calls

- **Zero accounts, zero analytics, zero ads, zero telemetry.**
- The only external network calls Luma ever makes are:
  1. **iTunes Search / Lookup API** (`itunes.apple.com`) for album art, discographies, and search.
  2. **LRCLIB** (`lrclib.net`) for synced/plain lyrics.
  3. **Optional YouTube IFrame embed** (`youtube-nocookie.com`) when a YouTube video wallpaper is active.
  4. **Opt-in GitHub Releases check** (`api.github.com`) only when you click *Check for Updates* in Settings.
- All local caches (WebP artwork LRU capped at 64 MB, SQLite lyrics DB, settings) live in your OS app-data folder and can be wiped anytime with **Clear Cache** in Settings.

---

## Installing Unsigned Builds

Luma releases are built transparently via GitHub Actions and are currently unsigned:

- **macOS**: Download the `.dmg`, drag **Luma.app** to Applications, then **Right-Click (or Control-Click) → Open** → click **Open** in the Gatekeeper dialog.
- **Windows**: Download the `.msi` or `.exe` installer. If Windows SmartScreen appears, click **More info** → **Run anyway**.

Verify downloads against `SHA256SUMS` attached to each GitHub Release.

---

## Development & Setup

See [docs/SETUP.md](docs/SETUP.md) for prerequisites, building from source, and installing the YouTube Music browser extension.

## License

[MIT](LICENSE)
