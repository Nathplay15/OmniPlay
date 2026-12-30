# Local Game Streaming (Moonlight & Sunshine)

OmniPlay integrates with [Moonlight Qt](https://moonlight-stream.org/) (client) and [Sunshine](https://github.com/LizardByte/Sunshine/releases) (host) so you can stream games from a gaming PC to a handheld such as the ROG Ally X, a laptop, or a living-room PC.

OmniPlay never bundles or downloads unverified third-party binaries: install Moonlight Qt on your client device and Sunshine on your host PC from their official download pages, and OmniPlay detects and drives them automatically.

## Client setup (Handheld / Living-room PC)

1. Install **Moonlight Qt**:
   - **Windows**: official installer from [moonlight-stream.org](https://moonlight-stream.org/) (detected in `PATH`, `Program Files`, or `%LOCALAPPDATA%\Programs`).
   - **Linux**: native `moonlight-qt` package or Flatpak (`com.moonlight_stream.Moonlight`).
   - **macOS**: `Moonlight.app` in `/Applications` or `~/Applications`.
2. Open **Console Hub → Streaming & WoL** in OmniPlay.
3. Press **+ Add PC** and enter a friendly name, your host PC's LAN IP address or hostname, an optional MAC address for Wake-on-LAN, and your preferred quality preset (Saver 720p30, Balanced 1080p60, Max 1440p60, or custom resolution/FPS/bitrate). All text fields support the built-in controller On-Screen Keyboard.
4. Press **Pair PC**: OmniPlay generates a 4-digit PIN and runs `moonlight pair --pin <PIN> <host>`. Open Sunshine's web UI on your gaming PC (`https://<host>:47990` → **PIN**) and enter the 4-digit PIN.
5. Press **List apps**: OmniPlay runs `moonlight list <host>` and caches the host's streamable apps.
6. Stream any app directly from **Console Hub → Streaming & WoL** or from the **Stream from PC** shelf on the Big Picture Home screen with your controller.

## Host setup (Optional Sunshine library export)

On your gaming PC running Sunshine, you can optionally export your installed OmniPlay games into Sunshine's `apps.json`:

1. Open **Console Hub → Streaming & WoL → Sunshine Host (optional export)**.
2. Verify the detected `apps.json` path (or enter a custom path):
   - **Windows**: `C:\Program Files\Sunshine\config\apps.json` (note: writing under `Program Files` may require running OmniPlay as Administrator or using a user-writable Sunshine config directory).
   - **Linux**: `~/.config/sunshine/apps.json` or Flatpak `~/.var/app/dev.lizardbyte.app.Sunshine/config/sunshine/apps.json`.
   - **macOS**: `~/.config/sunshine/apps.json`.
3. Optionally check **Include "OmniPlay Big Picture" as a Sunshine app** so you can launch OmniPlay's full Big Picture interface directly from Moonlight.
4. Click **Preview export** to see how many apps will be exported and how many existing Sunshine apps will be preserved.
5. Click **Export to Sunshine (with backup)**. OmniPlay:
   - Always writes a timestamped backup (`apps.json.omniplay-backup-<timestamp>`) before touching `apps.json`.
   - Preserves `env` and all existing user-created Sunshine apps untouched (and never overwrites a user app with the same name).
   - Marks OmniPlay-managed entries with `_omniplay_id` so re-exporting is idempotent and **Remove OmniPlay entries** cleanly removes only OmniPlay's additions.
   - Replaces `apps.json` atomically via a temporary file rename.
