# Changelog

## [Unreleased]

### Fixed

- **Epic games failing with exit code 53 on Linux (e.g. Hob)**: on Linux, OmniPlay now reads the prerequisite installer declared by each Epic game (`prereq_info` in Legendary's `installed.json`) and runs it once per Wine/Proton prefix with the same runner as the game, using silent arguments when the manifest gives none. Completion is recorded per prefix, progress and failures are shown in the interface and written to the launch diagnostics, and Ubisoft Connect prerequisites are skipped. When umu-launcher is used, the Epic app name is mapped to its umu id through an installed umu database so protonfixes can apply game fixes. When Proton is chosen automatically, GE-Proton builds managed by OmniPlay are preferred over copies kept by Heroic or Lutris; an explicit choice is still respected.
- **Prefixes prepared by another runner**: OmniPlay records which runner last prepared each prefix and detects prefixes whose layout belongs to the other runner type (plain Wine vs Proton). Game settings shows a warning and offers **Reset Wine prefix**, which moves the whole prefix, including saves stored in it, to `prefix-backups` before the next launch recreates it. The same action is offered from the launch failure message when exit code 53 occurs.
- **Missing DLL diagnostics**: after exit code 53, OmniPlay looks for missing module names in the Wine/Proton output and in Proton logs (`PROTON_LOG=1`) and names them in the error. **Launch with diagnostics** (game settings or the failure message) relaunches the game with `WINEDEBUG=warn+module,err+module,+loaddll` and `PROTON_LOG=1` and records the missing DLL in the launch log. Game settings also offers **Install Visual C++ runtime**, which runs `winetricks -q vcrun2022` in the game prefix when winetricks is installed.
- **French labels**: the "Surprise Me!" button is now "Jeu au hasard" in French, and its result and empty-library messages are in French. A few Gaming Mode and setup wizard strings that used informal "tu" forms or anglicisms ("Booste", "applis") now use natural French with "vous".

## 0.13.0 - 2026-12-30

OmniPlay 0.13.0 adds a first-launch setup wizard, Epic Games and GOG cloud saves, non-Steam achievements, local game streaming with Moonlight and Sunshine, and ROG Ally X hardware controls. It also improves readability and accessibility, adds controller quick search and smoother Big Picture transitions, and hardens security and credential protection.

### Security

- **Credential protection**: settings sent to the interface no longer include Steam, itch.io, SteamGridDB or RetroAchievements API keys, and saving general settings preserves the stored keys. Debug output redacts these keys and GOG/Epic access tokens. All Moonlight host commands now use the same host validation, and the yanked `field-offset` dependency was updated to 0.3.8.
- **Security hardening**: a new `Dependency audit` CI job runs `cargo audit` on the workspace and Tauri shell lockfiles. The Content Security Policy now blocks objects, frames, `<base>` changes and form submissions, and no longer allows outbound HTTPS connections from the interface. The main window capability only grants event listening, since dialogs, updates and autostart are driven from Rust. The parental-controls admin PIN lockout now survives restarts and backs off from 30 seconds up to 15 minutes, and legacy fingerprint PIN hashes are accepted and upgraded to Argon2id. Save backup labels can no longer be `.` or `..`, backups skip symbolic links, custom artwork import only accepts image files, and the Moonlight host is validated. See `docs/security.md`.

### Added

- **Controller quick search**: press the right stick (R3), Ctrl+K / Ctrl+F, or the keyboard button next to the search field in the header to search games, smart collections, stores and settings at once. Type with the built-in controller on-screen keyboard, a physical keyboard or touch; results update on every key press. Recent searches, an A-Z letter jump (LT/RT) and full controller, keyboard and touch navigation are included. Translated into all 14 languages. See `docs/big-picture-search.md`.
- **Smoother Big Picture motion**: moving focus in the library now updates the existing tiles instead of rebuilding the grid, so focus transitions are not restarted and the grid is not laid out again on every move. Focused tiles scale up and scroll into view smoothly. Library view changes, panels, dialogs, the on-screen keyboard and the Quick Menu animate with transform and opacity only. Animations stay disabled when the system requests reduced motion or when Settings > Appearance > Animations is off; that setting now explains this.
- **First-launch setup wizard**: on first run, a skippable step-by-step setup replaces the old welcome dialog. It covers a welcome screen with language choice (all 14 languages), detection of installed stores and launchers with one-click connect or sign-in through the existing store flows, GE-Proton installation on Linux through the Proton manager, console mode with handheld detection, Big Picture by default and "Start OmniPlay in Big Picture at sign-in" (plus the Xbox mode startup instructions on Windows), optional profiles and parental controls, and an import summary. Every step can be skipped, Back/B/Esc goes to the previous step, and completion is remembered. The wizard works with controller, touch and keyboard in Big Picture and desktop mode, and can be reopened from Settings → General → Setup wizard. Users who already completed the old welcome screen are not shown it again.
- **Non-Steam achievements (GOG, Epic Games & RetroAchievements)**:
  - Extended Game Detail achievements beyond Steam to support **GOG** (via existing `gogdl` OAuth + Galaxy `gameplay.gog.com` API and local `goggame-*.info` client ID detection), **Epic Games** (via Legendary metadata `sandboxId` + Epic GraphQL with honest catalog-only/blocked fallback), and **RetroAchievements** for emulated ROMs.
  - Added pure-Rust RetroAchievements ROM MD5 hashing (NES iNES header strip, SNES copier header strip, N64 `.v64`/`.n64` endian normalization, GB/GBC/GBA/Genesis) with normalized title fallback for disc/arcade systems and 7-day local caching of console game lists.
  - Added RetroAchievements username & Web API key settings in **Settings → Library** (controller/touch/on-screen keyboard friendly, stored in `config.json` with `0600` permissions on Unix, never echoed back to the UI or logged), translated across all 14 UI languages.
  - Reused the existing Game Detail achievements card with provider/cache badges, localized labels, and offline fallback to cached summaries. Documented API coverage and gaps in `docs/achievements.md`.
- **ROG Ally X & handheld hardware control (opt-in)**:
  - **Per-watt APU TDP control**: opt-in 7–30 W slider, `-`/`+` steppers, quick presets, and "Restore default" button in the Quick Menu, plus optional per-game **Custom TDP (watts)** in Game Settings. Uses ASUS ATKACPI (`\\.\ATKACPI`) with optional `ryzenadj` and Windows Power Overlay fallback on Windows, and `asus-armoury` / `asus-nb-wmi` sysfs with `platform_profile` / `power-profiles-daemon` fallback on Linux. Clamps to conservative per-device safe ranges (including battery ceilings), explains elevation requirements honestly, yields to Handheld Companion / Armoury Crate SE / `hhd` when active, and restores defaults automatically on game exit, app exit, or after a crash.
  - **Back paddles (M1/M2) & Gyro Aim**: detects ROG Ally / Ally X back paddles (`hid-asus`, InputPlumber, Handheld Companion) and IMU sensors (e.g. Bosch `bmi323-imu`), adds M1/M2 labels and ROG Ally / Ally X SDL templates, introduces an opt-in Gyro Aim editor (mouse / right stick / left stick, LT/RT/M1/M2/always-on activation, sensitivity, deadzone, X/Y inversion) in both Global and Per-Game Controller Remapping, and adds the **ROG Ally X FPS (M1/M2 + Gyro Aim)** preset across all 14 UI languages.
- **Epic & GOG Cloud Saves**: automatic pre-launch and post-exit cloud save synchronization for Epic Games (via Legendary) and GOG (via `gogdl`), with conservative 3-way conflict detection, automatic local save backups before every download (with one-click restore), per-game enable/disable toggle, optional custom save folder override, Game Details status card (plus a read-only Steam Cloud badge for Steam games), and a controller/touch-friendly conflict resolution dialog translated into all 14 UI languages. See `docs/cloud-saves.md`.

- **Local game streaming (Moonlight & Sunshine)**:
  - **Moonlight client integration**: auto-detects Moonlight Qt across Windows, Linux (native and Flatpak `com.moonlight_stream.Moonlight`), and macOS, with direct links to official downloads when missing. Supports managing multiple saved gaming PCs with per-host quality presets (Saver 720p30, Balanced 1080p60, Max 1440p60, or custom resolution/FPS/bitrate/fullscreen/host-audio), Wake-on-LAN, 4-digit PIN pairing (`moonlight pair --pin`), host app discovery (`moonlight list`), and direct stream launching (`moonlight stream`).
  - **Stream from PC in Big Picture**: discovered host apps appear in a dedicated **Stream from PC** shelf on Home and can be launched with a controller, touch, or keyboard; all host form fields support the built-in On-Screen Keyboard and all 14 UI languages.
  - **Opt-in Sunshine host export**: detects Sunshine and its `apps.json` across Windows, Linux (native and Flatpak), and macOS, previews exports, optionally adds an "OmniPlay Big Picture" Sunshine app, and safely merges installed OmniPlay games into `apps.json` with a timestamped backup, atomic replacement, preservation of existing user apps, and one-click cleanup.
- **Readability and accessibility**: Settings → Appearance now groups text size (Default, Large, Extra large), a high-contrast theme targeting WCAG AAA, and a stronger focus indicator. Preferences are saved per profile and the new labels are translated into all 14 languages. Larger text also enlarges touch targets and reflows Big Picture and desktop layouts.
- **Screen reader support**: navigation, game cards, play buttons, form fields, icon-only buttons, and the Quick Menu expose accessible names and states.

### Fixed

- **Default contrast**: improved muted text, placeholders, Play buttons, all accent themes, controller hints, and text over game artwork to meet WCAG AA.
- **Handheld, Quick Menu and on-screen keyboard styles**: closed an unterminated CSS rule that prevented the stylesheet section for handheld layouts, the Quick Menu, and the on-screen keyboard from applying correctly.

## 0.12.0 - 2026-12-30

OmniPlay 0.12.0 adds custom pinned smart collections for each profile and makes in-game screenshots and the Quick Menu controls work on KDE Plasma and in the Flatpak build.

### Added

- **Custom pinned smart collections**: create, edit, delete, pin and reorder rule-based collections from the new **Collections** button in the library tabs. Rules can combine stores, platforms (PC or emulated systems), tags (genres and categories), installed state, favorites, unplayed games, playtime ranges and recently played games, matching all or any condition, and sort by title, recently played or playtime. Pinned collections appear as shelves on the Home screen in the chosen order, and every collection has its own tab. Collections are stored per profile in `user_collections.json`; child profiles only see games allowed by parental controls, and editing follows the parental "block settings" rule. The manager and editor work with controller, touch, keyboard and the built-in on-screen keyboard in Big Picture and desktop mode.
- **Collections translations and cleanup**: the Collections manager and editor, including validation errors, are available in all 14 supported languages. Deleting a user profile now also deletes that profile's collections.

### Fixed

- **Flatpak Quick Menu controls**: in the Flatpak build, in-game screenshots now go through the desktop screenshot portal and are saved to Pictures and the game's gallery, with the host screenshot tools (Spectacle, grim, gnome-screenshot, scrot) as a fallback through the existing `flatpak-spawn --host` access. Volume, brightness and power modes now reach the host audio tools, KDE Plasma or systemd-logind brightness, and power-profiles-daemon instead of failing because those tools are missing from the runtime. The manifest adds narrow D-Bus access to KDE PowerManagement, systemd-logind and power-profiles-daemon only.
- **Linux volume without wpctl**: the Quick Menu now reads and sets volume, including mute, with PulseAudio's `pactl` when `wpctl` is unavailable, and reads the power mode from power-profiles-daemon over D-Bus when `powerprofilesctl` is missing.
- **Quick Menu screenshots**: during a game, OmniPlay temporarily minimizes to capture the game, then restores the Quick Menu. The screenshot stays in Pictures and is also added to that game's gallery. Taking screenshots in quick succession no longer overwrites an earlier screenshot.
- **Linux Quick Menu controls**: screenshots now support KDE Plasma's Spectacle, and brightness can be adjusted through KDE Plasma or systemd-logind when brightnessctl is unavailable.

## 0.11.0 - 2026-12-29

OmniPlay 0.11.0 brings a handheld-focused Big Picture mode for devices such as the ROG Ally X, a unified ROM library with emulation, a Proton and Wine manager for Linux, multiple user profiles with parental controls, and playtime statistics. It also makes game launches easier to troubleshoot and fixes Epic Games launches that stop right after starting.

### Added

- **Handheld Big Picture UX (ROG Ally X & Windows/Linux handhelds)**: hardware auto-detection, `--big-picture` boot & fast cold start, Modern Standby sleep/resume recovery, in-game Quick Menu (volume, brightness, driver-free power modes, Resume/Close game, screenshot), sticky top bar with battery & Wi-Fi, built-in controller On-Screen Keyboard, touch/swipe support, navigation haptics, and 120 Hz compositor-only animations.

- **ROM library & emulation**:
  - Added an `emulation` store backend (`omniplay-core::rom_library`): ROM folders added in Console Hub are scanned recursively by extension and folder name into NES, SNES, Nintendo 64, Game Boy, Game Boy Color, Game Boy Advance, Nintendo DS, Mega Drive / Genesis, PlayStation, PlayStation 2, PSP, GameCube, Wii, Switch and arcade. Cue sheets hide their `.bin` tracks, `.m3u` playlists group multi-disc sets, and BIOS folders are skipped.
  - ROMs join the unified library with a system badge and a controller-focusable system filter.
  - Detects installed emulators per OS (RetroArch and its cores, Dolphin, PCSX2, DuckStation, PPSSPP, melonDS, mGBA, Snes9x, Mesen, MAME, Switch emulators), including Flatpak apps on Linux, Program Files folders on Windows and `.app` bundles on macOS, and builds the right command line for each.
  - Per-system default emulator/core and per-game overrides, stored in `emulation.json`.
  - Box art from libretro-thumbnails by normalized name, cached locally with remembered misses and graceful fallback to local covers or the title card.
  - ROM launches go through the normal launch path with session tracking and exit-error reporting; ROM paths coming from the UI must resolve inside a configured ROM folder.
  - Reports missing PlayStation / PlayStation 2 BIOS files. OmniPlay never bundles or downloads ROMs or BIOS files.
  - ROM launches and the Console Hub ROM list respect parental controls, and Console Hub keeps launching previously supported systems such as Nintendo 3DS, Wii U and Dreamcast.

- **Compatibility tool manager (Linux)**:
  - Added `omniplay_core::runners`: detects Proton and Wine builds from Steam, `compatibilitytools.d` (GE-Proton and other custom tools), Heroic and Lutris (native and Flatpak) and system Wine, and reports umu-launcher availability.
  - Lists GE-Proton releases from the GitHub releases API and installs any of them with SHA-512 verification (`.sha512sum`), live download/verify/extract progress, staged extraction, and safe removal limited to GE-Proton directories inside `compatibilitytools.d`.
  - Global default runner (Settings → Proton) and per-game override (Game settings → Proton build) now accept Wine builds as well as Proton builds, including Heroic/Lutris Proton builds, and are applied at launch for Epic, GOG, Amazon, itch.io and manual games.
  - Per-game shader cache report (Proton `shadercache`, DXVK and VKD3D cache files, Steam `shadercache/<appid>`) with a **Clear shader cache** action in Game settings, plus shared Mesa/NVIDIA cache sizes and cleanup in Settings → Proton. Deletion only touches known cache paths and never follows symlinks.
  - The manager and shader cache controls are hidden on Windows and macOS.

- **Built-in launch log viewer**:
  - Captured stdout and stderr of every watched game launch (Wine, Proton, umu, Legendary, Heroic and native executables) into a per-game log under the OmniPlay data folder (`launch-logs/`), capped at 1 MB per session (most recent output kept) and keeping the last 5 sessions per game.
  - Added a controller-navigable **Launch log** viewer (monospace, scrollable, error lines highlighted, session browsing, copy to clipboard, refresh and clear) opened from the new **Launch log** button on the Game Detail page or from the **View log** action on launch-failure toasts.
  - Redacted authentication codes, tokens and passwords from recorded commands and output, and made log files readable only by their owner on Unix.
  - Added path-safe `list_launch_logs`, `read_launch_log` and `clear_launch_logs` Tauri commands (sanitized game folders, validated session ids, symlinks outside the logs folder rejected).

- **Multiple user profiles & parental controls**:
  - Added `omniplay_core::users`: local profiles with name, avatar and color, per-profile favorites, recent games, hidden games and UI preferences, stored in `profiles.json` (atomic writes, `0600` on Unix). Existing installs get a single default admin profile and behave exactly as before; older profile layouts are migrated on load.
  - Added a controller- and keyboard-navigable profile picker at startup (only when more than one profile exists) and a profile switcher in the guide sidebar.
  - Added parental controls for child profiles: allowed-games list or age-rating limit (admin-assigned ratings; unknown ratings fail closed), hidden games, daily play-time limit with a warning before the end, allowed play-hour windows, and blocks on store pages, purchase links and settings. Restrictions are enforced in the backend launch, install, store and settings commands.
  - Added an admin PIN required to leave a child profile or edit controls from it, stored as an Argon2id hash and verified in constant time, with a lockout after repeated failures.
  - Documented the feature in `docs/profiles.md`.

- **Playtime statistics**:
  - Recorded every play session (game id, store, title, start, end, duration) observed by the running-game watcher and the Steam session monitor in `sessions.json`, with a versioned, migration-safe format. Other trackers can plug in through `omniplay_core::sessions::record_session(game_id, store, title, start, end)`.
  - Added a controller-navigable **Stats** page: total playtime, per-game totals, last 7/30 days bar chart per local day (pure SVG), most played game, current and longest daily streaks, and a monthly recap card (hours, top games, new games played).
  - Imported Steam Web API lifetime playtime (and legacy `playtime.json` totals) as undated baselines so totals stay accurate without double counting sessions recorded by OmniPlay.
  - Showed the combined playtime on library cards, the hero and Game Detail.
  - The Stats page hides games that the active profile has hidden or that parental controls block.

- **Close Steam when game ends**: Steam games launched from OmniPlay now appear in the App Switcher while running and disappear when they end. **Settings → Steam → Close Steam when game ends** (default on) closes Steam started by OmniPlay after a configurable delay (default 30 seconds), waiting for cloud saves, downloads, and other games.

### Changed

- **Clearer help when a Windows game fails with system Wine on Linux**: The error notification explains that system Wine usually lacks DXVK and VKD3D-Proton and offers a button that opens Settings → Proton to install GE-Proton. Epic, GOG and Amazon games without a chosen runner automatically use an installed GE-Proton or Proton build (through umu-run when available), including GE-Proton installed while Steam was absent and GE-Proton from Heroic or Lutris.

- **Microsoft Store platform availability**: On Linux and macOS, Microsoft Store and PC Game Pass library scanning is skipped, and native installation and launching of these games are blocked in both the interface and the backend. Such games appear greyed out with a Windows-only badge, offer **Play in the cloud** when Xbox Cloud Gaming supports the title, and can be hidden with **Only playable**. Settings and Stores & accounts explain the limitation. Windows behaviour is unchanged. EA app, Ubisoft Connect, Battle.net and Rockstar Windows launchers now use Wine or Proton outside Windows and are never started directly there.

### Fixed

- **Fixed GE-Proton downloads for architecture-specific releases**: OmniPlay now downloads the GE-Proton archive and the matching checksum for the computer's CPU.

- **Fixed Epic Games launches that exit right after starting (for example Hob, "exited with code 53")**:
  - On Windows, when the Epic Games Launcher is installed, Epic games are now started through the `com.epicgames.launcher://apps/<AppName>?action=launch&silent=true` URI (opened with `explorer.exe`, so the query string never goes through `cmd.exe`). The launcher authenticates the game itself. Legendary's direct launch, which passes the Epic exchange-code arguments, remains the fallback and is still used on Linux and macOS.
  - Legendary paths are normalized (Windows separators on Linux) and resolved case-insensitively, so a manifest whose casing differs from the extracted files no longer points Wine at a file it cannot open. Wine reports that failure as exit code 53 (`STATUS_DLL_NOT_FOUND`).
  - The launch watcher now also reads stdout, follows the game process (by executable name or install directory) instead of a launcher or URI shim that exits right away, and does not report a failure when the shim exits after handing off to the game.
  - Exit code 53 is explained in the error message, and each Epic launch writes diagnostics (launch method, command line with Epic credentials redacted, exit code and its meaning, output) to `logs/launch/<game>.log` in the OmniPlay config folder, and records the launch method, whether the game process was observed and the exit code meaning in the built-in launch log viewer.
  - The "Arc Games" text under Hob is the developer/publisher from Epic's metadata, not a store: the Epic badge on the card is correct.

- **Accurate store logos**: Replaced approximate store icons with the official brand marks from Simple Icons, including Epic Games, GOG, Amazon, Xbox, Ubisoft Connect and Battle.net. Added neutral fallbacks for other sources and improved badge contrast and accessibility. Consistent logos now appear on game cards, store filters, store accounts, game details and multi-store badges.

- **Windows release builds**: load the Windows power mode functions at runtime, fixing the linker error that prevented Windows packages from building, and keep the app launchable on Windows versions without these functions.

- **macOS build checks**: fixed Clippy warnings that occurred only on macOS in Steam session handling.

## 0.10.0

- **Fixed Epic Games launch failures reported as "fsync: up and running"**:
  - `watch_game_child` treated every non-zero exit as a failed launch and used `backends::last_error_line` on the game's stderr, so the informational Wine/Proton startup line `fsync: up and running.` (or unrelated noise such as ProtonFixes warnings and Xalia crash reports) was shown as the error, and games that simply quit with a non-zero code were reported as "Failed to launch".
  - Added `launch_status`: informational Wine, Proton, umu, DXVK, gamescope and winetricks output is never used as an error message; the real cause (for example a missing DLL or a missing executable) is picked instead, falling back to the exit code.
  - A non-zero exit is only reported as a failed launch when it happens within 20 seconds of starting; later non-zero exits, and exits after closing the game from the App Switcher, are treated as a normal close and playtime is still recorded.
  - Every launch is stamped with an `OMNIPLAY_SESSION` token; the watcher keeps the game marked as running while any process of that session is alive, so forking launchers no longer end tracking early, and "Close Game" also terminates detached Wine/Proton processes.
  - Applies to every watched launch path: Epic (Legendary direct launch), GOG, Amazon, itch.io and manual games.

Security hardening, wired per-game performance & upscaling profiles, live running-game App Switcher, universal controller navigation, Invisible Steam, controller remapping, and Game Detail library insights:

- **Security & reliability hardening**:
  - Tightened `launch::is_safe_uri` to reject control characters, whitespace, parentheses, and `!`, and made `launch::build_command` return `None` instead of spawning an empty `cmd.exe` on unsafe `StoreUri` values.
  - Created `config.json` atomically with `0600` permissions on Unix via `OpenOptionsExt::mode(0o600)` to eliminate the TOCTOU window for saved API keys.
  - Enforced strict parsed-URL host (`www.xbox.com`) and `/play` path validation in `launch_xbox_cloud`.
  - Removed the hardcoded `country=FR&allowCountries=FR` query restriction from `fetch_free_games` and added a 12-second HTTP timeout.
  - Escaped single quotes in `escapeHtml()`, hardened `safeArtUrl()` against quotes/parentheses/control characters, and applied `safeArtUrl()` to Game Detail poster artwork.
- **Per-game performance, upscaling & custom prefix wiring**:
  - Extended `GameOptions` with `perf_profile`, `fps_cap`, `upscaler`, `render_resolution`, `upscale_quality`, and `custom_prefix`, persisted to `games.json` and applied during game launch (`gamescope` render/output resolution, FPS cap, FSR sharpness, `ENABLE_VKBASALT`, MangoHud `fps_limit`, and custom Proton/Wine prefix directory).
  - Added **Performance profile** and **FPS cap** selectors to the Game Settings panel.
- **Live running-game App Switcher & Quick Resume**:
  - Tracked the active game's ID, title, and PID in `AppState`, emitted `game-started` events, and added `get_running_game` / `stop_running_game` commands.
  - Highlighted the running game in the App Switcher with a `RUNNING NOW` badge, `A Resume`, `X Close Game`, and full gamepad + keyboard carousel navigation.
- **Controller-first UX & core module wiring**:
  - Made all modal overlays and drawers (Quit / Power Menu, App Switcher, Quick Console, First-Run Welcome) navigable by gamepad and keyboard with automatic initial focus and no background input bleed.
  - Wired `omniplay_core::handheld::recommend_perf` into the Quick Console telemetry card and `omniplay_core::shuffle::pick_for_time` into *Surprise Me!*.
- **Invisible Steam (background mode) & optional SteamCMD downloads**:
  - Added `omniplay-core::steam_client` with per-OS silent Steam launch (`-silent -nofriendsui -nochatui`, macOS `open -g -j`, Linux native & Flatpak), readiness polling, graceful `-shutdown`, and lifecycle state machine (default enabled; keeps DRM/Steamworks, Proton, and cloud saves working without showing the Steam UI).
  - Extended `omniplay-core::steam` with `StateFlags` and byte-level `appmanifest_*.acf` install progress parsing, streaming live Steam install progress into OmniPlay's Downloads panel.
  - Added optional SteamCMD detection, terminal-based Steam Guard login hand-off (no passwords ever stored), live progress parsing, and automatic `appmanifest_*.acf` sync into the primary Steam library folder.
  - Added controller-navigable **Settings → Steam** page with live client status, Start/Shut down controls, background/startup/shutdown toggles, and SteamCMD configuration, plus `docs/steam-invisible.md`.
- **Game Detail library insights (HowLongToBeat, Achievements & Screenshots)**:
  - Added `omniplay_core::hltb` with 10-second HTTP timeouts, 14-day persistent local cache (`hltb_cache.json`), title-similarity matching, graceful offline fallback, and wiring into both Game Detail (*Main Story*, *Main + Sides*, *Completionist*) and *Surprise Me!* session-length filtering.
  - Added `omniplay_core::achievements` using the official Steam Web API (`GetPlayerAchievements`, `GetSchemaForGame`, `GetGlobalAchievementPercentagesForApp`) with 6-hour local caching, icons, unlock timestamps, global rarity percentages, and graceful degradation for non-Steam stores or unconfigured API keys.
  - Added `omniplay_core::screenshots` scanning Steam userdata screenshots, OmniPlay per-game captures, and game `screenshots/` directories with cross-platform safe `file://` URLs, native screenshot import, and a fullscreen controller-navigable lightbox (`#shot-lightbox`).
  - Added a 1-click **Prime Gaming ↗** button in the Weekly Free Games panel (live Amazon Prime Gaming drops were skipped because `gaming.amazon.com/graphql` returns HTTP 403 without session cookies and no public unauthenticated API exists).
- **Per-game & global controller remapping**:
  - Extended `omniplay_core::controllers::ControllerProfile` with built-in presets (*Nintendo Swap*, *Bumper Jumper*, *Tactical*, *Handheld Back Paddles*, *Inverted Camera*), profile sanitization, and cross-platform `SDL_GAMECONTROLLERCONFIG` + `OMNIPLAY_CONTROLLER_*` launch environment generation.
  - Persisted per-game `controller_profile` in `GameOptions` (`games.json`) and global `default_controller_profile` in `AppConfig` (`config.json`), with automatic per-game override vs. global default inheritance resolved at launch.
  - Added a controller-navigable 18-button remapping, deadzone stepper, Y-axis inversion, and Turbo editor to both **Game Settings** and **Settings → Controller**, plus gamepad `A`/`X` cycling for focused dropdowns in panels.
- **CI & release packaging**: modernized GitHub workflows, pinned macOS runners to `macos-15`, fixed the Windows release-notes encoding failure, and made Flatpak publishing independent of unrelated platform build failures.
- **Docs**: updated `docs/roadmap.md` to match what shipped in v0.10.0 and what remains for v1.0.0.

## 0.9.0

Security hardening, integrated **Xbox Cloud Gaming (Game Pass)**, **Weekly Free Games tracker**, **Xbox Ally X App Switcher**, **Smart Shelves**, and **Console Power Menu**:

- **Security hardening (5 fixes)**:
  - Enabled a strict Content Security Policy (CSP) in `tauri.conf.json` (replacing `csp: null`).
  - Added strict URI scheme allowlist & shell metacharacter filtering (`launch::is_safe_uri`) before invoking `cmd /C start` on Windows.
  - Added process name validation & critical OS/OmniPlay process protection (`gaming_mode::is_safe_process_name`) for Gaming Mode.
  - Restricted `config.json` to `0600` (owner-only) on Unix to protect saved API keys.
  - Added `safeArtUrl()` validation in the UI for all artwork URLs.
- **☁️ Xbox Cloud Gaming (Game Pass) + Xodus / OpenXCloud / Greenlight detection**:
  - Dedicated **Cloud Gaming** section in the Xbox sidebar that opens `https://www.xbox.com/play` inside an OmniPlay window with native controller support, plus 1-click quick launch for popular Cloud titles (including free-to-play Fortnite) and automatic detection of local **Xodus**, **OpenXCloud**, and **Greenlight** companions.
- **🎁 Weekly Free Games tracker**:
  - Live **Free Games** panel powered by the official Epic Games Store promotions API with HD banners, expiration dates, and 1-click claim links.
- **🎮 Xbox Ally X App Switcher / Quick Resume (`Tab`)**:
  - Full-screen carousel overlay showing recent/installed games with Xbox cyan focus ring and instant launch.
- **⏻ Console Power Menu & Smart Shelves**:
  - Added **Sleep**, **Restart**, and **Shut down** actions directly in the Quit dialog for controller-only living room / handheld setups, plus a dynamic **Quick installs (< 10 GB)** smart shelf on Home.

## 0.8.0

Full **Xbox-style Game Detail Sheet**, **automatic background HD cover fetching**, and 100% green cross-platform CI:

- **Full Xbox-style Game Detail Sheet (`Details` / `I`)**:
  - Dedicated full-screen game page with blurred HD hero backdrop, crisp `2:3` poster cover, store/installed/ProtonDB badges, Play/Install, Favorite, Game Settings, and Uninstall buttons.
  - 4-card stats bar (**Playtime**, **Install size**, **Store(s)**, **Install folder**) plus full game description & notes.
- **Automatic background HD covers (`auto_fetch_artwork`)**:
  - Silently fetches missing HD covers, banners, and hero art in the background on startup (via public Steam Store search + optional SteamGridDB), saves them permanently to `artwork.json`, and streams live `artwork-updated` events into the UI with zero reload.
  - Added a 1-click **✨ Fetch HD covers** button in **Settings → Library** for on-demand batches.
- **Clean macOS CI**: fixed `dead_code` lint on `KNOWN_BG_APPS` in `gaming_mode.rs`.

## 0.7.0

Complete **Xbox PC App + Xbox Full Screen Experience** UI redesign:

- **Xbox PC App Desktop layout**:
  - Matte charcoal surface (`#15181c` / `#1d2126`) with **Xbox Green** accent by default.
  - Permanent fixed left sidebar (`236px`) with `OmniPlay PC GAMING` header, quick **Gaming Mode** & **Settings** icon buttons, clean navigation (**Home**, **Library**, **Stores**, **Console Hub**, **Add a game**), an integrated **Most Recent** games list with square thumbnails & store names, and bottom **Downloads / Big Picture / Quit** actions.
  - Centered search pill in the top bar with zero clutter.
- **Xbox Full Screen Experience (Big Picture)**:
  - Console top bar with **`LB` / `RB`** bumper indicators (and real gamepad `LB`/`RB` tab switching!).
  - Clean cyan Xbox focus ring on the active game tile and icon-only store badges.
  - Bottom **Big Picture | Desktop** switcher dock (`F10`) to jump between console full-screen and desktop views in one click.

## 0.6.0

Real Epic Games direct launcher fix, Big Picture Console default mode, authentic store brand icons, and complete 14-language UI translation:

- **Fixed Epic Games & Windows game launching (Hob and all Epic/GOG/Amazon titles)**:
  - Replaced fire-and-forget `legendary launch` (`subprocess.Popen(..., shell=True)`) with **`legendary launch --skip-version-check --json`** (`DirectLaunchPlan`) so OmniPlay spawns the real game executable directly with its exact working directory, Epic auth tokens, and real process tracking.
  - Removed `CREATE_NO_WINDOW` when spawning game processes (`BackendCommand::command_visible()`) so Windows GUI / DirectX / Unreal games are never suppressed or closed on launch.
- **Console-first Big Picture by default (`F10`)**:
  - OmniPlay now opens directly in immersive **Big Picture** console mode by default, with a 1-click **Desktop / Big Picture** toggle (`F10`).
  - Crisp, recognizable vector brand logos & official colors for **Steam**, **Epic Games**, **GOG**, **Amazon Prime**, **itch.io**, **EA**, **Ubisoft**, **Xbox**, and **Battle.net**.
  - Clean icon-only store badge on game cards — zero text overlap over artwork.
- **100% localized modals & screens (14 languages)**:
  - Translated the **Quit OmniPlay** dialog (*Quitter OmniPlay ? / Rester / Quitter*), **Welcome** screen, **Stores** cards & buttons, **Game Settings**, and **Footer** across all 14 languages.

## 0.5.1

- **Fixed in-app auto-updater**: `checkForUpdates()` now reads `decision.status === "update_available"` (matching Rust's `#[serde(tag = "status", rename_all = "snake_case")]`) instead of `decision.kind`, unlocking the 1-click **Install update** button and update banner.
- **Direct update installation in Settings**: added an **Install update** button and live progress bar directly inside **Settings → Updates**.
- **Automatic GitHub Release notes**: releases now automatically populate their description from `CHANGELOG.md`.

## 0.5.0

Major launch reliability fix, console-grade UI/UX overhaul, true Big Picture Mode, interactive Gaming Mode slide-over drawer, and 14-language localization:

- **Fixed game launching & real error diagnostics**:
  - Pass `--skip-version-check` to `legendary launch` so Epic Games titles no longer exit immediately on metadata/version mismatch.
  - Auto-create Linux Proton prefix directories (`STEAM_COMPAT_DATA_PATH`) and set `STEAM_COMPAT_APP_ID=0` / `SteamAppId=0` before launching.
  - Skip Wine/Proton wrapper for native Linux GOG installs, and validate `wine` availability before falling back on Linux.
  - Capture `stderr` and exit status of launched games so any failure displays the exact error in a clear red toast instead of silently saying `"<game> closed."`.
- **Console-grade UI/UX & true Big Picture Mode (`F10`)**:
  - Decluttered top bar and left navigation rail — eliminated duplicate buttons.
  - Dedicated **Big Picture Mode** (`🎮 Big Picture` / `F10`) hiding the desktop rail with a dramatic full-bleed Hero, larger console tiles, pulsing focus glow, and gamepad-first layout.
  - Specular glass card polish, subtle row accent markers, and smooth transitions.
- **Interactive Gaming Mode Slide-Over Drawer (`G` / Guide button)**:
  - Slides smoothly over your library (Xbox / SteamOS Quick Access style) instead of hiding it.
  - Live **RAM**, **Battery**, and **Disk** telemetry plus automatic detection of running background apps (Chrome, Discord, Firefox, Spotify, OneDrive, Teams, Epic/EA/Ubisoft launchers…) with live RAM usage and 1-click checkboxes to pause while gaming.
- **14 Languages built in with OS auto-detection**:
  - English, Français, Español, Deutsch, Italiano, Português, Nederlands, Polski, Русский, 日本語, 한국어, 简体中文, Türkçe, and العربية (with RTL layout support), switching live without restarting.

## 0.4.1

- **Integrated Recomp Launcher**: scan folders or browse for static recompilation & native port executables (**Zelda64Recomp**, **StarFox64Recomp**, **MarioKart64Recomp**, **Goemon64Recomp**, **UnleashedRecomp**, **Ship of Harkinian**, **2Ship2Harkinian**, **OpenGOAL**, **SM64**, **Perfect Dark PC**, **OpenMW**, **DevilutionX**) with automatic identification and unified Big Screen library integration.
- **Switch 1 & multi-console emulators**: full **Nintendo Switch (Switch 1)** ROM scanning (`.nsp`, `.xci`, `.nro`, `.nca`) and auto-detection for **Ryujinx**, **Eden**, **Citron**, **Sudachi**, **Suyu**, **Torzu**, and **Yuzu**, alongside **Dolphin**, **Cemu**, **PCSX2**, **RPCS3**, **DuckStation**, **PPSSPP**, **Azahar/Citra**, **melonDS**, **mGBA**, **Flycast**, **Xenia**, **xemu**, **Vita3K**, and **RetroArch** — with direct 1-click ROM launching.

## 0.4.0

Console-grade upgrade: real store logos & artwork search, native file/folder pickers, reversible Gaming Mode, real session playtime tracking, and the Console Hub:

- **Real SVG store logos & artwork search**: crisp brand logos for Steam, Epic Games, GOG, Amazon Prime Gaming, itch.io, EA, Ubisoft, Xbox, Battle.net and Manual everywhere in the UI; 1-click free real cover/hero search (Steam Store + optional SteamGridDB) and custom local image import with persistent art cache.
- **Native OS file & folder pickers + Drag & Drop**: powered by `tauri-plugin-dialog` — click **Browse…** to pick executables (auto-fills title & launch profile), install folders, extra scan folders, ROM folders, Save Sync folders, or cover images, or drag & drop a game directly onto OmniPlay, plus 1-click OS game shortcut import.
- **Reversible Gaming Mode & Quick Console (`G` / Guide button)**: switches to High Performance power plan, inhibits sleep/screen lock, optionally pauses user-chosen background apps while playing, and automatically restores everything when your game exits. Includes live battery, power profile, running game, and free disk space telemetry.
- **Real playtime tracking**: tracks actual session duration when spawned games exit and updates your library live.
- **Console Hub**: Emulators & ROM scanner (SNES, PS1, PS2, GBA, GameCube, Switch, etc.), Storage breakdown & 1-click orphan Proton prefix cleanup, Universal Save Sync snapshots (NAS / Nextcloud / USB / folder), and PC → Handheld streaming with **Wake-on-LAN** and **Moonlight** launch.
- **Smart library & controller polish**: automatic multi-store duplicate merging, **Unplayed** tab, **Surprise Me!** random picker, dynamic **Xbox / PlayStation / Nintendo** button glyphs, and subtle toggleable console UI sounds.

## 0.3.0

Major overhaul of store connections, in-app downloads, persisted options, and the Big Screen interface:

- **One-click in-app store sign-in**: Epic Games, GOG, and Amazon Prime Gaming now sign in inside a dedicated OmniPlay WebView window that captures the OAuth redirect automatically — no terminal popups, no manual code copying. Includes engine auto-install, account display name, and one-click Disconnect.
- **In-app API keys for Steam & itch.io**: save your Steam Web API key (with automatic `SteamID64` detection) and itch.io API key directly in Stores to unlock your full owned libraries.
- **Real libraries with artwork**: full JSON parsing with cover/banner/hero art for Epic (`legendary list --json`), GOG (owned games via GOG API + installed scan), Amazon (`nile`), and Steam (canonicalized roots + CDN art).
- **In-app downloads & uninstall**: Epic, GOG, and Amazon games download directly inside OmniPlay with live progress (`%`, speed, ETA), a dedicated Downloads panel, Cancel, and Uninstall.
- **Persisted Rust configuration & real per-game options**: install folder, default Proton, extra scan folders, and per-game launch options (Proton build, `umu-run`, Feral GameMode, MangoHud, gamescope FSR, launch args, env vars, offline mode) are persisted on disk and applied when launching.
- **GE-Proton installer & ProtonDB**: one-click download of the latest GE-Proton in Settings → Proton, plus live ProtonDB ratings in Game Settings.
- **Big Screen UI redesign**: collapsible SVG navigation rail, cinematic full-bleed Hero with dynamic ambient backdrop, 16:10 game cards with progress strips, revamped Stores & Accounts screen, FR/EN interface translation, and full keyboard/gamepad navigation.
- **Stronger CI**: CI now validates UI QA guardrails and checks the Tauri shell (`rustfmt` + `clippy -D warnings`) on Linux, Windows, and macOS.

## 0.2.3

A real launcher finish, from the first real installs:

- **New icon and art direction**: a glowing portal ring
  (violet/magenta/cyan) around a bold play triangle on a
  deep-night gradient, generated at build time like before,
  readable down to 16 px. Same palette as the interface.
- **Window controls**: minimize, fullscreen/windowed and quit
  in the guide and the top bar. B/Esc closes panels first and
  asks to quit at home; quitting during a download always
  asks for confirmation.
- **Real Settings screen**, gamepad navigable, applied
  immediately and persisted: General (language, start at
  sign-in, start fullscreen, confirm quit), Appearance
  (accent theme, tile size, text size, dynamic backdrop,
  animations, clock), Library (stores, extra scan folders,
  hide not-installed), Downloads (folder, speed limit,
  parallelism, pause while playing), Controller (stick
  deadzone, A/B/X/Y remapping, vibration test), Proton
  (default build, umu preference), Updates (channel,
  auto-check), About (version, engine licenses, reset).
- **CSS finish**: styled inputs/selects/checkboxes/sliders
  everywhere, panel animations, designed empty state and
  quit dialog — no raw HTML surfaces left.
- **Flatpak bundle in the release**: a real `.flatpak`
  asset built by CI, icon included.
- Fixed: hero and guide buttons were wired inside another
  click handler and only worked after clicking text size.


## 0.2.2

Backend engines are integrated, not a manual chore:

- **Install & connect** in Stores for Epic, GOG and Amazon:
  OmniPlay downloads the official Legendary / gogdl / Nile
  release binary for your OS and architecture from upstream
  GitHub, verifies the published SHA-256 checksum, stores it in
  its own data folder, shows download progress, then opens
  sign-in — one click, nothing to put on your PATH.
- The managed engine takes priority over a system install;
  system copies still work as fallback. Game launches use the
  resolved engine path.
- CLI equivalent: `omniplay backend <epic|gog|amazon>
  install-engine`.
- Legendary upstream moved to `legendary-gl/legendary`; links
  updated. All three engines are GPL-3.0 and credited.
- **One launcher, no base launchers**: games install from
  OmniPlay itself (Epic/GOG/Amazon through their engines, Steam
  through its handler) and launch without opening the official
  clients where the engine allows it. GOG sign-in accepts the
  authorization code pasted inside OmniPlay.
- **Big Screen redesign**: hero for the focused game with its
  blurred cover as backdrop, glass surfaces, store colors and
  badges, elegant gamepad focus, short store cards with folded
  details — no more walls of text. Simple mode stays clean.
  Xbox-inspired home (layout only, no Microsoft assets): dynamic
  fullscreen backdrop from the focused game, horizontal tile rows
  (Continue, Recent, Favorites, All games, Stores), enlarged
  focused tile, minimal top bar with clock, side guide rail, and
  colored Xbox pad buttons in the footer.

## 0.2.1

Fixes from the first real install (Steam library shown, games did
not launch, no way to add a store, features invisible):

- **Launch fixed**: store URIs (`steam://rungameid/...`) were
  spawned as if they were programs, so nothing started. They now go
  through the OS handler (`cmd /C start` on Windows, `open` on
  macOS, `xdg-open` on Linux). Epic/Amazon backend launches
  (`legendary launch`, `nile launch`) are real commands now too.
- **Errors are shown**: launching, scanning, connecting a store and
  adding a game report success or the exact failure in a toast;
  nothing is swallowed, and a failed scan no longer swaps in demo
  games. Visible Play button on the focused game.
- **Stores & accounts screen** in the header (both modes): Steam,
  Epic, GOG, Amazon, itch.io, EA, Ubisoft, Xbox, Battle.net and
  Manual, each with its honest state (ready, backend tool missing
  with install link, not detected, detect-only), game count, scan
  notes, Connect (backend sign-in in a terminal) and Rescan.
  Manual game addition lives there too.
- **Every feature visible**: Advanced mode is now a grouped catalog
  of all core modules; each entry opens a panel with its honest
  state (working vs tested logic with wiring in progress) and a
  jump to the real screen where one exists. UI QA fails if a core
  module is missing from the catalog or the UI invokes a shell
  command that does not exist.
- Keyboard shortcuts no longer hijack typing in settings fields;
  left-stick navigation and Y-button game settings actually wired,
  as the footer always promised.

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
