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

## Flathub

Not submitted yet. Before a Flathub submission: vendor Cargo
dependencies for offline builds (`cargo vendor` + sources file),
pin the runtime, add screenshots to the metainfo, and validate
with `flatpak-builder` + `appstreamcli validate`. The manifest builds the release bundle in CI today (crates are
fetched during the build); vendoring is the Flathub step.
