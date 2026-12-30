# Achievements in OmniPlay

OmniPlay displays per-game achievements inside **Game Detail** with progress bars, unlock timestamps, achievement icons, and global rarity percentages. Results are cached locally in `achievements_cache.json` (6-hour TTL) with automatic offline fallback to cached data.

## Supported Providers

### Steam
- Uses the official Steam Web API (`ISteamUserStats`: `GetPlayerAchievements`, `GetSchemaForGame`, `GetGlobalAchievementPercentagesForApp`).
- Requires a Steam Web API key and SteamID64 configured in **Stores & accounts → Steam** (or `OMNIPLAY_STEAM_API_KEY` / `OMNIPLAY_STEAM_ID`).

### GOG
- Uses OmniPlay's existing GOG OAuth integration (`gogdl auth` access token and GOG user ID) to query GOG Galaxy's achievements endpoint (`gameplay.gog.com/clients/{client_id}/users/{user_id}/achievements`).
- Resolves the Galaxy `clientId` from the installed game's `goggame-<id>.info` manifest when present, falling back to the GOG product ID.
- **Limitations**: Some GOG titles have no Galaxy achievements, and uninstalled titles whose Galaxy `clientId` differs from their product ID may require installing the game first so `goggame-<id>.info` is available locally.

### Epic Games
- Uses OmniPlay's existing Legendary integration (`user.json` for the account ID / OAuth token and `metadata/<app_name>.json` for the Epic `sandboxId`) to query Epic's GraphQL endpoint (`launcher.store.epicgames.com/graphql`).
- Fetches the game's achievement definitions (`Achievement.productAchievementsRecordBySandbox`) and attempts to merge personal unlock state (`PlayerProfile.playerProfile.productAchievements`).
- **Honest limitations**: Epic Games does not offer a public third-party achievements API, and Epic's GraphQL endpoint may restrict Legendary's launcher OAuth token or block non-browser requests. When player-progress queries are rejected but the achievement catalog succeeds, OmniPlay displays the game's achievement catalog with an explicit notice. When Epic rejects both requests, OmniPlay degrades gracefully to cached data or an informative status message.

### RetroAchievements (Emulated ROMs)
- Configure your **RetroAchievements username** and **Web API key** (from `retroachievements.org/settings`) in **Settings → Library → RetroAchievements** (or via `OMNIPLAY_RA_USERNAME` / `OMNIPLAY_RA_API_KEY`).
- Credentials are stored in `config.json` with owner-only (`0600`) permissions on Unix, are never sent back to the webview as plaintext, and are never logged.
- Per-console game/hash lists (`API_GetGameList.php`) are cached locally for 7 days (`ra_gamelist_<console_id>.json`) to respect RetroAchievements bandwidth guidelines.
- **ROM matching**:
  - **Exact MD5 hash matching** (following `rcheevos` rules): NES (16-byte iNES header stripped), SNES (512-byte copier header stripped), N64 (`.v64` and `.n64` byte-swapped formats normalized to big-endian `.z64`), Game Boy, Game Boy Color, Game Boy Advance, and Sega Genesis / Mega Drive.
  - **Normalized title fallback**: Disc-based and arcade systems (PS1, PS2, PSP, GameCube, Dreamcast, Nintendo DS, Nintendo 3DS, Arcade) use console-specific executable/filesystem hashing in `rcheevos`, so OmniPlay matches them against the cached RetroAchievements console list by normalized title and notes when title matching was used.
  - **Unsupported consoles**: Wii, Wii U, and Nintendo Switch are not tracked on RetroAchievements and report an honest unavailable message.
