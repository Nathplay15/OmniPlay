# Roadmap

## Prototype (done)

- [x] Rust core: unified model, connector trait, library merge
- [x] Steam local scan (library folders + appmanifests)
- [x] Manual entries with launch profiles, JSON persistence
- [x] Detect-only stores: EA, Ubisoft, Xbox, Battle.net
- [x] Proton detection (Steam + custom builds), per-game choice,
      umu-launcher preference, direct-Proton fallback
- [x] Big Screen UI prototype (gamepad/keyboard/mouse)
- [x] Tauri shell skeleton with `scan_library` / `launch_game`
- [x] CI: core tests on Linux/Windows/macOS, package builds

## Feature logic (done, wiring in progress)

Tested core modules for: save sync via NAS with rollback, graphics
recommendations, merged playtime/achievements, living-room and
kids profiles with screen time, background download policy, mods
and load order, Sunshine/Moonlight streaming config and remote
co-op, wishlist prices and free-game claims, game mode and
captures, handheld battery/thermal/perf profiles and travel mode,
LAN transfer and family library, emulators (no ROMs/BIOS shipped),
controller remapping, FPS overlay config and session history,
Proton regression rollback, LAN party common games, NAS dedicated
servers (Compose generation), community fixes, anti-cheat status,
disk cleanup, soundtracks/artbooks, gaming journal, community
themes, instant resume (honest per platform), smart collections,
edition comparison, guides overlay, spectator mode, library page
export, release reminders, duplicate detection, random pick by available time, weekly
challenges, backlog planning, ambient lighting, phone second
screen, community translations, annual Wrapped recap.
See docs/features.md for what each module does and what transport
or platform wiring remains.

## Shipped (v0.3.0 – v0.8.0)

- [x] Epic connector wiring through Legendary (in-app WebView OAuth, library, install/uninstall, direct launch via `--json` + Proton on Linux)
- [x] GOG connector wiring through gogdl (in-app OAuth, owned + installed library, download, native Linux & Proton launch)
- [x] Amazon Prime Gaming connector wiring through Nile (in-app OAuth, library, install, launch)
- [x] itch.io local scan + owned library via API key
- [x] Steam owned-games import via Web API key (auto `SteamID64`)
- [x] GE-Proton one-click installer & ProtonDB ratings
- [x] Signed OTA self-updates (`tauri-plugin-updater`, stable / prerelease channels, automated changelog release notes)
- [x] Xbox PC App + Xbox Full Screen Experience UI (`Big Picture` + `Desktop` bottom dock switcher, `LB`/`RB` bumper navigation, fixed sidebar with Most Recent list)
- [x] Full Xbox-style Game Detail sheet (HD hero backdrop, `2:3` poster, playtime/size/store/path stats, description, ProtonDB, Uninstall)
- [x] Automatic background HD cover fetching (`auto_fetch_artwork` + live UI updates) & local image import
- [x] Reversible Gaming Mode slide-over drawer with live RAM/Battery/Disk telemetry & running background app detection
- [x] Console Hub: Switch 1 + multi-console emulators (Ryujinx, Eden, Citron, Sudachi, Suyu, Torzu, Yuzu, Dolphin, Cemu, PCSX2, RPCS3, RetroArch…), integrated Recomp Launcher, Storage cleanup, Universal Save Sync, Moonlight + Wake-on-LAN
- [x] Native OS file/folder/image pickers & Drag & Drop game import
- [x] 14 built-in languages with OS auto-detection (EN, FR, ES, DE, IT, PT, NL, PL, RU, JA, KO, ZH, TR, AR + RTL)
- [x] Accent themes (Xbox Green, Violet, Cyan, Amber, Monochrome) & accessibility text scaling
- [x] Flatpak manifest (`packaging/flatpak`, `docs/flatpak.md`)

## Upcoming (v0.9.0 – v1.0.0)

- [ ] **App Switcher / Quick Resume (Xbox Ally X style)**: carousel triggered by Guide button / internal `Alt+Tab` showing the running game in a large centered card (`A Resume` / `X Close Game`) alongside recent games.
- [ ] **HowLongToBeat, Achievements & Screenshots in Game Detail**: display main story / completionist playtimes, local screenshot gallery per game, and unlocked achievements.
- [ ] **Smart Collections & Custom Home Shelves**: pin dynamic shelves (*"Finish this weekend"*, *"Couch Co-op"*, *"Switch 1"*, *"Under 10 GB"*, *"Unplayed"*) directly onto the Home screen.
- [ ] **Weekly Free Games Tracker**: automatically detect Epic Games weekly freebies & Amazon Prime Gaming drops in a dedicated **Free / Deals** tab.
- [ ] **Per-Game Performance & Controller Profiles**: remember Gaming Mode rules, background apps to pause, TDP/FPS cap, FSR/Lossless Scaling, and controller remapping per game.
- [ ] **Console Power Menu (Gamepad-first)**: in Big Picture's Quit dialog, offer *Quit OmniPlay*, *Sleep*, *Restart*, and *Shut Down PC* directly from the controller.

## Packaging & Distribution (Later)

- [ ] Flathub submission (vendored deps, screenshots)
- [ ] Windows code signing (removes SmartScreen warning)
- [ ] macOS notarization (requires Apple Developer account)
- [ ] Optional self-hosted library sync between machines

## Non-goals

- Download sources for pirated games, ROMs, BIOS, or decryption keys. Manual entries cover every legitimate local executable; that is where the line is.
- Circumventing DRM or anti-cheat.
- Account scraping for stores without APIs.
