# Automatic updates (OTA)

OmniPlay updates itself from GitHub Releases, signed end to end.
The mechanism is the official `tauri-plugin-updater`; the channel
decision logic is OmniPlay's own, in
`crates/omniplay-core/src/updates.rs` (unit-tested).

## How it works for the user

- At startup OmniPlay quietly checks for a newer build (can be
  turned off) and shows a banner when one exists. Nothing is
  downloaded or installed without a click.
- **Settings → Updates** (the "Updates" button in the header)
  shows the current version, the channel, a "Check now" button,
  and, when an update exists, a one-click
  "Install X.Y.Z and restart" button with download progress.
- Channels:
  - **Stable** (default): only full releases. Prereleases are
    invisible.
  - **Prerelease**: the newest build overall, prereleases
    included. Switching back to Stable never offers a downgrade:
    you stay on the prerelease until a stable release passes it.
- Downgrades and same-version reinstalls are refused twice: by
  the core decision logic and by the updater plugin's own version
  comparator.
- `omniplay update check [--channel stable|prerelease]` does the
  same check from the CLI.

## How it works inside

1. The core fetches `GET /repos/Nathplay15/OmniPlay/releases`
   from the GitHub API, filters drafts and (on Stable)
   prereleases, picks the highest version, and refuses anything
   not strictly newer than the running build.
   GitHub only provides a moving "latest" alias for stable
   releases, so resolving the release through the API is what
   makes the prerelease channel possible at all.
2. The chosen release must carry a `latest.json` asset (the
   updater manifest tauri-action generates). Without it the UI
   says so and links the release page instead of failing
   mysteriously.
3. The shell hands that exact manifest URL to
   `tauri-plugin-updater`, which downloads the platform package,
   verifies its Ed25519 signature against the public key in
   `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`),
   installs it and restarts OmniPlay. A package signed with any
   other key is refused.
4. Per platform, the updater installs: AppImage on Linux
   (deb/rpm installs update through the package manager instead),
   the NSIS installer on Windows (`passive` mode), the app
   bundle on macOS.

## Signing key

The updater signature is separate from OS code signing
(SmartScreen/Gatekeeper, see packaging/README.md). It only proves
the update really comes from the OmniPlay maintainer.

- The **public** key lives in `src-tauri/tauri.conf.json`. It is
  not a secret.
- The **private** key must never be committed. It belongs in the
  GitHub Actions secret **`TAURI_SIGNING_PRIVATE_KEY`** (and
  `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` if the key has a password):
  repository → Settings → Secrets and variables → Actions → New
  repository secret.
- A keypair was generated on 2026-12-21 with the same minisign
  library the Tauri CLI uses (sign/verify round-trip checked);
  its public half is the one in `tauri.conf.json`. The private
  half was handed to the maintainer separately and must be put
  in the `TAURI_SIGNING_PRIVATE_KEY` Actions secret (empty
  password, so `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` can stay
  unset), then deleted from wherever it was handed over.
- To generate a fresh pair instead (before the first public
  release only, see rotation warning below), use the Tauri CLI:

  ```sh
  cargo install tauri-cli --version '^2'
  cargo tauri signer generate -w ~/.tauri/omniplay.key
  ```

  Put the `.pub` file content in `plugins.updater.pubkey`, the
  `.key` file content in the Actions secret, then delete the
  local `.key` copy (or keep it in a password manager). Losing
  the private key means shipped builds can never auto-update
  again — they would reject every future package — so back it up
  like a release credential.
- Rotating the key has the same consequence for already-shipped
  builds; only do it before the first public release, or accept
  one manual reinstall for existing users.

## Release workflow change (apply via the GitHub web UI)

`bundle.createUpdaterArtifacts` is already `true` in
`tauri.conf.json`, so tauri-action generates the `.sig` files and
`latest.json` — but only when the signing key is present in the
environment. The release workflow therefore needs the two
secrets passed through, and prerelease marking tied to the tag
so the Stable channel can see full releases. In
`.github/workflows/release.yml`, change the "Build packages"
step to:

```yaml
      - name: Build packages
        uses: tauri-apps/tauri-action@v0
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
          TAURI_SIGNING_PRIVATE_KEY: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}
          TAURI_SIGNING_PRIVATE_KEY_PASSWORD: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY_PASSWORD }}
        with:
          projectPath: src-tauri
          tagName: ${{ github.ref_name }}
          releaseName: "OmniPlay ${{ github.ref_name }}"
          releaseBody: "See CHANGELOG.md. Unsigned builds: verify the SHA-256 checksums."
          releaseDraft: true
          prerelease: ${{ contains(github.ref_name, '-') }}
```

Then, per release: tag `vX.Y.Z` for stable or `vX.Y.Z-beta.N`
for prerelease, let the workflow build, and **publish** the draft
release (drafts are invisible to the updater). Until the secret
exists, tagged builds fail at the signing step — that is
deliberate: an unsigned `latest.json` would be worse than none.

## Honest limits

- Not yet exercised end to end on real hardware: no signed
  release exists yet, so download/verify/install/restart has not
  run against a real GitHub release on Linux, Windows or macOS.
  The decision logic is unit-tested; the plugin is the official
  one, wired per its documented Rust API.
- deb/rpm installs do not self-update (package manager's job);
  AppImage, NSIS and macOS bundle installs do.
- The update check uses the unauthenticated GitHub API
  (60 requests/hour/IP): plenty for a startup check, and a
  rate-limit answer is shown as a plain error, never a crash.
