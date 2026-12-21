# Feature modules: what is implemented, what is roadmap

OmniPlay grows by tested core logic first, then platform wiring.
Every module below is pure, unit-tested Rust in
`crates/omniplay-core/src/`. Where a feature needs an OS facility, a
store account or a network transport, that part is listed as
roadmap instead of being faked.

## Stores

- **itch.io** (`itch.rs`): local scan of the official app
  (`db/butler.db` caves + install locations + verdict executables,
  `.itch/receipt.json.gz` receipts as fallback), direct launch
  (Windows builds on Linux go through Proton/umu), playtime and
  covers from local metadata. Owned library via the documented
  `api.itch.io/profile/owned-keys` endpoint with the user's own API
  key (`OMNIPLAY_ITCH_API_KEY` environment variable for now,
  settings field later). Installs/updates still happen in the
  official app; butlerd integration is roadmap.

## Library and social

- Save sync PC/handheld via NAS (`savesync.rs`): snapshot diff,
  conflict detection, history, rollback, retention. Transport
  (SMB/NFS/Syncthing folder) is shell wiring, roadmap.
- Graphics recommendations per game/machine (`graphics.rs`).
- Playtime + achievements merged across stores (`stats.rs`).
- Living-room profiles, kids mode, screen-time limits
  (`profiles.rs`).
- Background download/update queue policy (`downloads.rs`):
  priorities, bandwidth cap, pause while playing, night window.
  Transfers stay with each store backend.
- Mods (`mods.rs`): Workshop/Nexus/manual tracking, load order,
  file-conflict detection. Downloads stay with each source.
- Streaming (`streaming.rs`): Sunshine/Moonlight configuration,
  bitrate advice, Wake-on-LAN, generic remote co-op session rules.
  The stream itself is Sunshine/Moonlight, run externally.
- Wishlist prices and free games (`wishlist.rs`): best price,
  discount, historical low, alerts, claim deadlines (Epic/GOG/
  Steam giveaways). Price fetching per store is roadmap.
- LAN transfer and family library (`transfer.rs`): resume-aware
  transfer planning; files move, licenses never do.
- LAN party (`lanparty.rs`): common games across peers, ranked by
  readiness. Peer discovery (mDNS) is roadmap.
- Smart collections and duplicate detection (`collections.rs`).
- Edition comparison across stores (`editions.rs`).
- Soundtracks/artbooks grouped per game (`media_extras.rs`).
- Gaming journal (`journal.rs`): sessions, notes, streaks,
  Markdown export. Local only.
- Community themes (`themes.rs`): data-only themes, validated,
  WCAG contrast checked, CSS variables generated.
- Shareable library page export (`export.rs`, CLI `export`) and
  release reminders.

## Playing

- Game mode (`gamemode.rs`): notification silencing policy,
  captures/clips gallery grouped by game.
- Handheld awareness (`handheld.rs`): battery/thermals, per-game
  Eco/Balanced/Turbo profiles, travel-mode checklist.
- Emulators (`emulators.rs`): ROM folder scan, system detection,
  suggested cores, covers, save states. **No ROMs, no BIOS files
  are ever shipped**; users provide their own dumps.
- Controllers (`controllers.rs`): per-game remapping, deadzone,
  axis inversion, turbo, virtual pads for guests.
- Overlay (`overlay.rs`): per-game MangoHud config (Linux),
  RTSS/PresentMon route on Windows, session perf summaries
  (average and 1%-low FPS).
- Proton regression watch (`proton_health.rs`): repeated crashes
  on a new build after success on the old one trigger rollback.
- Anti-cheat status before launch (`anticheat.rs`): blocked on
  Linux means a clear warning, never circumvention.
- Community fixes (`fixes.rs`): FPS unlocks, ultrawide, Proton
  tweaks; only reversible, non-binary fixes auto-apply.
- Guides/maps overlay ordering (`guides.rs`); content is the
  user's bookmarks and files.
- Local spectator mode (`spectator.rs`): watch-only guests,
  promotion to co-op input.
- Instant resume (`suspend.rs`): honest per platform — system
  suspend on Linux handhelds, process freeze on Linux desktop,
  relaunch-only on Windows/macOS.

## System

- Dedicated servers on the NAS (`servers.rs`): Docker Compose
  generation for Minecraft/Valheim/Terraria/Factorio/Palworld.
  Deploying to the NAS (SSH/Docker API) is roadmap.
- Smart disk cleanup (`cleanup.rs`): safe regenerable data first,
  unplayed games only suggested after 90 days, saves never touched.

- Random pick by time available, weekly friend challenges and
  backlog ("pile of shame") planning (`shuffle.rs`).
- Ambient lighting color logic (Hue/WLED/Nanoleaf transports
  roadmap) and phone second-screen model (`ambience.rs`).
- Community translation packs with coverage validation and the
  annual Wrapped recap (`wrapped.rs`).

## Explicit non-goals

- No voice assistant in OmniPlay.
- No pirated-game download sources, no ROM/BIOS distribution.
- No DRM or anti-cheat circumvention.
- No account scraping for stores without APIs.
