# Handheld Big Picture UX Audit (ROG Ally X vs. Xbox Full Screen Experience)

Target hardware: **ASUS ROG Ally X** (Windows 11, 7" 1080p 120 Hz touchscreen, built-in Xbox-style controller, Armoury Crate SE) and comparable Windows/Linux handhelds (ROG Ally, ROG Xbox Ally, Lenovo Legion Go, Steam Deck, MSI Claw).

Goal: make OmniPlay's Big Picture mode a boot-to-launcher experience that matches or surpasses Microsoft's **Xbox Full Screen Experience (FSE)** while aggregating every PC store (Steam, Epic, GOG, Amazon, itch.io, Microsoft Store / Game Pass, emulators, and Xbox Cloud Gaming).

---

## 1. Benchmark Comparison

| Capability | Xbox FSE (Windows 11 / ROG Xbox Ally) | Steam Big Picture | Playnite Fullscreen | Armoury Crate SE | OmniPlay (Before Audit) |
|---|---|---|---|---|---|
| **Boot straight to launcher** | Native Windows "home app" mode; defers Explorer (~2 GB RAM saved) | Per-user autostart + `-bigpicture` | Per-user autostart + `--startfullscreen` (optional shell replace) | Runs at logon | `tauri-plugin-autostart` passes `--big-screen`, **but `main.rs` never parsed the flag** |
| **Cold start speed** | Instant splash + cached recent row | Instant cached home + background refresh | Fast cached SQLite DB | Moderate (~3–5 s) | Blocked on `scan_report` + immediate update/runner network calls |
| **In-game quick overlay** | Xbox Game Bar (battery, volume, widgets, capture, switcher) | Quick Access Menu (`...`: brightness, volume, TDP, FPS, notifications, close game) | None built-in | Command Center (TDP, brightness, volume, screenshot, FPS, Wi-Fi) | `#quick-panel` had Gaming Mode & RAM/Battery/Disk only; **no volume, brightness, power mode, screenshot, or global controller combo** |
| **7" high-DPI & touch UX** | Large focus cards, touch-friendly targets, sticky top bar | Dedicated Deck/handheld scale, big focus rings, swipe carousels | Theme-dependent | 7"-native big tiles | Desktop-sized pills (`0.82em`), header scrolled off-screen on 1280x800, no handheld auto-detect, no touch swipe |
| **On-screen keyboard** | Windows touch/gamepad keyboard | Built-in controller OSK | Relies on Windows TabTip | Relies on Windows TabTip | **Missing** — search input required physical keyboard or clunky TabTip |
| **Top bar status** | Clock + Battery + Wi-Fi | Clock + Battery + Wi-Fi + Downloads | Theme-dependent | Clock + Battery + Wi-Fi + Mode | Clock only (**no battery % / charging or Wi-Fi indicator**) |
| **Sleep / Resume (Modern Standby)** | Seamless wake, controller stays live | Seamless wake | Occasionally loses focus | Seamless wake | **No resume hook** — stale gamepad edges or transient error toasts possible |
| **120 Hz animation smoothness** | Smooth compositor transitions | Smooth 60/120 fps | Good | Smooth | `@keyframes consoleFocusGlow` animated `box-shadow` every frame (causes repaints) |
| **Navigation haptics & audio** | Subtle focus clicks | Haptics + UI audio | Optional audio | Audio | UI audio present; **no optional navigation rumble** |
| **Game Pass / Microsoft Store** | Native first-class | Not integrated | Plugin-based | Integrated | Xbox Cloud integrated; MS Store Windows-only gating in parallel PR |

---

## 2. Prioritized Gap List

### P0 — Must-have for a true boot-to-OmniPlay Ally X experience
1. **Reliable Boot-to-OmniPlay (`--big-picture`) + Fast Cold Start**
   - Parse `--big-picture` (and legacy `--big-screen`) in `src-tauri/src/main.rs`, force fullscreen + Big Picture on launch.
   - Instant splash + `localStorage` library cache so Big Picture renders in <150 ms while `scan_report` refreshes in the background.
   - Defer non-critical network checks (updater, GE-Proton releases) until after first paint.
   - Document opt-in, reversible HKCU Winlogon Shell replacement with a safe `explorer.exe` fallback for users who want to skip the desktop completely.
2. **In-Game Quick Menu / Overlay**
   - Global controller combo (configurable: `View + Menu`, `LB + RB + Menu`, `Guide long-press`, plus `Ctrl+Shift+O` / `F12`) that brings OmniPlay to the foreground over a running game.
   - Live controls inside the Quick Menu: **Resume game**, **Close game**, **Take Screenshot**, **Volume slider** (with mute), **Brightness slider** (`WmiMonitorBrightnessMethods` on Windows, `/sys/class/backlight` on Linux), **Power Mode presets** (Eco / Balanced / Performance via safe Windows `PowerSetActiveOverlayScheme` — no unsafe kernel drivers), plus battery %, charging state, Wi-Fi status, and clock.
   - Fully controller-navigable (D-pad / stick adjusts sliders, A activates, B closes).
3. **Handheld Auto-Detection & 7" Touch/Controller Layout**
   - Auto-detect handheld hardware via DMI/WMI (`ROG Ally`, `ROG Ally X`, `ROG Xbox Ally`, `Legion Go`, `Steam Deck`, `MSI Claw`, `GPD`, `AYANEO`) and small high-DPI viewports.
   - Sticky top bar with **Battery % + charging icon**, **Wi-Fi indicator**, and **Clock**.
   - Handheld UI scale mode (Auto / Compact / Standard / Large) with larger focus rings, >=44 px touch targets, hidden OS scrollbar in Big Picture, and horizontal touch/swipe support on carousels and quick drawer.
   - **Built-in controller-navigable On-Screen Keyboard (OSK)** for search (QWERTY + numbers/symbols, D-pad/A/X/Y/B/LB/RB + touch).

### P1 — Reliability & Console Feel
4. **Sleep / Resume Robustness (Windows Modern Standby)**
   - Detect resume via `visibilitychange`, `focus`, `online`, and wall-clock jump detection (>15 s).
   - Clear stale gamepad button state on wake, re-acquire controllers cleanly, refresh battery/Wi-Fi/running game, and suppress transient error toasts during the wake window.
   - Document recommended Ally X power button behavior (Sleep vs. Hibernate).
5. **120 Hz Polish & Haptics**
   - Replace continuous `box-shadow` keyframe animation on focused cards with compositor-only `transform` / `opacity` effects.
   - Add optional subtle Gamepad API `dual-rumble` haptic feedback on navigation move/select.
   - Keep the "Continue playing" hero row prominent and instant on Home.

### P2 — Honest Platform Limits (Documented, Never Hacked)
- **Xbox / Guide button & ASUS Armoury Crate / Command Center hardware buttons**: Windows reserves the Guide button for Game Bar, and ASUS's HID driver owns the two dedicated Ally buttons. OmniPlay uses a configurable safe combo (`View + Menu` by default) and never installs fragile input hooks that could trigger anti-cheat.
- **Per-watt custom TDP sliders on Windows**: Setting arbitrary APU watts requires vendor WMI/EC or kernel drivers (e.g. WinRing0/RyzenAdj), which are unsafe to ship and can trip anti-cheat. OmniPlay safely uses Windows' built-in `PowerSetActiveOverlayScheme` (Best Power Efficiency / Balanced / Best Performance) and notes integration with user-installed tools like Armoury Crate SE or Handheld Companion.
- **Xbox FSE home-app slot**: Microsoft does not expose a public API for third-party launchers to register as the Windows 11 Xbox Mode home app. Per-user autostart (or the documented opt-in HKCU Winlogon Shell replacement) is the clean, reversible alternative.
