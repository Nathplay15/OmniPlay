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

## Shipped (v0.3.0 – v0.13.0)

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
- [x] **Xbox Cloud Gaming (Game Pass)** dedicated panel + Xodus / OpenXCloud / Greenlight companion detection
- [x] **Weekly Free Games Tracker** powered by the Epic Games Store promotions API (region-agnostic, 1-click claim links)
- [x] **App Switcher / Quick Resume (`Tab`)** with live running-game tracking (`A Resume` / `X Close Game`) and full gamepad/keyboard carousel navigation
- [x] **Console Power Menu (Gamepad-first)** in the Quit dialog (*Quit OmniPlay*, *Sleep*, *Restart*, *Shut Down*)
- [x] **Per-Game Performance & Upscaling Profiles**: persisted performance profile (*Eco / Balanced / Turbo*), FPS cap (`gamescope -r` / MangoHud `fps_limit`), render/output resolution, FSR sharpness, `vkBasalt`, and custom Wine/Proton prefix
- [x] **Handheld Performance Recommendations** & **Quick Shuffle** (*Surprise Me!*) wired from `omniplay-core` into the Quick Console drawer
- [x] **Invisible Steam & Optional SteamCMD**: silent background Steam client orchestration per OS (preserving DRM/Steamworks), live `appmanifest_*.acf` install progress, optional SteamCMD CLI downloads, and controller-navigable **Settings → Steam**
- [x] **Per-Game & Global Controller Remapping UI**: full 18-button remapping, built-in presets, stick deadzone, Y-axis inversion, and turbo toggles persisted per game (with global default inheritance) and applied at launch via `SDL_GAMECONTROLLERCONFIG`
- [x] **HowLongToBeat, Achievements & Screenshots in Game Detail**: display main story / Main + Sides / completionist playtimes (cached locally), Steam Web API achievements with icons & rarity percentages (graceful fallback for other stores), and per-game local screenshot gallery with fullscreen controller-navigable lightbox.
- [x] **Security Hardening**: stricter launch URI and Xbox Cloud URL validation, private configuration file creation, and hardened HTML escaping and artwork URL filtering
- [x] **Security Hardening Pass**: `cargo audit` dependency auditing in CI, a tighter Content Security Policy and window capability, persisted and increasing admin PIN lockout with legacy hash migration, validation of save backup labels, artwork imports and Moonlight hosts, and a Flatpak permission review (`docs/security.md`)
- [x] **Controller-first Modals & Drawers**: full gamepad and keyboard navigation without input reaching the background UI
- [x] **More Reliable Game Launch Tracking**: clearer launch errors for Epic and other watched games (informational Wine/Proton output is no longer treated as an error), and tracking of detached Wine/Proton processes
- [x] **Modernized CI & Release Packaging**: updated workflow actions, Rust caching, pinned macOS runners, fixed Windows release-notes extraction, and independent Flatpak publishing

### Shipped in v0.11.0

- [x] **Handheld Big Picture (ROG Ally X and other handhelds)**: hardware auto-detection, boot directly into Big Picture, fast cold start, sleep/resume recovery, in-game Quick Menu, battery and Wi-Fi top bar, controller on-screen keyboard, and touch/swipe navigation
- [x] **Compatibility tool manager (Linux)**: detect Proton/Wine runners (Steam, GE-Proton, Heroic, Lutris, system Wine, umu-launcher), install/remove GE-Proton releases with checksum verification and progress, global and per-game runner choice applied at launch, per-game and shared shader cache sizes with cleanup
- [x] **Built-in Launch Log Viewer**: show the Wine / Proton / umu log of a game that fails to start, to diagnose launch failures without a terminal.
- [x] **Close Invisible Steam After Play**: automatically close the hidden Steam client when the Steam game session ends, instead of waiting until OmniPlay exits.
- [x] **ROM Import & Emulation**: ROM folders scanned into the unified library with system badges and filters, per-OS emulator and RetroArch core detection (Flatpak included), per-system defaults and per-game overrides, libretro-thumbnails box art with local cache, and missing BIOS reporting. No ROMs or BIOS files are bundled or downloaded.
- [x] **Playtime Statistics**: per-game and per-day playtime with a monthly recap.
- [x] **Multiple User Profiles & Parental Controls**: several user profiles on one machine, with parental controls (profile picker, per-profile favorites/recent/hidden games/UI preferences, child profiles with allowed games or age limits, daily play-time limits, play hours, store/settings blocks, Argon2id admin PIN). See `docs/profiles.md`.
- [x] **Microsoft Store Games on Windows Only**: native Microsoft Store and PC Game Pass games are disabled on Linux and macOS, with Xbox Cloud Gaming offered when available
- [x] **Accurate Store Logos**: official brand marks for Epic Games, GOG, Amazon, Xbox, Ubisoft Connect, Battle.net and other stores
- [x] **Epic Games Launch Reliability**: case-insensitive path resolution, better tracking of launcher hand-offs, clearer exit code diagnostics, and guidance to install GE-Proton when system Wine fails

## Shipped in v0.12.0

- [x] **Custom Pinned Smart Collections**: user-editable dynamic shelves (*"Finish this weekend"*, *"Couch Co-op"*, *"Switch 1"*) beyond the built-in Home shelves (*Quick installs < 10 GB*, *Favorites*, *Unplayed*). Create, edit, delete, pin and reorder collections from the **Collections** button, with rules by store, platform, tags, installed state, playtime, recently played and favorites; stored per profile and filtered by parental controls.
- [x] **Quick Menu screenshots and Linux controls**: capture the running game and save screenshots to its gallery, with KDE Plasma, PulseAudio and Flatpak support for Quick Menu controls.

## Shipped in v0.13.0

- [x] **First-launch Setup Wizard**: welcome and language, store detection and sign-in, GE-Proton on Linux, console mode with handheld detection and start at sign-in, optional profiles and parental controls, import summary. Skippable, remembered, reopenable from Settings.
- [x] **Readability and accessibility**: high-contrast theme, larger text and touch targets, stronger focus indicator, and improved screen reader labels (see [accessibility.md](accessibility.md)).
- [x] Controller quick search (R3, Ctrl+K) across games, collections, stores and settings, with recent searches and letter jump, and smoother compositor-friendly Big Picture focus and view transitions (`docs/big-picture-search.md`)
- [x] **Epic & GOG Cloud Saves**: sync cloud saves through Legendary and GOG (`gogdl`) before launch and after exit, with 3-way conflict prompts, automatic local backups, per-game toggles, and Game Details status (see [docs/cloud-saves.md](cloud-saves.md)).
- [x] **Achievements Beyond Steam**: GOG Galaxy, Epic Games (Legendary metadata + GraphQL with honest catalog/fallback handling), and RetroAchievements for emulated ROMs with hash/title matching, local caching, and Settings UI (see `docs/achievements.md`).
- [x] **Local Game Streaming**: Moonlight / Sunshine integration to stream games from the PC to a TV or handheld (see `docs/streaming.md`).
- [x] **Handheld Extras**: opt-in per-watt TDP control (Quick Menu & per-game profiles with safe clamping and exit/crash restore), M1/M2 back paddle remapping, and gyro aim configuration on ROG Ally X and other handhelds (see `docs/handheld-hardware.md`).
- [x] **Security hardening**: automated dependency audits, stricter Content Security Policy and interface permissions, persistent admin PIN lockout with backoff, and protection of stored credentials (see [security.md](security.md)).

## Upcoming (v1.0.0)

- [ ] **Amazon Prime Gaming drops** in the Weekly Free Games panel alongside Epic Games Store promotions (quick-link button added; Amazon's GraphQL endpoint currently returns HTTP 403 without session cookies, so live drops await an official public API).
- [ ] **Real-hardware & live-account validation**: end-to-end testing on ROG Xbox Ally X, Apple Silicon macOS, Linux handhelds, and live Steam / Epic / GOG / Amazon / itch.io accounts.

## Packaging & Distribution (Later)

- [ ] Flathub submission (vendored deps, screenshots)
- [ ] Windows code signing (removes SmartScreen warning)
- [ ] macOS notarization (requires Apple Developer account)
- [ ] Optional self-hosted library sync between machines

## Non-goals

- Download sources for pirated games, ROMs, BIOS, or decryption keys. Manual entries cover every legitimate local executable; that is where the line is.
- Circumventing DRM or anti-cheat.
- Account scraping for stores without APIs.
