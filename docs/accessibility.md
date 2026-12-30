# Readability and accessibility

Open **Settings → Appearance → Readability and accessibility**. The controls
work with a mouse, touch, keyboard, and controller (A cycles the text size or
toggles an option). Changes apply immediately and are saved separately for each
user profile.

- **Text size**: Default (100%), Large (125%), or Extra large (150%). Larger
  sizes also enlarge touch targets (at least 48 px and 54 px for main controls)
  and reflow the header, sidebar, game tiles, and settings. Existing saved
  percentages are preserved.
- **High contrast**: white text on black backgrounds, clearly outlined controls,
  and yellow selected items. It hides dynamic artwork behind text and targets
  WCAG AAA contrast (at least 7:1). It also uses the stronger focus indicator.
- **Stronger focus indicator**: a thick yellow outline with a dark outer ring,
  visible during keyboard, controller, and touch navigation.

## Default contrast audit

The default theme is tested against WCAG AA (at least 4.5:1 for all text,
without using the lower threshold allowed for large text). The audit found and
fixed insufficient contrast for:

| Element | Before |
| --- | --- |
| Gradient Play buttons with white text | 2.28:1 |
| Active controls in the monochrome, cyan, amber, and violet accent themes | As low as 1.23:1 (monochrome) |
| Controller B and X hints | 3.76:1 and 3.68:1 |
| Game tile fallback artwork | 3.94:1 |
| Input placeholders | 4.07–4.10:1 |
| Secondary text on lighter dark surfaces | 3.93–4.46:1 |

Secondary text, text over game artwork, and disabled-control labels were also
improved. Disabled controls remain distinguishable by their dashed borders.

## Screen readers

Navigation, game cards, play buttons, form fields, icon-only buttons, and the
Quick Menu have accessible names and state attributes. These attributes are
maintained as the interface changes and when the language changes.

## Automated checks

```sh
node tests/test_accessibility.mjs
node tests/test_accessibility.mjs --screenshots /tmp/omniplay-accessibility
node tests/test_accessibility.mjs --quick
```

The browser test needs Node.js, Chrome, and the playwright-core or playwright
package. Set `PLAYWRIGHT_MODULE` to the package location and `CHROME` to the
browser executable if they are not found automatically. It runs offline with
demo games and checks Big Picture at 1280×800 and desktop at 1920×1080, all three
text sizes, high contrast, accent themes, accessible names, translations, and
persistence. `python3 tests/test_ui_qa.py` checks the static integration.
