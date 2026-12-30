# Replacing the Xbox launcher at startup on Windows (ROG Ally X & Handhelds)

Goal: power on a Windows handheld (ROG Ally, ROG Ally X, ROG Xbox Ally, Legion Go, MSI Claw) and land straight in OmniPlay Big Picture, instead of the Xbox app or Windows desktop.

---

## Option A — Recommended: Per-user Sign-in Autostart (Safe, 2 Toggles)

Nothing here needs admin rights, registry edits, or third-party tools.

1. **Turn off Xbox Full Screen Experience startup.**
   Open **Windows Settings → Gaming → Xbox mode** (older builds: **Full screen experience**) → turn off **Enter Xbox mode on startup**, or set **Choose home app** to **None**.
   *(While Xbox mode owns startup, Windows defers normal startup apps until you switch to the desktop.)*
2. **Enable OmniPlay at sign-in.**
   In OmniPlay: **Settings → General → "Start OmniPlay in Big Picture at sign-in"**.
   This registers a standard per-user Windows `Run` entry launching `omniplay.exe --big-picture`. Untick it at any time to remove it.
3. **Restart and sign in.** OmniPlay opens straight into fullscreen Big Picture with instant cached library rendering.

---

## Option B — Advanced (Opt-in): Replace Windows Shell for Your User Account

> **Warning:** Replacing the shell prevents `explorer.exe` (taskbar and desktop) from starting automatically at sign-in. This saves RAM and removes the desktop flash on boot, similar to Xbox FSE, **but you should only use it if you are comfortable opening Task Manager (`Ctrl+Shift+Esc`) to recover**.

### How to enable (reversible, per-user only)

Save a small launcher script (e.g. `%LOCALAPPDATA%\OmniPlay\shell-boot.cmd`) that starts OmniPlay and **automatically falls back to `explorer.exe`** if OmniPlay is missing or exits:

```cmd
@echo off
set "OMNI=%LOCALAPPDATA%\OmniPlay\omniplay.exe"
if exist "%OMNI%" (
  "%OMNI%" --big-picture
)
start "" explorer.exe
```

Then point **only your user account's** Winlogon Shell at that script in PowerShell:

```powershell
Set-ItemProperty -Path "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "Shell" -Value "$env:LOCALAPPDATA\OmniPlay\shell-boot.cmd"
```

### How to revert at any time

1. Press **`Ctrl+Shift+Esc`** (or quit OmniPlay, which runs `explorer.exe` via the fallback line above).
2. In PowerShell or **File → Run new task**, remove the per-user override:

```powershell
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows NT\CurrentVersion\Winlogon" -Name "Shell" -ErrorAction SilentlyContinue
```

Windows immediately falls back to the system default `explorer.exe` on the next sign-in.

---

## Sleep, Resume & Power Button Behavior (Modern Standby)

- **Power button:** On the ROG Ally / Ally X, Windows **Modern Standby (S0ix)** is the default sleep mode. A short press of the power button suspends the handheld; pressing it again resumes directly into OmniPlay.
- **Hibernate for travel:** If Modern Standby drains battery in a bag, configure **Windows Control Panel → Power Options → Choose what the power buttons do → Hibernate** for battery power. OmniPlay automatically refreshes battery, Wi-Fi, running game status, and controller state when Windows wakes from either Sleep or Hibernate.
- **In-game Quick Menu combo:** Press **`View + Menu`** on your controller (configurable in **Settings → Handheld**, or `Ctrl+Shift+O` / `F12` on a keyboard) to bring OmniPlay's Quick Menu over a running game for volume, brightness, power mode, screenshot, Resume, or Close game.

---

## Honest Platform Limits

- **Xbox / Guide button & ASUS Armoury Crate buttons:** Windows reserves the Guide button for Game Bar, and ASUS's hardware service owns the two dedicated Ally side buttons. OmniPlay does not install fragile input hooks (which can break after Windows updates or trip online anti-cheat).
- **Power modes without kernel drivers:** OmniPlay's Quick Menu switches Windows' built-in power mode overlays (Eco / Balanced / Turbo via `PowerSetActiveOverlayScheme`). For custom per-watt APU TDP curves on the Ally X, continue using Armoury Crate SE or Handheld Companion alongside OmniPlay.
- **Xbox FSE home-app slot:** Windows does not expose a public API for third-party launchers to register as the native Xbox Mode home app. Option A (or Option B for advanced users) is the clean, reversible alternative.

### Quick Menu Screenshots

When a game is running, **Screenshot** in the Quick Menu temporarily minimizes OmniPlay, captures the game, and brings the Quick Menu back. The image is saved in `Pictures/OmniPlay Screenshots` and added to the running game's screenshot gallery. Without a running game, it captures the current screen.
