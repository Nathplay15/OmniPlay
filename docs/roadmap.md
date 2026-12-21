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

## Next

- [ ] Epic connector wiring through Legendary (login, library,
      install/update, launch with Proton on Linux)
- [ ] GOG connector wiring through gogdl (same scope)
- [ ] Amazon connector wiring through Nile
- [ ] itch.io library import
- [ ] Steam owned-games import via Web API (user key)
- [ ] GE-Proton download/update from upstream releases
- [ ] Cover art and metadata fetching (Steam CDN done; IGDB or
      SteamGridDB for manual entries)
- [ ] Per-game settings UI (Proton build, launch options, prefix)
- [ ] ProtonDB ratings in the Big Screen UI
- [ ] Playtime tracking and last-played sorting

## Later

- [ ] Flatpak package and Flathub submission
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
