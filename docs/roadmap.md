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

## Next

- [x] Epic connector wiring through Legendary (login, library,
      install/update, launch with Proton on Linux)
- [x] GOG connector wiring through gogdl (same scope)
- [x] Amazon connector wiring through Nile
- [x] itch.io local scan (app database + receipts) and owned
      library via API with user key; installs via butlerd later
- [x] Steam owned-games import via Web API (user key)
- [x] GE-Proton download/update from upstream releases
- [x] Signed OTA self-updates (tauri-plugin-updater, stable /
      prerelease channels; first signed release: v0.2.0,
      see docs/updates.md)
- [x] Cover art and metadata fetching (Steam CDN done; IGDB or
      SteamGridDB for manual entries)
- [x] Per-game settings UI (Proton build, launch options, prefix)
- [x] ProtonDB ratings in the Big Screen UI
- [x] Playtime tracking and last-played sorting

## Later

- [x] Flatpak manifest (packaging/flatpak, docs/flatpak.md)
- [ ] Flathub submission (vendored deps, screenshots)
- [ ] Windows code signing (kills the SmartScreen warning)
- [ ] macOS notarization (needs Apple Developer account)
- [ ] Library sync between machines (self-hosted, optional)
- [ ] Emulator profiles with ROM scanning
- [ ] Themes and Big Screen customization
- [ ] Localization of the interface

## Non-goals

- Download sources for pirated games. Manual entries cover every
  legitimate local executable; that is where the line is.
- Circumventing DRM or anti-cheat.
- Account scraping for stores without APIs.
