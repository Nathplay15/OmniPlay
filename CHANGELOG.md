# Changelog

## Unreleased

- Start at sign-in (Windows/macOS/Linux autostart, fullscreen
  Big Screen), with an honest guide to replacing the Xbox
  launcher at startup on ROG Xbox Ally (docs/windows-xbox.md):
  the Guide button and Xbox mode home-app slot stay Microsoft's.
- Automatic updates (OTA): signed in-app updates from GitHub
  Releases via tauri-plugin-updater, stable/prerelease channels,
  startup banner, Settings -> Updates with one-click install and
  progress, downgrades refused, `omniplay update check` in the
  CLI. See docs/updates.md (signing secret + release workflow
  step still to apply before the first signed release).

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
