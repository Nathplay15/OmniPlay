# Packaging

Release packages are built by GitHub Actions with tauri-action on
each platform's runner (see .github/workflows/release.yml):

| Platform | Format | Notes |
|---|---|---|
| Linux | `.deb` | Debian/Ubuntu and derivatives |
| Linux | `.rpm` | Fedora/openSUSE and derivatives |
| Linux | `.AppImage` | Portable, handheld-friendly |
| Linux | Flatpak | Planned; Flathub submission later |
| Windows | NSIS `.exe` installer | Per-user install, no admin needed |
| macOS | `.dmg` | Apple Silicon + Intel |

## Signing, honestly

- **Windows**: without a paid code-signing certificate, SmartScreen
  shows "Windows protected your PC" for new builds and Defender may
  scan aggressively. This is a reputation system, not a verdict on
  the code. Plan: buy an OV/EV certificate once the project can fund
  it, sign the installer and binaries in CI, publish SHA-256
  checksums with every release meanwhile.
- **macOS**: without a paid Apple Developer account, builds are not
  notarized and Gatekeeper warns on first launch (right-click →
  Open). Plan: Developer ID signing + notarization in CI once the
  account exists.
- **Linux**: packages are unsigned for now; checksums are published
  with each release. Repository signing comes with a real repo.

## Handhelds

The AppImage and the per-user Windows installer are the handheld
paths (Steam Deck, ROG Xbox Ally X): no admin rights, Big Screen UI
by default, gamepad navigation throughout.
