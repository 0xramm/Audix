---
name: Audix
description: Peer-to-peer calls and app-audio sharing between two PCs, held in one frosted grape panel on a white ground.
colors:
  grape: "#7a3fe0"
  grape-deep: "#5a28b8"
  grape-ink: "#2a1650"
  lime: "#c8f542"
  lime-ink: "#2b3a00"
  lilac-wave: "#b89bff"
  red: "#e5484d"
  ink: "#1a1230"
  window-ink: "#150d2a"
  muted: "#625878"
  white: "#ffffff"
  lilac: "#f3edfc"
  lilac-line: "#e4daf6"
  plastic-rim: "#4a1ea8"
  plastic-live-centre: "#8159dc"
  plastic-live-mid: "#5d31c2"
  plastic-face-text: "#d9cbff"
  danger-top: "#ef5a5f"
  danger-bottom: "#d93c43"
  danger-hover: "#ec5a5f"
  danger-hover-top: "#f2686d"
  light-close: "#ff5f57"
  light-minimize: "#febc2e"
  light-maximize: "#28c840"
  light-inactive: "#dcd6e6"
  mask: "#000"
  shadow-housing-10: "rgb(30 8 80 / .1)"
  shadow-housing-13: "rgb(30 8 80 / .13)"
  shadow-housing-25: "rgb(30 8 80 / .25)"
  shadow-housing-35: "rgb(30 8 80 / .35)"
  shadow-drop: "rgb(20 6 50 / .5)"
  shadow-black-18: "rgb(0 0 0 / .18)"
  shadow-black-40: "rgb(0 0 0 / .4)"
  shadow-black-55: "rgb(0 0 0 / .55)"
typography:
  display:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "30px"
    fontWeight: 680
    lineHeight: 1.15
    letterSpacing: "-0.025em"
  headline:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "24px"
    fontWeight: 680
    letterSpacing: "-0.02em"
  deck-title:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "18px"
    fontWeight: 680
    letterSpacing: "-0.015em"
  title:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 650
  body:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "13.5px"
    fontWeight: 450
    lineHeight: 1.45
  body-small:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 450
  label:
    fontFamily: "Onest Variable, Segoe UI, system-ui, sans-serif"
    fontSize: "11.5px"
    fontWeight: 600
  numeric:
    fontFamily: "Martian Mono Variable, ui-monospace, monospace"
    fontSize: "13px"
    fontWeight: 500
    letterSpacing: "0"
    fontFeature: "tnum"
rounded:
  key: "10px"
  scrollbar: "10px"
  field: "11px"
  tab: "12px"
  row: "14px"
  notice: "16px"
  card: "16px"
  housing: "18px"
  inset-card: "20px"
  popup: "22px"
  panel: "26px"
  dialog: "28px"
  pill: "99px"
spacing:
  hairline: "2px"
  xs: "6px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  gutter: "12px"
components:
  button-primary:
    backgroundColor: "{colors.white}"
    textColor: "{colors.grape-deep}"
    typography: "{typography.body}"
    rounded: "{rounded.pill}"
    height: "46px"
    padding: "0 18px"
  button-danger:
    backgroundColor: "{colors.red}"
    textColor: "{colors.white}"
    rounded: "{rounded.pill}"
    height: "46px"
    padding: "0 18px"
  button-glass-on:
    backgroundColor: "{colors.lime}"
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    height: "46px"
  button-ghost:
    backgroundColor: "{colors.white}"
    textColor: "{colors.grape-deep}"
    rounded: "{rounded.pill}"
    height: "32px"
    padding: "0 13px"
  button-ghost-hover:
    backgroundColor: "{colors.lilac}"
  icon-button:
    textColor: "{colors.grape-deep}"
    rounded: "{rounded.pill}"
    size: "36px"
  icon-button-hover:
    backgroundColor: "{colors.lilac}"
  list-row:
    textColor: "{colors.ink}"
    rounded: "{rounded.row}"
    padding: "8px 12px"
    height: "52px"
  list-row-selected:
    backgroundColor: "{colors.lilac}"
  tag-live:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.lime}"
    typography: "{typography.label}"
    rounded: "{rounded.pill}"
    height: "22px"
    padding: "0 9px"
  settings-group:
    backgroundColor: "{colors.lilac}"
    rounded: "{rounded.card}"
    padding: "14px"
  select-field:
    backgroundColor: "{colors.white}"
    textColor: "{colors.ink}"
    rounded: "{rounded.field}"
    height: "38px"
    padding: "0 34px 0 12px"
  ip-input:
    backgroundColor: "{colors.lilac}"
    rounded: "{rounded.pill}"
    padding: "4px 4px 4px 14px"
  toast:
    backgroundColor: "{colors.ink}"
    textColor: "{colors.white}"
    rounded: "{rounded.card}"
    padding: "8px 8px 8px 14px"
---

# Design System: Audix

## Overview

**Creative North Star: "Atomic Purple"**

Audix is a small tray utility built like a 1998-2000 translucent console: a white ground, and on it one frosted grape plastic panel you can see into. The panel holds the call. Inside it, a deep ink window shows the line as live waveforms, lime for you and lilac for the friend, mirrored around a centre rule. Everything outside the panel stays on plain white and soft lilac so the plastic is the only object with mass.

The window is compact (400x680, minimum 360x520) and light only. Density is that of a phone utility: one large name, short rows, pill controls, a three-tab foot. Colour carries state, not decoration: lime means something is live right now, grape means a setting or an available path, red means ending something.

**Key Characteristics:**
- One translucent grape panel per view (the stage, the incoming-call ring, the live stream card, the call bar), never a second competing object.
- Two plies only on the white ground: white and lilac.
- Lime is reserved for what is live: your waveform, the call timer, live tags, live switches, the tab dot.
- States are marks: filled lime dot = live, grape hairline ring = available, filled grape = setting on, faint ring = idle, struck name = offline.
- Onest for every word, Martian Mono only for numbers.
- Controls on the panel are moulded keys: inset bevel plus a soft drop, pressing down 1px.

## Colors

A purple-and-lime console palette on white: grape for structure and settings, lime strictly for liveness, lilac as the only second surface.

### Primary
- **Console Grape** (`grape`): the plastic's identity and every "on" setting: checked switches, slider fill and thumb ring, focus outline, caret and accent colour, available-mark rings.
- **Deep Grape** (`grape-deep`): grape as text on white: primary key labels, ghost buttons, icon buttons, the active tab, the select chevron.
- **Grape Ink** (`grape-ink`): the live panel tint family; the panel darkens toward this range when a call or stream is live.

### Secondary
- **Live Lime** (`lime`): only what is live. Your waveform, the call timer text, `Live` and `On call` tag text, the live switch track, the pending-call tab dot, text selection.
- **Lime Ink** (`lime-ink`): the dark bevel line under lime-filled keys.
- **Wave Lilac** (`lilac-wave`): the friend's waveform and their live window label.

### Tertiary
- **Hang-up Red** (`red`): ending or declining only: hang up, cancel, decline. Warnings inside the panel use a dark red (#8a1520) on near-white.

### Neutral
- **Console Ink** (`ink`): body text, tag and toast fill, the dark ring around lime marks.
- **Window Ink** (`window-ink`): the recessed waveform window inside the panel.
- **Muted Plum** (`muted`): secondary text, hints, inactive tabs, struck offline names (6.4:1 on white, 5.6:1 on lilac).
- **White** (`white`): the ground and the primary key face.
- **Lilac Ply** (`lilac`): the second ply: selected rows, settings groups, notices, the IP field, hover fills.
- **Lilac Line** (`lilac-line`): the tab-bar rule, select borders, ghost-button inset stroke, scrollbar thumb.

### Named Rules
**Concentric Corners.** Anything sitting in a padded container's corner takes radius = container radius minus padding, so the gap is equal on every side. The inner key radius is 10px, and containers are sized to it: panel/deck 26 = 10 + 16, dialog 28 = 10 + 18, popup 22 = 10 + 12, inset card 20 = 10 + 10, notice 16 = 10 + 6, housing wall 18 = 26 - 8. Pill-in-pill (call bar, IP field) stays fully round.


**The Lime Means Live Rule.** Lime appears only on something that is sending or receiving right now, or a call waiting to be answered. A setting that is merely on is grape.

**The Two Plies Rule.** Off the panel there are two surfaces, white and lilac. No third grey, no card shadows on white.

## Typography

**Display Font:** Onest Variable (with Segoe UI, system-ui)
**Label/Mono Font:** Martian Mono Variable (with ui-monospace), numbers only

**Character:** A friendly, slightly rounded grotesque used at fine-grained weights (450, 600, 650, 680), with a wide mono reserved for the timer, packet counts and slider readouts so numbers sit still as they change.

### Hierarchy
- **Display** (680, 30px, 1.15, -0.025em): the friend's name on the panel, the one large text per view. Drops to 24px at short window heights.
- **Headline** (680, 24px, -0.02em): the caller's name in the incoming-call ring.
- **Title** (650, 13px): list group heads and settings group titles. Hierarchy comes from scale contrast against the display, not from more sizes.
- **Body** (450, 13.5px, 1.45): rows, buttons (600), settings labels (600).
- **Body Small** (450, 12-12.5px): row secondary lines, hints, status line, notices.
- **Label** (600, 11-11.5px): tab labels, tags, window labels.
- **Numeric** (Martian Mono 500, 13px, tabular): timer, ping ms, packet counts, slider outputs.

### Named Rules
**The Mono Is For Numbers Rule.** Martian Mono sets digits only. Words, even inside the timer pill when it shows text, stay in Onest.

## Layout

A single column, max 560px, inside a fixed-height window that never scrolls the page; only the content region between the panel and the tab bar scrolls. The panel sits 12px from the window edges; white-ground content is padded 14px 16px 20px. Rows are at least 52px tall with 2px between them; groups use 16px internal gaps. The tab bar is a three-column grid under a 1px lilac-line rule.

At window heights of 580px or less the panel compacts (12px/14px padding, 24px name, 36px idle window with labels hidden, 42px keys) so the machine list stays in view. Long names truncate with an ellipsis everywhere except the incoming ring, which wraps.

## Elevation & Depth

Depth lives in one place: the translucent grape plastic. The white ground is flat; lilac surfaces carry no shadow. The plastic is built from a radial density gradient (lighter centre, denser rim), a top sheen, inset bevel highlights and shadows, faint vertical moulding ribs seen through the front ply, and one soft purple drop below. The waveform window is recessed into it with an inner shadow and a double rim.

### Shadow Vocabulary
- **Plastic panel** (`inset 0 1.5px 0 rgb(255 255 255 / .78), inset 0 0 0 1px rgb(255 255 255 / .2), inset 0 -2px 0 rgb(30 8 80 / .42), inset 0 -22px 36px rgb(40 12 96 / .32), 0 16px 30px -12px rgb(70 30 150 / .55)`): stage, ring, live card, call bar.
- **Recessed window** (`inset 0 2px 10px rgb(0 0 0 / .7), 0 0 0 4px rgb(36 12 88 / .5), 0 0 0 5px rgb(255 255 255 / .3)`): the waveform window.
- **Moulded key** (`inset 0 -2px 0 <tint / .2-.3>, 0 7px 16px -7px <tint / .6>`): keys on the panel; halves on press.
- **Floating toast** (`0 12px 30px -8px rgb(26 18 48 / .5)`): the error toast, the only lifted object on white.

### Named Rules
**The Moulded Not Stamped Rule.** Keys are moulded: inset bevel plus a soft, blurred drop. Never a hard offset shadow.

## Shapes

Everything is rounded and pill-forward. The panel uses 26px corners, cards and groups 16px, rows 14px, tab hits 12px, selects 11px, and every button, tag, field, switch and timer is a full pill (99px). Marks and icon buttons are circles. Icons are 1.9px-stroke round-cap line icons at 14-19px.

## Components

### Buttons
Moulded keys with a 1px press.
- **Shape:** full pill, 46px tall on the panel, 32px small.
- **Primary:** white-to-lilac face, deep grape label (Accept, Call).
- **Danger:** red gradient face, white label (Hang up, Decline, Cancel).
- **Glass:** translucent white face on the panel, white label (Mute); turns lime with ink label when engaged.
- **Ghost:** white face, deep grape label, lilac-line inset stroke; lilac on hover. Used on white (Use, Retry).
- **Icon buttons:** 36px or 32px circles, deep grape glyph, lilac hover, scale .92 on press; on the panel they take a white tint, lime when on.

### Chips (Tags)
- **Style:** 22px ink pill with lime label for `Live` and `On call`; a pending variant is white with a deep grape label and lilac-line stroke.

### Cards / Containers
- **Corner Style:** 16px.
- **Background:** lilac for settings groups, notices and the stream destination; plastic for the live stream card.
- **Shadow Strategy:** none on lilac (see Elevation).
- **Internal Padding:** 14px groups, 10px 10px 10px 14px destination and live cards.

### Inputs / Fields
- **Select:** white, 1px lilac-line border, 11px corners, 38px tall, deep grape chevron; border darkens on hover.
- **IP field:** lilac pill wrapping a borderless input and a small ghost key; a 2px grape ring on focus-within.
- **Switch:** 42x26 pill, lilac-grey off, grape on; the live variant goes lime with an ink knob.
- **Slider:** 6px pill track filled grape to the value, white thumb with a 2px grape ring; mono readout.
- **Focus:** a 2px grape outline at 2px offset on every focusable element.

### Navigation
- Three-tab foot bar (Call, Stream, Settings): line icon over an 11.5px label, muted by default, deep grape when active, lilac hover. A 9px lime dot with ink ring marks a live call or pending item on a tab icon.

### Grape Panel (signature)
The stage: status line with mark and connection (direct/relay, ms), mono timer pill in lime on dark glass, the friend's name, "You ↔ name", the recessed ink window with mirrored lime/lilac waves and a centre line, packet counts, then moulded keys. It tints from grape to deep ink-purple when live. The same plastic shapes the incoming-call ring (centred overlay on an ink scrim), the call bar on other tabs, and the live stream card.

### Record Player (Stream tab)
A grape-plastic deck at the top of the Stream tab: a 150px vinyl record (grooved ink, static light sheen over it) with the streaming app's name pressed round the grooves (11.5/600, wide tracking, lilac-wave at 42% so it reads as part of the vinyl) and a plain grape centre label, and a pale tone arm. The record turns at 33 1/3 rpm only while audio is streaming (sent or received); stopping pauses it where it is, the arm swings off and the label's lime ring disappears. Beside it: status mark, the app name in deck-title 18/680, destination, packet count in mono, and Stop.

### Hold-to-talk Key
A 46px round glass key with a mic icon beside the big Call button, shown only when no call is in progress. Press and hold (pointer, Space or Enter) to record; release to send, and the other PC plays the message at once. While held it turns lime, the left of the ink window reads "Recording · 0:04" and your waves go live. Messages cap at 60 seconds. On the receiving side the status line reads "Voice message from …" while it plays.

### Privacy Notification
With "Hide from screen share" on, Windows toasts are replaced by Audix's own 360x124 window in the bottom-right of the work area, excluded from capture like the main window: a grape-plastic card (26px corners) with a mark, title and line. A ringing call shows Decline / Accept and stays until answered or cancelled; other notes (call ended, call dropped, missed call) close after 7 seconds. Clicking the note opens Audix.

### Logo (Lens)
Two rings for the two PCs; the lens they share is filled, because the call is the overlap. Rings in grape #7a3fe0 with the lens in deep grape #2a1650 on light; white rings with a lilac #cdb6fb lens on purple or ink; all ink when it must be one colour. The app tile is the 9a68f3 to 5a28b8 gradient at 28/112 corner radius. A heavier-stroke drawing is used at 16-32 px. Sources and exports: branding/logo/ (svg/, png/, audix.ico, make_logo.py). No lime in the logo.

### Title Bar
The native Windows title bar is off. A 36px white bar is the drag region (double-click maximizes), with macOS-style traffic lights on the left: close (#ff5f57, hides to tray), minimize (#febc2e), maximize (#28c840), 13px circles with glyphs shown on hover or keyboard focus, greyed (#dcd6e6) when the window loses focus. "Audix" sits centred in muted 12/600.

### List Row
Mark, bold name, muted secondary line, optional trailing tag. Selected rows fill lilac; offline names are struck through in muted.

## Do's and Don'ts

### Do:
- **Do** keep one grape plastic object per view and put the live thing inside it.
- **Do** use lime only for what is live, grape for settings that are on.
- **Do** express state with marks (lime dot, grape ring, struck name) before adding words.
- **Do** set every number in Martian Mono with tabular figures.
- **Do** keep controls as pills with inset bevel and soft drop; press down 1px.
- **Do** honour reduced motion: the build drops all animation and transitions under `prefers-reduced-motion`.

### Don't:
- **Don't** add a third surface colour or shadowed cards on the white ground.
- **Don't** use hard offset shadows on keys or cards.
- **Don't** introduce a dark theme; the window is light only.
- **Don't** set words in the mono face or numbers in Onest.
- **Don't** use red for anything except ending or declining a call and the no-audio warning.
