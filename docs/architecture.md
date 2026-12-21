# Architecture

OmniPlay is a Rust workspace with a thin Tauri shell. The design
goal: the library logic is testable without a GUI, and every store
integration is honest about how deep it can go.

## Layout

```
crates/
  omniplay-core/   Unified model, connectors, Proton, launch profiles
  omniplay-cli/    Command-line front end (scan, add, proton list)
src-tauri/         Tauri shell exposing the core to the UI
ui/                Big Screen interface (plain HTML/CSS/JS, no bundler)
docs/              This documentation
packaging/         Package notes (deb, rpm, AppImage, exe, dmg)
```

The Tauri shell is excluded from the default Cargo workspace because
building it needs each platform's webview development libraries
(WebKitGTK, WebView2, WKWebView). The core and CLI build anywhere.

## Core concepts

- **Game / Library** (`model.rs`): one entry type for every store,
  merged and de-duplicated by `<store>:<store-id>`.
- **Connector trait** (`connector.rs`): `scan()` returns games.
  Implementations declare their integration level in the model:
  `Full` (Steam local, Epic/GOG/Amazon via backend tools, itch.io,
  manual) or `DetectOnly` (EA, Ubisoft, Xbox, Battle.net).
- **Steam** (`steam.rs` + `vdf.rs`): parses `libraryfolders.vdf` and
  `appmanifest_*.acf` directly. Launch hands off to
  `steam://rungameid/<appid>`.
- **itch.io** (`itch.rs`): reads the official app's butler
  database and install receipts, launches executables directly,
  and fetches the owned library from the itch.io API with the
  user's own key.
- **Feature modules**: save sync, profiles, mods, streaming,
  overlay, emulators and more as pure tested logic; see
  docs/features.md for the implemented/roadmap split.
- **Backend connectors** (`backends.rs`): Legendary (Epic), gogdl
  (GOG) and Nile (Amazon) are run as separate processes, never copied
  into this codebase. Login/sync land per store (roadmap).
- **Detect-only stores** (`detect.rs`): scan known install folders,
  launch through the official client when present.
- **Manual entries** (`manual.rs`): any executable, JSON-persisted,
  with cover, categories and a launch profile.
- **Proton** (`proton.rs`): detects Steam and custom builds, picks
  per game, prefers umu-launcher. See proton.md.
- **Launch profiles** (`launch.rs`): pure function from a game to a
  concrete command line (native, store URI, Proton, umu, Wine,
  macOS wrapper). Spawning is the shell's job.

## Big Screen UI

`ui/` is dependency-free HTML/CSS/JS. Focus is a single index moved
by arrow keys, D-pad or left stick (Gamepad API); A/Enter plays,
B/Esc goes back, X toggles favorite. In the Tauri shell the library
comes from the `scan_library` command; in a plain browser the UI
falls back to demo data so it can be tried anywhere.

## Data locations

| Platform | Config directory |
|---|---|
| Linux | `~/.config/omniplay/` |
| Windows | `%APPDATA%\OmniPlay\` |
| macOS | `~/Library/Application Support/OmniPlay/` |

Manual entries live in `manual.json`; per-game Proton prefixes under
`prefixes/`.
