# User profiles & parental controls

OmniPlay supports several local user profiles on the same machine,
with optional parental controls for child profiles.

## Profiles

- **Profile picker at startup.** Shown only when more than one profile
  exists. With a single profile, OmniPlay starts exactly as before.
- **Per-profile data.** Each profile has a name, an avatar (emoji) and a
  color, plus its own favorites, recent games, hidden games and UI
  preferences (theme, text size, advanced mode, per-game UI settings,
  update channel). Store accounts, installs, API keys and launch options
  stay shared at machine level.
- **Switching profiles.** Use the profile avatar at the top of the guide
  sidebar. Switching reloads the library with that profile's data.
- **Managing profiles.** *Manage profiles* in the picker lets an admin
  add (up to 12), rename, restyle or delete profiles, and configure
  parental controls. The admin profile cannot be deleted.
  Deleting a profile also removes its smart collections.

The picker, the manager and the PIN pad are fully navigable with a
controller (D-pad / stick to move, A to select, B to go back) and with
the keyboard.

## Parental controls (child profiles)

A child profile can be restricted by:

- **Allowed games**: either all games, an explicit list of allowed
  games, or an age-rating limit (3+, 7+, 12+, 16+, 18+). Stores do not
  currently expose age ratings to OmniPlay, so the admin sets a rating
  per game in the profile editor. With an age limit, a game whose rating
  is unknown is blocked unless it is explicitly checked as allowed.
- **Hidden games**: games hidden for that profile, whatever the mode.
- **Daily play-time limit**, in minutes. A warning appears before the
  end (5 minutes by default, configurable), and the running game is
  closed when the budget is used up. The remaining time is shown in a
  small pill.
- **Allowed play hours**: one or more time windows per weekday, which may
  cross midnight. Outside these windows, games cannot be launched and a
  running game is closed.
- **Block store pages and purchase links**: store sign-in, free games,
  Xbox Cloud Gaming and external links are refused.
- **Block settings**: settings, game options, adding/removing manual
  games, uninstalling, autostart and Gaming Mode changes are refused.

Restrictions are enforced by the Rust backend (launch, install, store
and settings commands), not only hidden in the UI. Blocked games are
removed from the library shown to the child profile.

## Admin PIN

- The admin PIN (4 to 8 digits) is required to leave a child profile and
  to manage profiles or parental controls while a child profile is
  active.
- It is stored only as an Argon2id hash (random salt) in
  `profiles.json`, never in plain text. Verification uses the
  constant-time comparison of the Argon2 verifier.
- After 5 wrong attempts, PIN entry is locked for 30 seconds.
- A child profile cannot be created until an admin PIN is set, and the
  PIN cannot be removed while a child profile is restricted.

## Storage & migration

Profiles live in `profiles.json` in the OmniPlay config folder, written
atomically with `0600` permissions on Unix. When the file does not
exist, OmniPlay creates a single default admin profile (*Player*) in
memory and writes nothing until profiles are actually used, so existing
installs keep their favorites and settings unchanged. Older layouts (a
bare list of living-room profiles, or a store without a version) are
migrated on load; an unreadable file is copied to
`profiles.json.corrupt` instead of being overwritten.

## Play-time tracking

Play time is counted per profile and per local day while a game launched
from OmniPlay is running. Games whose process the shell tracks are
counted until the process exits. For launches handed off to another
client (Steam URIs, cloud gaming), the session ends when the
OmniPlay window gets focus back after losing it. `users::played_today_seconds`
is the single lookup used by the daily limit, so a future play-time
statistics module can provide the daily totals instead.
