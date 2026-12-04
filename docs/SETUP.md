# Luma Setup & Development Guide

## Prerequisites

- **Node.js** 20+ (`npm`)
- **Rust** stable toolchain (`rustup`, `cargo`)
- **Windows 10/11**:
  - Microsoft Visual Studio C++ Build Tools (Desktop development with C++)
  - Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and most Windows 10 systems)
- **macOS 12+**:
  - Xcode Command Line Tools (`xcode-select --install`)
  - For universal builds: `rustup target add aarch64-apple-darwin x86_64-apple-darwin`

---

## Running in Development

```bash
npm install
npm test
npm run tauri dev
```

## Building Production Bundles

```bash
npm run build
npm run tauri build
```

Bundles are output to `src-tauri/target/release/bundle/`.

---

## Setting Up the YouTube Music WebExtension

1. Open your browser's extension page:
   - **Chrome / Edge / Brave**: `chrome://extensions` (enable **Developer mode**) → **Load unpacked** → select the `extension/` folder.
   - **Firefox**: `about:debugging#/runtime/this-firefox` → **Load Temporary Add-on** → select `extension/manifest.json`.
   - **Safari**: Convert using `xcrun safari-web-extension-converter extension/`.
2. Open **Luma Settings** (from the tray/menu bar icon) and note the **WebSocket Port** and **Session Token**.
3. Click the **Luma Bridge** extension icon in your browser, paste the port and token, and click **Connect**.
4. Open `https://music.youtube.com` and play any track.
