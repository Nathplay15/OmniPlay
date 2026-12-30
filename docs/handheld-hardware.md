# Handheld Hardware Control (ROG Ally X & PC Gaming Handhelds)

OmniPlay includes opt-in, reversible hardware controls for PC gaming handhelds — designed primarily for the **ASUS ROG Ally X (RC72LA)** while supporting the ROG Ally, ROG Xbox Ally / Ally X, Legion Go, Steam Deck, MSI Claw, GPD Win, and AYANEO.

> **Safety first**: OmniPlay never writes firmware, BIOS, or persistent EC settings. All wattage adjustments are volatile runtime PPT limits, strictly clamped to conservative per-device envelopes, opt-in by default, and restored automatically when a game exits, when OmniPlay closes, or on the next startup after an unexpected crash.

---

## 1. Per-Watt APU TDP Control

### Safe Clamping Ranges

| Device | Min | Battery Safe Ceiling | AC Max | Default |
| --- | --- | --- | --- | --- |
| ASUS ROG Ally X / ROG Xbox Ally X | 7 W | 25 W | 30 W | 17 W |
| ASUS ROG Ally (RC71L) | 7 W | 25 W | 30 W | 15 W |
| ASUS ROG Xbox Ally | 7 W | 20 W | 25 W | 15 W |
| Lenovo Legion Go | 5 W | 25 W | 30 W | 15 W |
| Valve Steam Deck | 3 W | 15 W | 15 W | 12 W |
| MSI Claw | 10 W | 25 W | 35 W | 20 W |

* On battery, OmniPlay enforces the conservative battery ceiling unless you explicitly enable **"Allow >25 W on battery"**.
* On Linux with `asus-armoury`, OmniPlay reads hardware-reported `min_value` and `max_value` from sysfs and only **tightens** (never widens) its safe bounds.
* Sustained (SPL), slow boost (sPPT), and fast boost (fPPT) limits use a conservative split (`SPL = W`, `sPPT = min(W+3, max+2)`, `fPPT = min(W+5, max+5)`), staying well below ASUS stock boost ceilings.

### Windows Backends (No Armoury Crate SE Required)

1. **ASUS ATKACPI (`\\.\ATKACPI`)** *(primary on ROG Ally / Ally X)*:
   - Uses the signed stock ASUS System Control Interface v3 driver already present on Windows ROG Ally devices — no unsigned kernel driver is bundled.
   - Writes volatile runtime PPT limits via ACPI `DEVS` (`0x001200A3` SPL, `0x001200A0` sPPT, `0x001200C1` fPPT).
   - **Elevation**: Windows requires Administrator privileges to open `\\.\ATKACPI` for writing. If OmniPlay is not running elevated, it reports this clearly in the Quick Menu and keeps the driver-free Windows Power Overlay mode working.
2. **Optional `ryzenadj` fallback**:
   - If `ryzenadj.exe` is available on `PATH` and ATKACPI is unavailable (e.g. non-ASUS AMD handhelds), OmniPlay invokes `ryzenadj --stapm-limit=... --slow-limit=... --fast-limit=...`. Requires Administrator privileges.
3. **Windows Power Overlay fallback**:
   - When neither ATKACPI nor `ryzenadj` is available, TDP presets fall back cleanly to the driver-free Windows Power Overlay (Eco / Balanced / Turbo).

### Linux Backends

1. **`asus-armoury` firmware-attributes sysfs** *(Linux 6.13+)*:
   - `/sys/class/firmware-attributes/asus-armoury/attributes/ppt_pl1_spl/current_value` (plus `ppt_pl2_sppt` and `ppt_fppt`).
2. **`asus-nb-wmi` legacy sysfs**:
   - `/sys/devices/platform/asus-nb-wmi/ppt_pl1_spl` (plus `ppt_pl2_sppt` and `ppt_fppt`).
3. **`platform_profile` / `power-profiles-daemon` fallback**:
   - Maps TDP presets to Eco / Balanced / Turbo when per-watt sysfs attributes are absent.

#### Granting non-root write access on Linux (udev rule)

Sysfs `ppt_*` files are owned by `root` by default. Rather than running OmniPlay as root, you can add a narrow udev rule (e.g. `/etc/udev/rules.d/99-asus-armoury-tdp.rules`):

```udev
# Allow members of the 'users' (or 'wheel'/'plugdev') group to adjust volatile PPT limits
SUBSYSTEM=="firmware-attributes", KERNEL=="asus-armoury", RUN+="/bin/sh -c 'chgrp users /sys/class/firmware-attributes/asus-armoury/attributes/ppt_*/current_value && chmod g+w /sys/class/firmware-attributes/asus-armoury/attributes/ppt_*/current_value'"
```

### Conflict Avoidance (Handheld Companion / Armoury Crate SE / hhd)

- On Windows, OmniPlay checks if **Handheld Companion** or **Armoury Crate SE** is running.
- On Linux, OmniPlay checks for **Handheld Daemon (`hhd`)**.
- By default (**"Yield to Handheld Companion / external manager"** is enabled), OmniPlay does not write competing TDP values when an external manager is active. You can disable yielding only if you turn off TDP control inside the other tool.

### Per-Game TDP & Automatic Restore

- Set an optional per-game **Custom TDP (watts)** in **Game Settings → Performance profile**.
- When the game starts, OmniPlay saves the previous TDP/power mode to `handheld_hw_recovery.json` and applies the clamped wattage.
- When the game exits (or OmniPlay closes), the previous default is restored automatically.
- If the system crashes or loses power mid-game, OmniPlay detects `handheld_hw_recovery.json` on the next launch, restores the default TDP, and shows a brief notice in the Quick Menu.

---

## 2. Back Paddles (M1 / M2) & Gyroscope

### Controller Remapping (Global & Per-Game)

- **Back 1 (M1 / L4)** and **Back 2 (M2 / R4)** are first-class buttons in both **Settings → Controller** (global default) and **Game Settings → Controller Remapping** (per-game override).
- Includes built-in **Handheld Back Paddles** and **ROG Ally X FPS (M1/M2 + Gyro Aim)** presets.
- On Linux, OmniPlay includes SDL GameControllerDB templates for the ROG Ally (`0b05:1abe`) and ROG Ally X (`0b05:1b4c`) controllers in `SDL_GAMECONTROLLERCONFIG`, plus exports `OMNIPLAY_PADDLE_M1` and `OMNIPLAY_PADDLE_M2`.
- **Opt-in Gyro Aim** supports mode (`Off`, `Mouse`, `Right Stick`, `Left Stick`), activation (`Hold LT`, `Hold RT`, `Hold M1`, `Hold M2`, `Always on`), sensitivity (`0.1×–5.0×`), deadzone (`0.00–0.50`), and X/Y inversion, exported via `OMNIPLAY_GYRO_*` launch environment variables.

### Platform Support & Honest Limitations

- **Linux**:
  - Automatically detects **InputPlumber**, **`hid-asus`** (`0b05:1b4c` / `0b05:1abe`), and **IIO / evdev gyro sensors** (including the ROG Ally X's Bosch `bmi323-imu`).
  - When **InputPlumber** is running, M1/M2 paddles and the BMI323 IMU are exposed as standard virtual gamepad/gyro inputs without conflicts.
- **Windows**:
  - On Windows, the ROG Ally X's M1/M2 back paddles and Bosch BMI323 IMU sit behind ASUS's vendor HID interface.
  - OmniPlay applies SDL paddle remaps and exports gyro profile settings for compatible games/bridges.
  - For full system-wide M1/M2 and gyro-to-mouse/stick emulation on Windows, install **Handheld Companion** — OmniPlay automatically detects it and yields hardware control so both tools work together cleanly.
