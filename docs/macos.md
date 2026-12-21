# Gaming on macOS

OmniPlay runs on macOS and aggregates the same stores, but macOS is
not a Windows-gaming platform. These are the realistic routes, in
order of preference, with their honest limits.

## 1. Native macOS games (best)

Steam, GOG, Epic and itch.io all ship native macOS builds for part
of their catalogs. OmniPlay detects and launches them directly.
On Apple Silicon, Intel builds run through Rosetta 2 with a modest
performance cost. If a native build exists, always prefer it.

## 2. CrossOver (paid, most reliable translation)

[CrossOver](https://www.codeweavers.com/crossover) by CodeWeavers —
the company behind much of Wine and Proton's upstream work — runs
many Windows games on Apple Silicon through Wine + D3DMetal, with
per-game bottles and support. OmniPlay's `mac-compat` launch profile
can start a CrossOver bottle. Cost: a paid license. Limits: DRM and
anti-cheat still block some titles; performance varies by game.

## 3. Game Porting Toolkit / Sikarugir (free, do-it-yourself)

Apple's Game Porting Toolkit (GPTK) is a Wine-based translation
environment meant for developers evaluating ports; community
wrappers such as Sikarugir (the successor of the discontinued
Whisky) package it for end users. OmniPlay's `mac-compat` profile
can launch such wrappers. Limits: GPTK is evaluation tooling, not a
consumer product — expect manual setup, per-game tweaks, broken
anti-cheat/DRM titles, and performance well below native. Apple
Silicon only for the D3DMetal path.

## 4. Plain Wine (free, weakest for games)

Upstream Wine on macOS lacks D3DMetal; DirectX translation is
limited and many modern games will not run or will run poorly.
Useful for older or 2D titles. OmniPlay's `wine` profile covers it.

## What will not work, whatever the launcher

- Kernel-level anti-cheat and aggressive DRM: blocked by design.
- Xbox / Game Pass and EA/Ubisoft clients: no macOS clients exist.
- Expecting Windows-level performance from translation on Apple
  Silicon: unified memory helps, translation still costs.

## Packaging note

Unsigned, unnotarized builds trigger Gatekeeper warnings on first
launch (right-click → Open). Proper notarization needs a paid Apple
Developer account; see packaging/README.md.
