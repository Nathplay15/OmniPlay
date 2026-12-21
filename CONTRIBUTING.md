# Contributing to OmniPlay

Thanks for helping build one library for every store.

## Ground rules

- **Language**: code, comments, docs and commit messages in English.
- **License**: contributions are accepted under GPL-3.0, the project
  license. Backend tools (Legendary, gogdl, Nile) stay external
  processes; do not copy their code into this repository.
- **Honesty**: never fake store data. If a store cannot expose
  something, say so in the UI and docs (see docs/services.md).
- **No piracy features**: no download sources for pirated games, no
  DRM or anti-cheat circumvention. Manual entries are generic.

## Development

```sh
cargo test            # core + CLI, no GUI dependencies
cargo clippy --all-targets
cargo fmt --all
node --check ui/app.js
```

The Tauri shell needs your platform's webview development libraries;
see the Tauri prerequisites for Linux, Windows and macOS, then:

```sh
cd src-tauri && cargo tauri dev
```

## Pull requests

- One topic per PR, with tests for core logic changes.
- Connector changes must state how they were tested (which store,
  which platform, real account or fixture).
- UI changes must stay gamepad-navigable: every action reachable
  with D-pad + A/B/X.
