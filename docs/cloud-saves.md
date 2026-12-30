# Epic & GOG Cloud Saves

OmniPlay synchronizes cloud saves for **Epic Games** (via Legendary) and **GOG** (via `gogdl`), bringing the same automatic pre-launch and post-exit experience that Steam Cloud provides, with conservative data-safety guarantees.

## How it works

- **Epic Games**: uses `legendary list-saves` and `legendary sync-saves`. OmniPlay discovers the game's save folder from Legendary's `installed.json` or `metadata/<app_name>.json` (`CloudSaveFolder` / `CloudSaveFolder_MAC`), expanding placeholders such as `{AppData}`, `{InstallDir}`, `{UserDir}`, `{UserSavedGames}`, and `{EpicID}` against native OS folders or the game's Wine/Proton prefix on Linux.
- **GOG**: uses `gogdl save-sync`. OmniPlay reads `clientId` from `goggame-<id>.info` inside the game's install folder, fetches (and caches for 24h) the cloud storage locations from GOG's remote-config API, and expands placeholders such as `<?SAVED_GAMES?>`, `<?DOCUMENTS?>`, `<?LOCAL_APP_DATA?>`, and `<?INSTALL?>`.
- **Steam**: Steam games display a read-only **Steam Cloud** status badge in Game Details since Steam manages their cloud sync natively.

## Lifecycle

1. **Before launch**: when launching an Epic or GOG game with cloud saves enabled (and not launched in offline mode), OmniPlay checks for newer cloud saves.
   - If only the cloud save changed, OmniPlay backs up local saves first and downloads the cloud save.
   - If only local saves changed, OmniPlay keeps the local saves so launch is never overwritten and uploads after exit.
   - If a network or engine error occurs (for example, playing offline on a handheld), OmniPlay records the error, shows a non-blocking notice, and still launches the game.
   - If a **conflict** is detected, launch pauses and OmniPlay opens the **Cloud save conflict** dialog.
2. **After exit**: after a normal game exit, OmniPlay uploads updated local saves in the background and notifies you if a conflict or error occurs.

## Data safety & conflict resolution

- **Never silently overwrite**: OmniPlay keeps a content-fingerprinted snapshot of the local save folder from the last successful sync. If both local saves and cloud saves changed since the last sync — or on the first sync when both local files and cloud saves already exist — OmniPlay stops and asks you to choose:
  - **Use cloud saves** (backs up local saves, then downloads from the cloud)
  - **Keep local saves** (uploads local saves to the cloud)
  - **Launch without syncing / Skip sync**
  - **Cancel**
- **Automatic local backups**: before every cloud download (automatic or user-confirmed), OmniPlay copies the existing local save directory into `<config_dir>/cloud-save-backups/<game_id>/`. If creating the backup fails, the download is aborted. Up to 10 backups are kept per game, always preserving the oldest backup. You can restore any backup directly from **Game Details → Cloud saves → Local backups** (restoring also creates a safety backup of the current files first).

## Per-game settings

Open any Epic or GOG game's **Game Details** sheet to:
- Toggle cloud saves on or off for that game (respects parental controls' "block settings" rule).
- Trigger a manual **Sync now** or resolve a pending conflict.
- Set a **custom save folder path** (with on-screen keyboard support in Big Picture mode) if auto-detection cannot resolve a game's save path.
- Inspect and restore local backups.
