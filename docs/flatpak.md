# Flatpak

A Flatpak manifest lives in `packaging/flatpak/`
(`io.github.Nathplay15.OmniPlay.yml`, with desktop file and
AppStream metainfo).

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

## Flathub

Not submitted yet. Before a Flathub submission: vendor Cargo
dependencies for offline builds (`cargo vendor` + sources file),
pin the runtime, add screenshots to the metainfo, and validate
with `flatpak-builder` + `appstreamcli validate`. The manifest is
ready for local builds; a CI Flatpak build job is the next step.
