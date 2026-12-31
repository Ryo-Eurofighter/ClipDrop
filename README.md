# ClipDrop

Instant, local-first delivery of game clips and screenshots from **Windows** straight into a dedicated album in your **Android** gallery — no cloud, no accounts, no compression.

## Why ClipDrop?

- **Zero compression** — streams original `.mp4`, `.png`, `.jpg`, `.webp` files bit-for-bit over your local Wi-Fi or VPN.
- **One clean album on Android** — everything lands in `DCIM/ClipDrop` so your gallery stays tidy and easy to wipe in one tap.
- **Built-in ClipDrop Gallery** — preview videos & screenshots, share directly to messengers, or batch-delete old highlights.
- **Ultra-lightweight native Windows app** — written in **Rust (`eframe`/`egui`)**, no browser, no Electron, no WebView2. Minimizes cleanly to the system tray.
- **Multi-folder watching** — pick multiple folders at once via native Windows dialog (NVIDIA ShadowPlay, OBS, Steam, ShareX, etc.), plus one-click auto-detect.
- **Auto-discovery + PIN security** — finds phones on your LAN automatically via UDP broadcast, with a 6-digit PIN protecting uploads.
- **No external dependencies** — no KDE Connect, no cloud servers, no FFmpeg required.

## Architecture

```
clipdrop/
├── desktop/      # Windows agent (Rust) — tray icon, folder watcher, UDP discovery, HTTP streamer, local web UI
├── android/      # Android app (Kotlin + Jetpack Compose) — HTTP receiver, MediaStore DCIM/ClipDrop, gallery viewer
├── PROTOCOL.md   # Open ClipDrop v1 LAN protocol
└── .github/      # Automated GitHub Actions builds (Windows .exe + Android .apk)
```

## Quick Start

### 1. Android
1. Download the latest `clipdrop-android.apk` from **Releases** (or build via GitHub Actions).
2. Install on your phone, open **ClipDrop**, and grant media/notification permissions.
3. Turn on the **Receiver** toggle — your phone displays its IP address, port (`48765`), and **6-digit PIN**.

> Tip: disable battery optimization for ClipDrop in Android settings so the background receiver stays active during gaming sessions.

### 2. Windows
1. Download `clipdrop-windows.exe` from **Releases** (or build from source with `cargo build --release`).
2. Run it — ClipDrop opens as a native dark desktop app (close minimizes it to the system tray).
3. Click **+ Add Folders...** to pick one or multiple folders at once (NVIDIA ShadowPlay, OBS, ShareX, etc.), or hit **Auto-detect**.
4. Click **Scan LAN** (or enter your phone's IP manually), enter the **6-digit PIN**, and hit **Save**.
5. Save a clip or screenshot — it streams straight to `DCIM/ClipDrop` on your phone within seconds.

## Building from Source

### Desktop (Rust)
```bash
cd desktop
cargo build --release
```
Binary: `desktop/target/release/clipdrop.exe`

### Android (Kotlin + Jetpack Compose)
The easiest way is the included GitHub Actions workflow (`.github/workflows/build.yml`), which builds both `clipdrop.exe` and `app-debug.apk` on every push.

To build locally (requires JDK 17+ and Android SDK):
```bash
cd android
./gradlew assembleDebug
```

## License

[MIT](LICENSE)
