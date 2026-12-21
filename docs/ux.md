# UX principles

OmniPlay has a lot of features. The interface must never feel like
it. The rule: **Simple by default, Advanced on request.**

## Simple mode (default)

- Home is three sections: **Recent**, **Favorites**, **All games**.
- Search is always visible; playing a game is one click / one
  button press (A or Enter).
- No jargon: no store internals, no Proton build names, no
  integration levels on the home screen.
- First launch shows a short welcome card. Connecting stores is
  offered, never required, and **Skip** is always there. It is
  shown once.

## Advanced mode (opt-in)

- One explicit **Advanced** button toggles it; the choice is
  remembered. **Simple** brings the calm home back.
- Store filters and the advanced feature sections (save sync,
  mods, streaming, overlay, servers, cleanup, themes...) live
  here, grouped with plain labels.
- Advanced features are never imposed: nothing in Simple mode
  depends on configuring them.

## Layout QA

Guardrails in `tests/test_ui_qa.py`, run with
`python3 tests/test_ui_qa.py`:

- Anti-overscan safe margins (3.5vw / 3vh) on every edge, so TV
  overscan never cuts content.
- No clipped text: game titles clamp to two lines with ellipsis
  and expand to four when focused; store labels ellipsize; long
  words wrap instead of overflowing.
- Gamepad/keyboard focus is always visible (3px outline, never
  `outline: none`) and scrolls inside the safe area.
- Fluid type scale from Ally 1080p to 4K (`clamp()`), grid tiles
  shrink instead of clipping on narrow windows.
- Accessibility text size (100% / 125% / 150%) reflows the layout;
  `prefers-reduced-motion` disables animation.
- Titles and covers are HTML-escaped before rendering.

Real-device validation (Ally, TV overscan, 4K) remains on the
hardware checklist; the static QA catches regressions early.

## Big Screen redesign (0.2.2)

The focused game gets a hero: its cover blurred as backdrop, big
title, store chip in the store's color, Play/Install, Favorite and
Settings actions. The grid below uses glass cards with store
badges; focus scales with a white ring and accent glow. Stores are
short colored cards (monogram, state, game count, one button) with
details folded away. One launcher: engines install themselves,
games install and launch from OmniPlay, official clients stay
closed where the backend allows it.

Home layout follows the Xbox dashboard pattern Nathan picked as
the best launcher interface: dynamic fullscreen backdrop of the
focused game, horizontal rows (Continue, Recent, Favorites, All
games, Stores), enlarged focused tile, minimal top bar, side
guide, colored A/B/X/Y footer hints. Layout inspiration only; no
Microsoft assets, names or artwork.
