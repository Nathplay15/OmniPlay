# Security model

OmniPlay is a local desktop game launcher. It has no server of its
own; the attack surface is the web interface talking to the Rust
backend over Tauri IPC, files and processes on the machine, store
APIs over HTTPS, and signed application updates.

## Interface and IPC

- **Content Security Policy** (`src-tauri/tauri.conf.json`): scripts
  only from the app itself (`script-src 'self'`), no inline scripts,
  no plugins or embedded objects (`object-src 'none'`), no `<base>`
  rewriting, no frames and no form submissions. The interface makes
  no network requests of its own, so `connect-src` only allows the
  app and Tauri IPC. Images may come from the app, `data:`/`blob:`
  URLs, local `file:` artwork and screenshots, and HTTP(S) store
  artwork. `style-src 'unsafe-inline'` stays because the interface
  sets element styles directly.
- **Capabilities** (`src-tauri/capabilities/default.json`): the main
  window may only listen to and stop listening to backend events.
  Everything else goes through OmniPlay's own commands. The dialog,
  updater and autostart plugins are only used from Rust, so their
  JavaScript permissions are not granted. Remote pages shown in the
  store sign-in and Xbox Cloud Gaming windows are not listed in any
  capability and cannot use IPC.
- **External links**: `open_external_url` only opens allowlisted
  schemes and rejects shell metacharacters before handing the URI to
  `cmd /C start`, `open` or `xdg-open`. Xbox Cloud Gaming URLs must be
  `https://www.xbox.com/play...`.

## Commands that touch files or start processes

- Processes are started with an argument list, never through a shell
  string built from user input.
- Launch log sessions are validated (`launch_log`) so ids cannot
  escape the logs folder.
- Custom artwork import only accepts image files and sanitizes the
  game id; screenshot import only accepts PNG, JPG and WebP.
- Save backups keep the label inside the Save Sync folder (`.` and
  `..` are replaced) and skip symbolic links while copying.
- The Moonlight host must be an IP address or host name, optionally
  with a port, so it cannot be read as a command-line option.
- GE-Proton release names are validated before they become paths.

## Updates

Updates are downloaded from GitHub Releases over HTTPS and must be
signed with the minisign key whose public half is pinned in
`tauri.conf.json`. The private key lives only in the release
workflow secrets.

## Parental controls PIN

- The admin PIN is stored only as an Argon2id PHC string (random
  salt, memory-hard) in `profiles.json`, written with mode 0600 on
  Unix.
- Verification uses Argon2's constant-time comparison. Stores that
  carry a legacy FNV-1a fingerprint (`fnv1a:<n>`, a bare number, or
  `admin_pin_fingerprint`) are still accepted and upgraded to
  Argon2id after the next correct entry.
- After 5 consecutive wrong PINs, checks are refused for 30 seconds;
  each further lockout doubles the wait, up to 15 minutes. The
  counter and deadline are saved in `pin_guard.json`, so restarting
  the app does not reset them. A correct PIN clears the state.
- Limits: a 4 to 8 digit PIN has a small keyspace, and anyone who can
  edit files in the OmniPlay configuration folder can delete the
  guard file or the PIN hash. The PIN protects against casual use by
  children on a shared device, not against the owner of the account.

## Stored credentials

Steam, itch.io, SteamGridDB and RetroAchievements API keys stay in
`config.json`, written with mode 0600 on Unix. `get_config` and
`save_config` return a copy without these keys. Saving general
settings preserves the keys currently stored on disk; keys are only
changed through their dedicated commands. The interface learns whether
RetroAchievements is configured from a status command that returns only
the username and a boolean. Debug output for the configuration and for
GOG and Epic access tokens redacts secrets. Achievement requests run
in the Rust backend, and errors returned to the interface are generic
messages without request URLs.

## Dependencies

The `Dependency audit` CI job runs `cargo audit` on both lockfiles
(`Cargo.lock` and `src-tauri/Cargo.lock`) for every pull request and
push to `main`, and fails on known vulnerabilities. Current status:
no vulnerabilities. The yanked `field-offset` 0.3.7 in the shell
lockfile was updated to 0.3.8.

## Flatpak

See [flatpak.md](flatpak.md). The sandbox keeps `--filesystem=home`,
`--device=all` and `flatpak-spawn --host` because a launcher must
reach game libraries and start Proton outside the sandbox. The Quick
Menu permissions are limited to the KDE brightness service, logind
`SetBrightness` and power-profiles-daemon; the screenshot portal
needs no permission. `--share=ipc` is kept for X11 shared memory.
No permission was found to be unnecessary.

## Reporting

Please report security issues privately to the repository owner
through GitHub security advisories rather than public issues.
