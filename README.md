# OmniPlay

**One library for every store. One Big Screen for every game.**

OmniPlay is a universal game launcher in the spirit of Heroic Games
Launcher and Playnite, built around a gamepad-first Big Screen
interface like Steam Big Picture. It aggregates Steam, Epic Games,
GOG, Amazon Prime Gaming and itch.io, detects games installed by the
EA app, Ubisoft Connect, Xbox and Battle.net, and lets you add any
executable by hand — DRM-free games, recompiled titles, emulators,
tools. It runs on Linux, Windows and macOS, on desktop PCs and on
handhelds such as the ROG Xbox Ally X or Steam Deck.

Written in Rust with a Tauri shell: native and light, no Electron.

> **Status: early prototype.** The core library, Steam local scan,
> manual entries, detect-only stores, Proton detection and the Big
> Screen interface prototype work and are tested. Store backends (Epic, GOG,
> Amazon) are wired through Legendary/gogdl/Nile; see the
> [roadmap](docs/roadmap.md) for what remains. Nothing here has
> been validated yet on a real Ally X, a real macOS machine or with
> real store accounts — see "Honest limits" below.

## Features

- **Unified library** — every store merged into one list, with cover
  art, categories and favorites.
- **Big Screen interface** — Simple mode by default (recent,
  favorites, search, one click to play), Advanced features behind
  one explicit toggle. Full-screen, couch-readable, navigable with
  D-pad, stick, keyboard or mouse. See [docs/ux.md](docs/ux.md).
- **Steam (Invisible Steam)** — local scan of every library folder,
  silent background Steam client mode (default on) so DRM/Steamworks
  games, Proton, and cloud saves work without showing the Steam UI,
  live `appmanifest_*.acf` install progress tracking, and optional
  SteamCMD CLI downloads. See [docs/steam-invisible.md](docs/steam-invisible.md).
- **itch.io** — local scan of the official app (installed games,
  playtime, covers), direct launch, and the owned library through
  the itch.io API with your own key.
- **Epic, GOG, Amazon** — through the same free backend engines
  Heroic uses (Legendary, gogdl, Nile), run as separate processes
  and credited. **Nothing to install by hand**: "Install & connect"
  in Stores downloads the official upstream binary for your OS
  into OmniPlay's own folder, verifies its SHA-256, then opens
  sign-in. Login, library, install and launch are wired.
- **EA, Ubisoft, Xbox, Battle.net** — honest detect-only mode: these
  stores expose no usable public library API, so OmniPlay detects
  installed games and hands off to the official clients.
- **Manual entries** — add any executable with a cover and a launch
  profile. OmniPlay ships no download sources for pirated games; the
  generic manual entry covers every legitimate local executable.
- **Proton on Linux** — detects Steam's Proton builds and custom
  builds (GE-Proton), per-game Proton choice, umu-launcher support.
  See [docs/proton.md](docs/proton.md).
- **macOS** — native games first, plus documented compatibility
  routes (Wine, CrossOver, Game Porting Toolkit, Sikarugir). See
  [docs/macos.md](docs/macos.md).

## Install

Packaged builds are produced by CI for every release:

| Platform | Packages |
|---|---|
| Linux | `.deb`, `.rpm`, `.AppImage` (Flatpak planned) |
| Windows | NSIS installer `.exe` |
| macOS | `.dmg` |

Until the first tagged release, build from source:

```sh
# Core + CLI (no GUI dependencies)
cargo test
cargo run -p omniplay-cli -- scan

# Big Screen shell (needs your platform's webview dev libraries)
cd src-tauri && cargo tauri build
```

## Honest limits

- **EA / Ubisoft / Xbox / Battle.net** cannot be full connectors:
  no public library APIs. Detection + official-client hand-off only.
- **Windows SmartScreen / Defender**: without a paid code-signing
  certificate, Windows shows an "unknown publisher" warning for new
  builds. Signing is planned once the project can fund a certificate;
  until then, verify downloads against the release checksums.
- **macOS Gatekeeper**: without a paid Apple Developer account and
  notarization, macOS warns on first launch (right-click → Open).
- **Anti-cheat and DRM** can block Proton/Wine play regardless of the
  launcher; that is a publisher decision, not something OmniPlay can
  or will circumvent.
- **macOS gaming** through translation layers costs performance and
  some games simply will not run. Native macOS builds always win.

## Licensing

OmniPlay is free software under the **GPL-3.0** (see [LICENSE](LICENSE)).

Why GPL: OmniPlay's store backends are the free tools from the Heroic
ecosystem (Legendary, gogdl, Nile) and Heroic Games Launcher itself
is GPL-3.0. OmniPlay's own code is original and calls those tools as
separate processes, but choosing the same license keeps the whole
stack consistent, creditable and forkable in both directions.

Credits: [Heroic Games Launcher](https://github.com/Heroic-Games-Launcher/HeroicGamesLauncher)
for proving the model, [Legendary](https://github.com/legendary-gl/legendary),
[gogdl](https://github.com/Heroic-Games-Launcher/heroic-gogdl),
[Nile](https://github.com/imLinguin/nile),
[umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)
and [GE-Proton](https://github.com/GloriousEggroll/proton-ge-custom).

Store icons are from [Simple Icons](https://github.com/simple-icons/simple-icons)
(CC0 1.0). Brand names and logos belong to their respective owners; see
[Store icons](docs/store-icons.md).

## Documentation

- [Architecture](docs/architecture.md)
- [Services matrix](docs/services.md)
- [Store icons](docs/store-icons.md)
- [Invisible Steam & SteamCMD](docs/steam-invisible.md)
- [Proton on Linux](docs/proton.md)
- [Gaming on macOS](docs/macos.md)
- [Features](docs/features.md)
- [UX principles](docs/ux.md)
- [Roadmap](docs/roadmap.md)
- [Contributing](CONTRIBUTING.md)
