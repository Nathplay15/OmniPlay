#!/usr/bin/env python3
"""UI QA guardrails: no clipped text, visible focus, safe margins.

Static checks over ui/ so layout regressions are caught without a
browser. Run: python3 tests/test_ui_qa.py
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
css = (ROOT / "ui/style.css").read_text()
html = (ROOT / "ui/index.html").read_text()
js = (ROOT / "ui/app.js").read_text()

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

if failures:
    print("UI QA failures:")
    for failure in failures:
        print(" -", failure)
    sys.exit(1)
print("UI QA checks passed.")
