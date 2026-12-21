# Replacing the Xbox launcher at startup on Windows

Goal: sign in on a Windows handheld (ROG Xbox Ally / Ally X) or
PC and land in OmniPlay fullscreen, not in the Xbox app. This is
possible, with honest limits below. Nothing here needs admin
rights, registry hacks beyond the standard per-user startup entry,
or third-party tools.

## The clean setup

1. **Turn off the Xbox full-screen startup.** Windows Settings →
   Gaming → **Xbox mode** (older builds: **Full screen
   experience**) → turn off **Enter Xbox mode on startup**, or
   set **Choose home app** to **None** to disable Xbox mode
   entirely. On the ROG Xbox Ally this is the ASUS-documented
   path; the exact labels depend on your Windows build.
   This step matters: while Xbox mode owns startup, normal
   startup apps are deferred until you first switch to the
   desktop, so OmniPlay would not appear at sign-in.
2. **Enable OmniPlay at sign-in.** In OmniPlay: **Updates**
   button → **Startup** → tick "Start OmniPlay when I sign in,
   straight into fullscreen Big Screen". That registers the
   standard per-user startup entry (Windows `Run` registry key
   under your account, via tauri-plugin-autostart; LaunchAgent on
   macOS, XDG autostart on Linux). Untick it any time to remove
   the entry; Windows Settings → Apps → Startup shows the same
   switch from the Windows side.
3. Restart and sign in: OmniPlay opens fullscreen, gamepad-first,
   like a console home screen. Your games from Steam, Epic, GOG,
   itch.io and manual entries are one library, which is the
   point.

## What cannot be replaced, honestly

- **The Xbox / Guide button is reserved by Windows.** It opens
  Game Bar (long-press: Task View on the Ally). No supported
  Windows API lets an app claim that button, and OmniPlay does
  not try. Armoury Crate can remap some Ally buttons, and
  third-party remappers exist, but intercepting the Guide button
  is fragile, can break with Windows updates, and input-hook
  tools can trip anti-cheat in online games. Recommendation:
  leave the Guide button to Game Bar, use OmniPlay's own
  navigation (D-pad/stick, A/B/X) for everything else.
- **OmniPlay cannot register as the Xbox mode "home app".**
  Windows only offers supported home apps there (Xbox, with
  other stores announced); there is no public registration API
  for third-party launchers. So OmniPlay cannot get Xbox mode's
  shell benefits (deferred desktop, trimmed background
  processes) — it runs as a normal fullscreen app on the
  desktop session. In practice that costs some RAM versus Xbox
  mode; it buys a launcher that is actually yours.
- **Autostart happens after sign-in**, not at the lock screen,
  and only for your user account. That is how every per-user
  startup app on Windows works.
- The Xbox app and Game Bar remain installed and reachable
  (Win+G, or re-enable Xbox mode in Settings). OmniPlay does
  not disable or remove Microsoft components; reversing this
  setup is two toggles.

## If OmniPlay does not appear at sign-in

- Check Xbox mode startup is really off (step 1) — it defers
  startup apps.
- Check Windows Settings → Apps → Startup: OmniPlay must be On.
- Re-tick the option in OmniPlay; the entry points at the
  installed executable, so reinstalling/moving OmniPlay needs
  one re-tick.
