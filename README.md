<div align="center">

# Taskbar Media HUD

**A tiny hidden media panel for Windows** that drops down from the edge of your screen to control whatever is playing: Spotify, YouTube Music, browsers, VLC and any other app that shows up in the Windows media flyout.

[![Release](https://img.shields.io/github/v/release/MikeWorldYt/taskbar-media-hud?label=release&color=00b386)](https://github.com/MikeWorldYt/taskbar-media-hud/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%201809%2B%20%7C%2011-4f8cff)](#installation)
[![Status](https://img.shields.io/badge/status-early%20development-orange)](#status)
[![Build](https://img.shields.io/github/actions/workflow/status/MikeWorldYt/taskbar-media-hud/release.yml?label=build)](https://github.com/MikeWorldYt/taskbar-media-hud/actions/workflows/release.yml)
[![License](https://img.shields.io/github/license/MikeWorldYt/taskbar-media-hud?color=lightgrey)](LICENSE)

[Installation](#installation) ·
[Usage](#usage) ·
[Releases](https://github.com/MikeWorldYt/taskbar-media-hud/releases) ·
[Roadmap](#roadmap) ·
[Building](#building-from-source)

</div>

---

## Status

**Early development (v0.0.x).** The app is usable day to day, but settings and behavior may still change between releases.

| Area | State |
|---|---|
| Playback control, seek, source switching | Stable |
| Lyrics (LRCLIB) and jump to player | Working |
| Beat tracking and Bongo Cat | Experimental |
| Installer | Unsigned: SmartScreen shows a warning |
| Platform | Windows 10 (1809+) and Windows 11, x64 only |

Planned work is tracked in the [Roadmap](#roadmap).

## Quick start

1. Download the latest installer from the [Releases page](https://github.com/MikeWorldYt/taskbar-media-hud/releases).
2. Run it. If SmartScreen warns you, click **More info**, then **Run anyway**.
3. Play something, rest the cursor on the top edge of the screen and the panel slides out.

## Features

- **Hidden until you need it.** Rest the cursor on the screen edge (top, left or right, chosen in Settings → Appearance) and the panel slides out. Move away and it slides back, fully off-screen, so it never blocks clicks.
- **Works with any player.** Uses the Windows Global System Media Transport Controls (GSMTC), so it controls Spotify, YouTube Music (or anything in Chrome, Edge, Firefox, Brave, Opera), Media Player, VLC and any other app that shows up in the Windows media flyout.
- **Now playing at a glance.** Title, artist and the cover art as a spinning disc that stops when you pause.
- **Wavy progress line.** It ripples while music plays and goes flat on pause. Click anywhere on it to seek, if the app supports it.
- **Jump to the player.** Click the song title to bring up the app (or the browser tab) that is playing it, for example to like the track there.
- **Lyrics.** Scroll down over the panel to swap the controls for the lyrics, scroll up to go back. Synced lyrics highlight the current line. Lyrics come from [LRCLIB](https://lrclib.net), which receives the title and artist only when you open them.
- **Multiple sources.** A badge shows how many apps are playing. Click the app name to cycle between them.
- **Doesn't steal focus.** Clicking the panel never takes focus away from the window you are typing in.
- **Bongo Cat.** A cat in the corner taps along to the detected tempo of your system audio. It listens through WASAPI loopback (what your speakers play), never the microphone, and only while the panel is open.
- **Tray menu.** Settings for the beat tracker and the character, plus a pin option to keep the panel open.

## Installation

1. Download `Taskbar.Media.HUD_0.0.3_x64-setup.exe` from the [Releases page](https://github.com/MikeWorldYt/taskbar-media-hud/releases).
2. Run it.

The installer is not code-signed yet, so Windows SmartScreen may show a warning. Click **More info**, then **Run anyway**.

The app needs Microsoft WebView2. It comes preinstalled on current versions of Windows 10 and 11; if it is missing, the installer downloads it for you.

To uninstall, go to **Settings › Apps**, find Taskbar Media HUD and choose **Uninstall**.

## Usage

- **Open the panel:** move the cursor to the top edge of the screen, in the middle, and rest it there for a moment. It won't open while you drag windows or reach for browser tabs.
- **Controls:** previous · play/pause · next.
- **Seek:** click on the progress line.
- **Switch source:** click the app name above the title.

Right-click the tray icon for these options:

| Tray item | What it does |
|---|---|
| **Settings…** | Opens the settings window. **Rhythm**: tune the beat tracker (offset, sensitivity, BPM range, preferred BPM). **Appearance**: pick the screen edge (top, left or right) and the character. Bongo Cat is the default; more characters are planned. |
| **Keep panel open** | Keeps the panel pinned open. Untick it to hide it again. |
| **Quit** | Quits the app. |

## Building from source

Requirements:

- Windows 10 (1809+) or 11
- [Rust](https://rustup.rs/) stable
- [fnm](https://github.com/Schniz/fnm) with Node 24 (only used for the Tauri CLI; the UI has no npm dependencies)

From the repository root:

```powershell
# First time only: installs the Tauri CLI
fnm exec --using=24 -- npm install

# Run in development mode (reloads on save)
fnm exec --using=24 -- npm run dev

# Build the NSIS installer
fnm exec --using=24 -- npm run build
```

The installer ends up in `target/release/bundle/nsis/`. If `fnm env` is loaded in your PowerShell profile, plain `npm run dev` works too.

Other useful commands:

```powershell
cargo test --workspace                      # run the tests
cargo run -p audio-beat --example listen    # print detected beats from live system audio
```

## Project structure

```
.
├── crates/
│   ├── media-core/    GSMTC: playback state and commands (no UI dependencies)
│   ├── audio-beat/    WASAPI loopback capture and beat/tempo detection
│   ├── lyrics/        lyrics lookup on LRCLIB (synced when available)
│   └── app-focus/     brings the playing app or browser tab to the front
├── apps/
│   └── desktop/       Tauri v2 app: window, tray, hidden-panel logic
│       └── ui/        plain HTML, CSS and JS (ES modules, no bundler)
└── spec/spec.md       specification and roadmap (Spanish)
```

These crates don't depend on Tauri, so they can be reused by other front ends such as a CLI.

## Roadmap

- Native GSMTC events instead of polling, single instance, no pop-up over full-screen apps
- Configurable trigger zone and monitor, launch at startup
- Global keyboard shortcuts and a compact (buttons only) mode
- Themes, opacity and size settings
- More characters
- Signed installer and automatic updates

See [spec/spec.md](spec/spec.md) for details.

## Credits

Bongo Cat is a meme created by [@StrayRogue](https://twitter.com/StrayRogue) and [@DitzyFlama](https://twitter.com/DitzyFlama) (2018). The animation frames are used with credit. This project is not affiliated with or endorsed by them.

## License

[MIT](LICENSE)

---

<div align="center">

Made by [MikeWorldYt](https://github.com/MikeWorldYt) · Issues and pull requests are welcome

</div>
