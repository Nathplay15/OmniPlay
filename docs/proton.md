# Proton on Linux

Windows games from Epic, GOG, Amazon or manual entries run through
Proton. OmniPlay manages the builds; it does not fork Proton itself.

## What OmniPlay does

1. **Detects installed builds**
   - Steam's own builds: `steamapps/common/Proton *` in every Steam
     library folder (native, Flatpak and handheld layouts included).
   - Custom builds: `compatibilitytools.d/` next to the Steam root
     (and the Flatpak equivalent), where GE-Proton installs.
   - `omniplay proton list` shows what was found.
2. **GE-Proton downloads** — fetch the latest release from the
   upstream [GE-Proton project](https://github.com/GloriousEggroll/proton-ge-custom)
   and install it into `compatibilitytools.d`, so Steam itself can
   use the same build. (Download wiring is a roadmap item; detection
   and selection already work.)
3. **Per-game choice** — every game stores its Proton build name
   (e.g. `GE-Proton9-20`). Default pick order: GE-Proton, then
   Proton Experimental, then the newest versioned Proton.
4. **umu-launcher first** — when `umu-run` is available, games launch
   through [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher),
   which provides the Steam Runtime container and protonfixes
   outside Steam — the reliable way to run Proton for non-Steam
   games. Without umu, OmniPlay invokes the Proton entry point
   directly with a per-game `STEAM_COMPAT_DATA_PATH` prefix.

## Honest limits

- Proton is a compatibility layer, not magic: some games need a
  specific build, some need launch options, some do not run at all.
  ProtonDB ratings will be shown in the UI (roadmap).
- Kernel-level anti-cheat (some EA, Riot, Epic titles) blocks Linux
  play by publisher choice. OmniPlay cannot and will not bypass it.
- First launch of a game creates its prefix and can take a minute;
  that is Proton, not a hang.
- On handhelds (Steam Deck, ROG Xbox Ally X under Linux), the same
  detection works; Steam's own games still launch through Steam so
  shader caches and cloud saves stay consistent.
