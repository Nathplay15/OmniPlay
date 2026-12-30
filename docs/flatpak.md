# Flatpak

A Flatpak manifest lives in `packaging/flatpak/`
(`io.github.Nathplay15.OmniPlay.yml`, with desktop file and
AppStream metainfo).

The release workflow builds a real `.flatpak` bundle asset
(flatpak-builder in CI, icon included). Install it with:

```sh
flatpak install --user OmniPlay-0.2.3.flatpak
flatpak run io.github.Nathplay15.OmniPlay
```

Build locally:

```sh
flatpak-builder --user --install --force-clean build-dir \
  packaging/flatpak/io.github.Nathplay15.OmniPlay.yml
flatpak run io.github.Nathplay15.OmniPlay
```

## Permissions, honestly

A universal launcher cannot live in a tight sandbox: it must read
game libraries under `$HOME` (Steam, Heroic, GOG installs), see
gamepads and the GPU, play audio, reach store APIs, and launch
host Steam/Proton via `flatpak-spawn --host`
(`--talk-name=org.freedesktop.Flatpak`). The manifest therefore
asks for `--filesystem=home` and `--device=all`, the same trade-off
Heroic and Lutris make. The sandbox still isolates OmniPlay's own
files and dependencies; it does not confine the games themselves.

## Quick Menu controls

Inside the sandbox the runtime does not ship `wpctl`,
`brightnessctl`, `powerprofilesctl` or screenshot tools, and the
session and system buses only reach names the manifest allows. The
Quick Menu therefore works as follows, with no manual permission
changes:

- **Screenshots** use the XDG desktop portal
  (`org.freedesktop.portal.Screenshot`, non-interactive), which needs
  no extra permission. The image is copied to
  `~/Pictures/OmniPlay Screenshots` and added to the running game's
  gallery, as on native installs. If the portal has no Screenshot
  backend, OmniPlay falls back to the host's Spectacle, grim,
  gnome-screenshot or scrot through `flatpak-spawn --host`.
- **Volume** reads and sets the default output with `wpctl`, or
  with `pactl` when `wpctl` is missing. The GNOME runtime ships
  `pactl`, which reaches the host audio server through the existing
  `--socket=pulseaudio` permission. If the sandbox attempt fails,
  the host's `wpctl` or `pactl` is tried through
  `flatpak-spawn --host`.
- **Brightness** uses the host's `brightnessctl` when installed,
  otherwise KDE Plasma's `org.kde.Solid.PowerManagement` (session bus)
  or systemd-logind `SetBrightness` (system bus), which the added
  D-Bus permissions allow from inside the sandbox.
- **Power modes** use the host's `powerprofilesctl`, otherwise
  power-profiles-daemon directly on the system bus.

`flatpak-spawn --host` relies on the existing
`--talk-name=org.freedesktop.Flatpak` permission; no new host-spawn
permission is added. The added permissions are limited to the
services above.

## Flathub

Not submitted yet. Before a Flathub submission: vendor Cargo
dependencies for offline builds (`cargo vendor` + sources file),
pin the runtime, add screenshots to the metainfo, and validate
with `flatpak-builder` + `appstreamcli validate`. The manifest builds the release bundle in CI today (crates are
fetched during the build); vendoring is the Flathub step.
