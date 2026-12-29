# Invisible Steam (Background Mode & SteamCMD)

OmniPlay lets you browse, install, uninstall, and launch your Steam library
without seeing the Steam desktop UI — while keeping **DRM / Steamworks**,
Steam Cloud saves, Workshop, and Proton working normally.

## Why Steam Still Runs in the Background (DRM & Steamworks)

OmniPlay **never** circumvents DRM, Steamworks, or anti-cheat. Most Steam
games require the official Steam client process to be running to verify
ownership and provide Steamworks APIs (achievements, cloud saves, multiplayer,
input). Invisible Steam keeps the official Steam client running silently in
the background so you stay inside OmniPlay's Big Screen interface.

## How It Works per OS

When **Run Steam silently in the background** is enabled (default: **on**,
configurable in **Settings → Steam**):

| Platform | Startup Command | URI Dispatch | Shutdown |
|---|---|---|---|
| **Windows** | `steam.exe -silent -nofriendsui -nochatui` | `steam.exe -silent steam://...` | `steam.exe -shutdown` |
| **Linux (native)** | `steam -silent -nofriendsui -nochatui` | `steam -silent steam://...` | `steam -shutdown` |
| **Linux (Flatpak)** | `flatpak run com.valvesoftware.Steam -silent -nofriendsui -nochatui` | `flatpak run com.valvesoftware.Steam -silent steam://...` | `flatpak run com.valvesoftware.Steam -shutdown` |
| **macOS** | `open -g -j -a Steam --args -silent -nofriendsui -nochatui` | `open -g -j -a Steam --args -silent steam://...` | `steam_osx -shutdown` |

> Note: Valve removed the legacy `-no-browser` flag in 2023 when the modern
> CEF UI replaced VGUI, so OmniPlay intentionally does not pass it. On macOS,
> `open -g -j` keeps Steam in the background and hidden so it does not steal
> focus from OmniPlay's fullscreen window.

### Lifecycle Options (Settings → Steam)

- **Run Steam silently in the background** (default on): starts Steam hidden
  on demand whenever you launch, install, or uninstall a Steam game, waits
  until the client is ready, and dispatches the `steam://` URI silently.
- **Start Steam silently when OmniPlay opens** (default off): warms up Steam
  in the background at startup for faster first launches.
- **Shut down Steam when closing OmniPlay** (default off): gracefully runs
  `-shutdown` on exit — **only** if OmniPlay itself started Steam (a Steam
  session you opened manually is never closed).
- **Close Steam when game ends** (default on): closes Steam a configurable
  time (default 30 seconds) after a Steam game launched from OmniPlay ends.
  This is independent of closing Steam when OmniPlay exits.
- **Steam not installed**: if no local Steam client is detected, OmniPlay
  displays a clear message directing you to install Steam.

## Game Sessions & Closing Steam After a Game

Steam starts games through its own client, so OmniPlay monitors the session
separately from the command that sent the URI:

| Platform | Detection |
|---|---|
| **Windows** | `HKCU\Software\Valve\Steam\RunningAppID`, supplemented by scanning processes for executables in Steam game folders |
| **Linux (native and Flatpak)** | `RunningAppID` in `~/.steam/registry.vdf` (or `~/.var/app/com.valvesoftware.Steam/.steam/registry.vdf` for Flatpak), plus process scanning. Current Linux Steam clients often leave `RunningAppID` at zero, so OmniPlay always also checks Steam's `reaper SteamLaunch AppId=…` processes, game folders, and Steam's app-identifier environment variables. |
| **macOS** | Process scanning for executables in the game's Steam installation folders |

Once the game is detected, it appears as **RUNNING NOW** in the App Switcher
and disappears shortly after it ends. **Close Game** in the App Switcher
closes the detected game processes without directly closing Steam. OmniPlay
also records the session's playtime. Tracking and App Switcher updates work
even when automatic closing is disabled.

When **Close Steam when game ends** is on:

1. OmniPlay waits for the configured delay after the game ends (default
   30 seconds; choices in Settings are 5, 15, 30, 60, 120, or 300 seconds).
2. It continues waiting while any other Steam game is running or launching,
   while another game is tracked by OmniPlay, or while Steam has active
   downloads, updates, or cloud synchronization. Downloads and updates are
   read from `appmanifest_*.acf`; cloud activity is read from new entries in
   Steam's `logs/cloud_log.txt`. A merely pending or paused update does not
   keep Steam open.
3. It checks everything once more and runs the platform's graceful
   `-shutdown` command, **only if OmniPlay started this Steam client**.

Steam is left running if you opened it yourself, if the launched game is
never detected (OmniPlay stops watching after 10 minutes without launch
activity), or if a detected cloud sync never reports completion within
10 minutes of its last activity. If you launch another Steam game during the
delay, Steam stays open for that game.

## Installs, Uninstalls & Progress Tracking

- Clicking **Install** on an owned Steam game dispatches
  `steam://install/<appid>` through the hidden client and polls your Steam
  library's `libraryfolders.vdf` and `steamapps/appmanifest_<appid>.acf`
  (`StateFlags`, `BytesDownloaded`, `BytesToDownload`, `BytesStaged`,
  `BytesToStage`) to stream live progress into OmniPlay's Downloads panel.
- Clicking **Uninstall** dispatches `steam://uninstall/<appid>` through the
  hidden client.
- Note that Steam itself may still display a first-time install confirmation
  or login dialog if you are not signed in to Steam on that machine.

## Optional: SteamCMD Download Path (Advanced)

Power users who want completely headless CLI downloads can install Valve's
official **SteamCMD** binary separately (OmniPlay never bundles SteamCMD
binaries):

1. Install `steamcmd` for your OS (e.g. `apt install steamcmd`,
   `brew install steamcmd`, or Valve's official archive on Windows).
2. Open **Settings → Steam** and verify SteamCMD is detected (or pick a custom
   path with **Browse…**).
3. Enter your Steam account username (optional; defaults to `anonymous` for
   free/dedicated apps). **OmniPlay never asks for or stores your Steam
   password.**
4. Click **Sign in with SteamCMD…** once to open your system terminal and
   complete password + Steam Guard authentication directly with SteamCMD so
   SteamCMD caches your login token.
5. Enable **Prefer SteamCMD for Steam game downloads**.

SteamCMD downloads into your primary Steam library's
`steamapps/common/<game>` folder, and OmniPlay copies and syncs the
generated `appmanifest_<appid>.acf` into `steamapps/` so the background
Steam client immediately recognizes the game for DRM/Steamworks play.
