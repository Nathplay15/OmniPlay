#!/usr/bin/env python3
"""UI QA guardrails: no clipped text, visible focus, safe margins.

Static checks over ui/ so layout regressions are caught without a
browser. Run: python3 tests/test_ui_qa.py
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
css = (ROOT / "ui/style.css").read_text(encoding="utf-8")
html = (ROOT / "ui/index.html").read_text(encoding="utf-8")
js = (ROOT / "ui/app.js").read_text(encoding="utf-8")

failures = []


def check(condition, message):
    if not condition:
        failures.append(message)


# Anti-overscan safe margins, applied to header/main/footer.
check("--safe-x" in css and "--safe-y" in css, "safe-area variables missing")
check(css.count("var(--safe-x)") >= 3, "safe-x not applied to layout")
check("overflow-x: hidden" in css, "horizontal overflow not prevented")

# No clipped text: titles clamp with ellipsis, expand on focus.
check("-webkit-line-clamp: 2" in css, "title clamp missing")
check(".card.focused .title" in css, "focused title does not expand")
check("text-overflow: ellipsis" in css, "ellipsis truncation missing")
check("overflow-wrap: anywhere" in css, "long words can overflow")

# Focus always visible, never removed.
check("outline: none" not in css, "outline:none would hide focus")
check(".card.focused" in css and "outline: 3px" in css, "card focus outline missing")
check(":focus-visible" in css, "focus-visible style missing")
check("scroll-margin" in css, "focused card can hide under safe margin")

# Fluid type Ally 1080p -> 4K, accessibility text size.
check("clamp(" in css, "fluid type scale missing")
check("--text-scale" in css and "omniplay-text-scale" in js, "text size setting missing")
check("prefers-reduced-motion" in css, "reduced motion not honored")

# No fixed layout width that breaks small windows.
for match in re.finditer(r"(?<!max-)(?<!min-)width:\s*(\d+)px", css):
    check(int(match.group(1)) <= 720, f"fixed width {match.group(1)}px too large")

# Simple by default, advanced opt-in, skippable first run.
check('id="mode-toggle"' in html, "advanced toggle missing")
check("omniplay-advanced" in js, "advanced mode not persisted")
check('id="firstrun-skip"' in html, "first-run skip missing")
check("omniplay-welcomed" in js, "first-run shown-once missing")
check('id="search"' in html, "search missing")
check("escapeHtml" in js, "titles not escaped")

# Updates: banner, Settings section, channel + auto-check persisted.
check('id="update-banner"' in html, "update banner missing")
check('id="updates"' in html and 'id="update-channel"' in html, "updates settings missing")
check('id="update-progress"' in html, "update progress missing")
check("omniplay-update-channel" in js, "update channel not persisted")
check("check_update" in js and "install_update" in js, "update commands not wired")
check('id="autostart-toggle"' in html, "autostart toggle missing")
check("autostart_set" in js, "autostart not wired")


# --- 0.2.1 regression guardrails (real-user report) ---
# Launch: Play button visible, errors toasted, never swallowed.
check('play-button' in js and '▶ Play' in js, "visible Play button missing")
check('id="toast"' in html and 'function toast' in js, "toast missing")
check('Could not launch' in js, "launch errors not shown")
check('scan_report' in js, "scan errors/stores not surfaced")
check('DEMO_GAMES' in js and 'Library scan failed' in js, "demo fallback must be honest")

# Stores screen reachable from header in both modes + manual add.
for element in ["stores-toggle", "add-game-toggle", "stores", "stores-list",
                "stores-rescan", "manual-title", "manual-executable", "manual-add"]:
    check(f'id="{element}"' in html, f"stores element {element} missing")
check('store_connect' in js and 'add_manual_game' in js, "store commands not wired")
check('openStores' in js, "stores screen unreachable")

# Every core module surfaces in the Advanced catalog.
lib = (ROOT / "crates/omniplay-core/src/lib.rs").read_text(encoding="utf-8")
modules = re.findall(r"pub mod (\w+);", lib)
for module in modules:
    if module in ("connector", "model", "vdf"):
        continue  # internal plumbing, not a user feature
    check(f'"{module}"' in js, f"core module {module} missing from Advanced catalog")
check('feature-panel' in html and 'openFeature' in js, "feature panels missing")

# Every invoke() in the UI exists in the Tauri shell handler.
shell = (ROOT / "src-tauri/src/main.rs").read_text(encoding="utf-8")
for command in sorted(set(re.findall(r'invoke\("(\w+)"', js))):
    check(command in shell, f"UI invokes unknown shell command {command}")

# Typing in fields must not trigger game shortcuts; stick + Y wired.
check('tag === "INPUT"' in js, "keyboard shortcuts hijack typing")
check('lastStickMove' in js, "left stick navigation missing")
check('edge(3)' in js, "Y button game settings missing")


# Backend engines install themselves: one-click Install & connect
# with progress, never "install it by hand" instructions.
check("install-backend" in js and "Install & connect" in js,
      "one-click backend install missing from Stores")
check("install_backend" in js and "backend-progress" in js,
      "backend download progress not wired")
check("Rescan after installing" not in js,
      "manual backend install wording is back")

# Big Screen redesign: hero, store colors, collapsed details,
# install-from-OmniPlay, no wall of text in store cards.
check('id="hero"' in html and "hero-bg" in html, "hero section missing")
check("blur(28px)" in css, "hero blurred cover backdrop missing")
check("renderHero" in js and "hero-play" in js, "hero not wired")
# Store logos: every known store has a mark, rendered as an accessible SVG.
store_labels_block = re.search(r"const STORE_LABELS = \{(.*?)\n\};", js, re.S)
store_svgs_block = re.search(r"const STORE_SVGS = \{(.*?)\n\};", js, re.S)
if store_labels_block and store_svgs_block:
    label_ids = set(re.findall(r"^\s+(\w+):", store_labels_block.group(1), re.M))
    icon_ids = set(re.findall(r"^\s+(\w+):", store_svgs_block.group(1), re.M))
    check(label_ids <= icon_ids, "store logo missing for a labeled store")
else:
    check(False, "store logo definitions missing")
check('viewBox="0 0 24 24" preserveAspectRatio="xMidYMid meet" fill="currentColor"' in js,
      "store logos must use a centered, currentColor SVG")
check('role="img" aria-label="' in js,
      "store logos must include accessible store names")

check("STORE_COLORS" in js and "store-badge" in js, "store colors/badges missing")
check("<details>" in js and "store-logo" in js, "store cards not short/collapsed")
check("install_game" in js, "install from OmniPlay not wired")
check("store_connect_code" in js, "in-app GOG code sign-in missing")

# Xbox-inspired home: dynamic backdrop, tile rows, guide, pad buttons.
check('id="ambient"' in html and 'id="guide"' in html, "ambient/guide missing")
check("homeRows" in js and "tile-row" in js and "row-strip" in css, "tile rows missing")
check("Continue" in js and "Favorites" in js and "Stores" in js, "home rows incomplete")
check("xb-a" in html and "xb-b" in html and "xb-x" in html and "xb-y" in html,
      "Xbox pad footer buttons missing")
check("scroll-snap" in css, "row scroll snap missing")

# 0.2.3: window controls, quit confirmation, real Settings screen.
for element in ["win-close", "win-minimize", "win-fullscreen",
                "guide-quit", "guide-settings", "settings",
                "settings-nav", "quit-dialog", "quit-confirm"]:
    check(f'id="{element}"' in html, f"window/settings element {element} missing")
for command in ["window_close", "window_minimize", "window_toggle_fullscreen"]:
    check(command in js and command in shell, f"{command} not wired end to end")
check("downloadsInProgress" in js and "A download is in progress" in js,
      "quit during download not confirmed")
check("requestQuit" in js, "quit flow missing")
for cat in ["general", "appearance", "library", "downloads",
            "controller", "proton", "updates", "about"]:
    check(f'data-cat="{cat}"' in html and f'data-page="{cat}"' in html,
          f"settings category {cat} missing")
check("omniplay-settings" in js and "applySettings" in js,
      "settings not persisted/applied")
check("settings.deadzone" in js and "settings.mapping" in js,
      "controller settings not used by gamepad polling")
check("extraFolders" in js, "scan folders not passed to the core")
check("movePanelFocus" in js, "panels not gamepad navigable")
# Hero/guide wiring must not hide inside another click handler.
check(js.index('hero-play")') < js.index("applyTextScale();\n\n// First launch"),
      "hero wiring still nested")
# Styled form controls, no raw HTML inputs.
check('input[type="checkbox"]' in css and "appearance: none" in css,
      "checkboxes unstyled")
check(".window-controls" in css and "#settings-nav" in css
      and ".dialog-card" in css, "0.2.3 chrome unstyled")
# Flatpak bundle: icon installed, network build for crates.
manifest = (ROOT / "packaging/flatpak/io.github.Nathplay15.OmniPlay.yml").read_text(encoding="utf-8")
check("hicolor/512x512/apps" in manifest, "flatpak icon not installed")
check("--share=network" in manifest, "flatpak build cannot fetch crates")
# GNOME 47's rust-stable is rustc 1.89, below the 1.92 our locked
# dependencies require; the runtime must stay on 49 or newer.
runtime = re.search(r"runtime-version:\s*'(\d+)'", manifest)
check(runtime is not None and int(runtime.group(1)) >= 49,
      "flatpak runtime too old for dependency rustc")
# Old flatpak-builder runs legacy appstream-compose inside the SDK,
# where it no longer exists; compose must stay off for bundles.
check("appstream-compose: false" in manifest,
      "flatpak appstream-compose breaks bundle cleanup")
check("/app/share/metainfo/io.github.Nathplay15.OmniPlay.metainfo.xml"
      in manifest, "flatpak metainfo not installed")
# cfg!(unix) is runtime-only: Unix-only imports behind it still
# compile (and fail) on Windows. They must sit behind #[cfg].
check("cfg!(unix)" not in shell,
      "cfg!(unix) in shell compiles Unix code on Windows")
check("#[cfg(unix)]" in shell and "#[cfg(not(unix))]" in shell,
      "executable check not cfg-guarded per platform")

# New v0.9+ security, controller navigation & core wiring guardrails.
check("activeModalOrPanel" in js, "modals/overlays not gamepad navigable")
check("safeArtUrl(item.cover" in js, "Game Detail poster bypasses safeArtUrl")
check("get_running_game" in shell and "stop_running_game" in shell,
      "running game tracking commands missing in shell")
check("handheld_recommendation" in shell and "pick_random_game" in shell,
      "handheld/shuffle core commands missing in shell")
check("allowCountries=FR" not in shell,
      "free games API still hardcoded to FR")
check("steam_status" in shell and "steam_start_hidden" in shell and "steam_shutdown" in shell,
      "Invisible Steam commands missing in shell")
check("set-steam-bg-enabled" in html and "refreshSteamStatus" in js,
      "Settings -> Steam UI not wired")
check("fetch_game_hltb" in shell and "fetch_game_achievements" in shell,
      "HLTB / achievements commands missing in shell")
check("list_game_screenshots" in shell and "import_game_screenshot" in shell,
      "screenshot gallery commands missing in shell")
check('"shot-lightbox"' in js and 'id="shot-lightbox"' in html,
      "screenshot lightbox missing or not registered in OVERLAY_IDS")

# Per-game & global controller remapping UI guardrails.
for element in ["settings-ctrl-section", "settings-ctrl-mode", "settings-ctrl-editor",
                "global-ctrl-remapping", "global-ctrl-editor", "global-ctrl-save", "global-ctrl-reset"]:
    check(f'id="{element}"' in html, f"controller remapping element {element} missing")
for command in ["controller_presets", "controller_preset_profile",
                "get_default_controller_profile", "save_default_controller_profile"]:
    check(command in js and command in shell, f"controller remapping command {command} not wired")
check("renderControllerEditor" in js and "controller_profile" in js,
      "per-game controller remapping editor not wired")

# System Wine failures offer a shortcut to Settings -> Proton.
check("toast-open-proton" in js and "function openProtonSettings" in js,
      "system Wine failure notification cannot open Settings -> Proton")
check('id="set-install-ge"' in html, "GE-Proton install button missing")
status_rs = (ROOT / "crates/omniplay-core/src/launch_status.rs").read_text(encoding="utf-8")
for phrase in ["Install GE-Proton in Settings → Proton",
               "Select an installed Proton build in Settings → Proton"]:
    check(phrase in js and phrase in status_rs,
          f"Proton settings shortcut does not match launcher message: {phrase}")

# Accessibility integration and valid CSS block structure.
for element in ["set-text-size", "set-high-contrast", "set-strong-focus"]:
    check(f'id="{element}"' in html, f"accessibility setting {element} missing")
for asset in ["accessibility.css", "accessibility-i18n.js", "accessibility.js"]:
    check(asset in html and (ROOT / "ui" / asset).is_file(), f"accessibility asset {asset} missing")
check('"omniplay-accessibility"' in (ROOT / "ui/profiles.js").read_text(encoding="utf-8"),
      "accessibility preferences are not stored per profile")
for sheet in sorted((ROOT / "ui").glob("*.css")):
    text = re.sub(r"/\*.*?\*/", "", sheet.read_text(encoding="utf-8"), flags=re.S)
    text = re.sub(r"""(['"])(?:\\.|(?!\1).)*?\1""", "", text)
    depth = 0
    for ch in text:
        if ch == "{":
            depth += 1
        elif ch == "}":
            depth -= 1
        if depth < 0:
            break
    check(depth == 0, f"unbalanced CSS braces in {sheet.name}")

# Security configuration guardrails.
import json
_conf = json.loads((ROOT / "src-tauri/tauri.conf.json").read_text(encoding="utf-8"))
_csp = {}
for _part in _conf["app"]["security"]["csp"].split(";"):
    _bits = _part.split()
    if _bits:
        _csp[_bits[0]] = _bits[1:]
check(_csp.get("script-src") == ["'self'"], "CSP must only allow bundled scripts")
for _directive in ("object-src", "base-uri", "frame-src", "form-action"):
    check(_csp.get(_directive) == ["'none'"], f"CSP must disable {_directive}")
check(not any(x in _csp.get("connect-src", []) for x in ("*", "https:", "http:")),
      "CSP must not allow arbitrary connections from the interface")
for _cap_file in sorted((ROOT / "src-tauri/capabilities").glob("*.json")):
    _cap = json.loads(_cap_file.read_text(encoding="utf-8"))
    check(_cap.get("windows") == ["main"] and not _cap.get("remote"),
          f"{_cap_file.name} must only grant access to the local main window")
    check(set(_cap.get("permissions", [])) <= {"core:event:allow-listen", "core:event:allow-unlisten"},
          f"{_cap_file.name} grants unused webview permissions")
_updater = _conf.get("plugins", {}).get("updater", {})
check(bool(_updater.get("pubkey")), "updater public key is missing")
check(bool(_updater.get("endpoints")) and all(e.startswith("https://") for e in _updater.get("endpoints", [])),
      "updater endpoints must use HTTPS")
check(not any(k.startswith("dangerous") for k in _updater), "updater has a dangerous option")
check(not re.search(r"<script(?![^>]*\bsrc=)[^>]*>", html, re.I), "inline script in index.html")
for _ui_file in sorted((ROOT / "ui").glob("*.js")):
    _text = _ui_file.read_text(encoding="utf-8")
    check(not re.search(r"plugin:[a-z-]+\|", _text),
          f"{_ui_file.name} calls a Tauri plugin directly")

if failures:
    print("UI QA failures:")
    for failure in failures:
        print(" -", failure)
    sys.exit(1)
print("UI QA checks passed.")
