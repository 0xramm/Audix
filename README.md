<p align="center"><img src="branding/logo/png/audix-icon-256.png" width="96" alt=""></p>

# Audix

Peer-to-peer voice calls and per-app audio streaming between two Windows PCs. No servers: the two PCs talk directly over UDP (Opus), normally across your own Tailscale tailnet.

## Features
- **Calls** with noise cancellation (RNNoise), auto mic level, mute, a live mirrored waveform and packet counters.
- **Hold-to-talk voice messages**: hold the mic key, release to send; the other PC plays it straight away.
- **Stream one app's audio** (Spotify, a browser, a game) to the other PC. Only that app is sent.
- **Notifications** when the other side hangs up, the call drops (heartbeat), or you missed a call.
- **Hide from screen share**: the window, and Audix's own notification popups, are excluded from capture (Zoom, Meet, Discord, OBS) and the window leaves the taskbar.
- **Starts with Windows** in the tray, ready to receive calls.

## Install
Download `Audix_x.y.z_x64-setup.exe` from [Releases](../../releases) and run it on both PCs. It installs for all users, adds a Start menu entry, allows UDP 47000 in Windows Firewall, and can be removed from **Settings → Apps** (or the uninstaller in the install folder).

## Use
1. Install Tailscale on both PCs, same tailnet.
2. Open Audix on both and pick the other machine (or type its `100.x.y.z`).
3. **Call**; the other side clicks **Accept**. Use headphones (no echo cancellation yet).
4. **Stream** tab: start audio in an app, turn it on. The peer hears it mixed with the call.

`tailscale ping <peer>` should say `via <ip>:<port>` (direct). `via DERP` means Tailscale is relaying because NAT traversal failed; it still works, with more latency.

## Dev
```
npm install
npm run tauri dev      # app
cd src-tauri && cargo test
npm run tauri build    # installer in src-tauri/target/release/bundle/nsis
```
Two instances on one PC: `set AUDIX_PORT=47001` before starting the second one, then use peer `127.0.0.1:47001` / `127.0.0.1:47000`.

Requires Windows 10 2004+ (process loopback capture). Building needs CMake (libopus is compiled statically).

## Layout
- `src-tauri/src/audio.rs`: WASAPI mic/app capture, jitter buffers, mixed playback, apps playing audio
- `src-tauri/src/net.rs`: UDP packets `[kind][seq][opus]`, call/stream/voice-message state, heartbeat
- `src-tauri/src/notify.rs`: Windows toasts, and the capture-excluded popup in privacy mode
- `src/App.tsx`, `src/Popup.tsx`: the UI
- `branding/logo/`: logo sources (SVG), exports (PNG, ICO) and the generator script
- `DESIGN.md`, `PRODUCT.md`: design system and product notes

Made by [@0xramm](https://github.com/0xramm).
