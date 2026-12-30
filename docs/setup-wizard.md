# First-launch setup wizard

On the first launch, OmniPlay opens a short setup wizard instead of the old
one-screen welcome dialog. It is optional: every step has **Skip this step**,
**Skip setup** is always available in the side rail, and closing the wizard
(Back on the first step, Esc or B) never blocks the library.

## Steps

1. **Welcome and language**: pick one of the 14 interface languages. The
   wizard switches language immediately.
2. **Stores and launchers**: runs the existing library scan (`scan_report`)
   and lists every store with its detection state and game count. Stores that
   support sign-in offer **Connect** or **Install & connect**, which reuse the
   existing `install_backend` / `store_connect` flows. When a store reports a
   successful sign-in (`store-auth`), the list refreshes. Microsoft Store /
   Xbox is marked Windows-only on other systems.
3. **GE-Proton** (Linux only): shows the compatibility tools found by
   `runner_inventory` and installs the latest GE-Proton with
   `install_ge_proton`, showing `ge-proton-progress`.
4. **Console mode**: shows the device reported by `detect_handheld_device`,
   and offers **Use Big Picture by default** and **Start OmniPlay in Big
   Picture at sign-in** (`autostart_status` / `autostart_set`). On Windows it
   explains how to turn off Xbox mode startup (see `docs/windows-xbox.md`).
5. **Profiles and parental controls** (optional): shows the number of
   profiles and whether an admin PIN exists, and opens the existing profiles
   manager.
6. **Summary**: games in the library, installed games, connected stores,
   detected launchers, language, Big Picture, start at sign-in, GE-Proton
   (Linux), profiles, and games by store.

## Behaviour

- Completion is stored in `localStorage` under `omniplay-welcomed`, the same
  key as the previous welcome dialog, so existing users are not shown the
  wizard again after updating.
- Reopen it any time from **Settings → General → Setup wizard**.
- Controller: D-pad moves between controls, A selects, B goes back. Keyboard:
  arrows, Enter, Esc/Backspace. All controls are touch targets of at least
  44 px on handhelds.
- If the profile picker is shown at startup, the wizard waits until it is
  closed.

## Files

- `ui/wizard.js`: wizard logic and rendering.
- `ui/wizard.css`: wizard styles.
- `ui/wizard-i18n.js`: translations for all 14 languages.
- `ui/app.js`: `dismissFirstRun()` delegates Back to the wizard.

## Browser preview (demo mode)

Open `ui/index.html` in a browser. Demo-only query parameters:

- `wizard-device=ally` or `wizard-device=desktop` simulates device detection.
- `wizard-os=windows`, `wizard-os=linux` or `wizard-os=macos` simulates the
  operating system.

These parameters are ignored inside the installed app.
