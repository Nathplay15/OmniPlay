# Changelog

## 0.2.0

First signed release. Honest scope: parsers and command wiring are
fixture-tested; nothing was validated yet on a real Ally X, a real
macOS machine or with real store accounts.

- Epic (Legendary), GOG (gogdl) and Amazon (Nile) backend wiring:
  tool detection, login/library/install/launch commands, output
  parsing, honest signed-out and missing-tool states. GOG scan
  reports installed games; gogdl has no library listing.
- Steam owned-games import via the Web API (your key + SteamID),
  with playtime merged into the local scan.
- GE-Proton latest check, download, checksum verification and
  install into compatibilitytools.d.
- Cover art via SteamGridDB (your key) and IGDB parsing; ProtonDB
  ratings in per-game settings.
- Per-game settings UI (Proton build, launch options, prefix),
  local playtime/last-played tracking, Recent ordering.
- Extra wave, tested logic surfaced in Advanced mode: couch
  two-controller picker, up-next queue, never-launched + Steam
  refund estimate, wishlist release calendar, price history with
  lowest-price alerts, graphics backup before driver updates, kids
  installed/age filter, Ally<->PC save transfer plan, animated
  covers, retro UI sounds, per-controller stats, friend challenges
  on shared libraries, orphan Proton prefix cleanup, Playnite and
  Heroic import parsers, resume widget data, offline travel mode.
- Per-game upscaling profiles: gamescope FSR and vkBasalt on
  Linux, OptiScaler DLSS-to-FSR/XeSS with an explicit anti-cheat
  warning, Lossless Scaling detection on Windows, quality and
  render/output resolution per game.
- Flatpak manifest with documented permissions (docs/flatpak.md);
  Flathub submission not done yet.
- Signed OTA self-updates (stable/prerelease channels) and
  start-at-sign-in fullscreen, from the previous wave.


- Start at sign-in (Windows/macOS/Linux autostart, fullscreen
  Big Screen), with an honest guide to replacing the Xbox
  launcher at startup on ROG Xbox Ally (docs/windows-xbox.md):
  the Guide button and Xbox mode home-app slot stay Microsoft's.
- Automatic updates (OTA): signed in-app updates from GitHub
  Releases via tauri-plugin-updater, stable/prerelease channels,
  startup banner, Settings -> Updates with one-click install and
  progress, downgrades refused, `omniplay update check` in the
  CLI. See docs/updates.md (signing secret and release workflow applied).

- itch.io connector: local app scan (butler database + receipts),
  direct launch, owned library via API with the user's own key.
- Feature logic modules (all unit-tested): save sync via NAS,
  graphics recommendations, merged stats, profiles/kids mode,
  download queue policy, mods, streaming/co-op, wishlist/free
  games, game mode/captures, handheld profiles/travel mode, LAN
  transfer/family library, emulators, controller remapping, FPS
  overlay, Proton regression rollback, LAN party, NAS dedicated
  servers, community fixes, anti-cheat status, disk cleanup,
  soundtracks/artbooks, journal, themes, instant resume, smart
  collections, edition comparison, guides, spectator mode, library
  export, release reminders, duplicate detection.
  Random pick, weekly challenges, backlog plan, ambient lighting,
  second screen, community translations, Wrapped recap.
  See docs/features.md.
- UX: Simple mode by default (recent/favorites/search, one click
  to play), Advanced toggle, skippable first-run welcome,
  accessibility text size, anti-overflow QA guardrails
  (tests/test_ui_qa.py, docs/ux.md).

- Initial prototype: Rust core with unified library model, Steam
  local scan, manual entries, detect-only EA/Ubisoft/Xbox/Battle.net,
  Proton detection with per-game choice and umu-launcher support,
  Big Screen UI prototype, Tauri shell skeleton, CI for
  Linux/Windows/macOS packages (deb, rpm, AppImage, exe, dmg).
