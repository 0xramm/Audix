# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

## Users
Two friends on their own Windows PCs, joined on one Tailscale tailnet. Casual use: talking, hanging out, gaming, listening to the same music. Audix sits in the tray all day and is opened to call the other person or share an app's audio.

## Product Purpose
Peer-to-peer voice calls and per-app audio streaming between two Windows PCs, with no servers in between. Success: one click to call the friend, one switch to share an app's sound, and calls that ring even when the window is closed.

## Positioning
Direct UDP (Opus) between the two machines over the user's own tailnet; nothing is relayed through a service, and only the one app the user turns on is streamed.

## Operating Context
- Desktop app (Tauri, WebView2) in a compact window, about 400×680; starts with Windows hidden in the tray and rings via a Windows toast.
- Used alongside games, browsers and screen-sharing tools; the window can hide itself from screen capture.
- Tailscale lists the machines; a manual IP is the fallback.

## Capabilities and Constraints
- Call states: idle, outgoing (ringing), incoming, active (mute, hang up, timer, packet counts, "no audio arriving" warning).
- Stream: list of apps playing audio; turn one on to stream it to the selected machine; shows what is being sent and received.
- Settings: mic/output device, noise cancellation (RNNoise), auto mic level, mic boost, voice and stream volume, hide from screen share, start with Windows.
- Ping a machine; direct vs relay (DERP) connection status.
- Chat was deliberately removed; the core is calling and streaming.
- Must stay a compact window (user commitment).

## Brand Commitments
- Name: Audix.
- Colour: purple and lime, on a light, white-based ground (user-specified). No dark theme.

## Evidence on Hand
No logo artwork beyond the app icon in `src-tauri/icons/`. No testimonials, metrics or screenshots; none should be invented.

## Product Principles
- Calling the friend is the first thing on screen and one click away.
- State is always legible: who, connected how, in a call or not, what is being shared.
- Private by default; the copy says plainly what leaves the PC.
- A small utility, not a dashboard: nothing on screen that doesn't serve call or stream.
