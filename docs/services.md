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
- Epic/GOG/Amazon login, install, update and cloud saves are
  implemented by their backend tools; OmniPlay wires them into the
  unified library per store (see roadmap). Until a store's wiring
  lands, its connector reports that plainly instead of faking data.
- itch.io installs/updates still happen in the official app;
  OmniPlay scans what is installed, launches it directly, and lists
  the owned library when the user provides their own API key
  (`OMNIPLAY_ITCH_API_KEY`). No key is shipped with OmniPlay.
- Detect-only is the same approach Playnite uses for these stores.
  Account scraping is fragile and against most stores' terms;
  OmniPlay does not do it.
- Anti-cheat systems and DRM can block Proton/Wine launches no matter
  the launcher. OmniPlay does not circumvent either.
