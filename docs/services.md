# Services matrix

What OmniPlay can honestly do per store and platform. "Full" means
library access through the store or its free backend tool;
"Detect-only" means locally installed games plus hand-off to the
official client, because the store exposes no usable public API.

| Store | Level | How | Linux | Windows | macOS |
|---|---|---|---|---|---|
| Steam | Full (local scan) | `libraryfolders.vdf` + appmanifests, launch via `steam://` | ✅ | ✅ | ✅ |
| Epic Games | Full (backend) | Legendary as external process | ✅ | ✅ | ✅ |
| GOG | Full (backend) | gogdl as external process | ✅ | ✅ | ✅ |
| Amazon Prime Gaming | Full (backend) | Nile as external process | ✅ | ✅ | ⚠️ backend support varies |
| itch.io | Full (local + owned) | App database/receipts scan, direct launch; owned library via API with user key | ✅ | ✅ | ✅ |
| EA app | Detect-only | Install-folder scan + official client | ⚠️ via Wine/Proton installs | ✅ | ❌ no EA app |
| Ubisoft Connect | Detect-only | Install-folder scan + official client | ⚠️ via Wine/Proton installs | ✅ | ❌ no Ubisoft Connect |
| Xbox / Game Pass | Detect-only | `XboxGames` folder scan | ❌ | ✅ | ❌ |
| Battle.net | Detect-only | Install-folder scan + official client | ⚠️ via Wine/Proton installs | ✅ | ⚠️ limited client |
| Manual | Full | Any executable the user adds | ✅ | ✅ | ✅ |

Notes:

- Steam owned-but-not-installed games need the Steam Web API with a
  user key; the local scan covers installed games with no account.
- Epic/GOG/Amazon engines (Legendary, gogdl, Nile — all GPL-3.0,
  credited) are **installed automatically**: "Install & connect"
  in Stores downloads the official upstream release binary for
  this OS/architecture into OmniPlay's data folder
  (`<config>/tools/`), verifies the SHA-256 digest GitHub
  publishes for the asset, and runs it as a separate process.
  A system-installed copy on PATH is used as fallback. Login,
  install, update and cloud saves are implemented by those
  engines; OmniPlay wires them into the unified library.
- itch.io installs/updates still happen in the official app;
  OmniPlay scans what is installed, launches it directly, and lists
  the owned library when the user provides their own API key
  (`OMNIPLAY_ITCH_API_KEY`). No key is shipped with OmniPlay.
- Microsoft Store / Xbox app (PC Game Pass) games are Windows-only.
  Linux and macOS skip this library scan entirely. Any remaining or
  manually added entries are greyed out; titles in the Xbox Cloud
  Gaming list offer **Play in the cloud**. **Only playable** hides
  games that cannot be played on the current operating system.
- On Linux and macOS, Windows executables for the EA app, Ubisoft
  Connect, Battle.net and Rockstar Games Launcher start through
  Wine or Proton. If no compatibility tool is available, OmniPlay
  reports an error. Heroic and Lutris launch commands keep working.
- Detect-only is the same approach Playnite uses for these stores.
  Account scraping is fragile and against most stores' terms;
  OmniPlay does not do it.
- Anti-cheat systems and DRM can block Proton/Wine launches no matter
  the launcher. OmniPlay does not circumvent either.
