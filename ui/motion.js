// OmniPlay Big Picture motion: smooth, compositor-friendly focus and view transitions.
//
// Loaded last. Focus moves inside the library update the existing tiles
// instead of rebuilding the grid, so CSS transitions on the focused tile
// are not restarted and no layout work is repeated. Focused tiles are
// scrolled into view with a short eased animation. View changes (library
// tabs, panels, dialogs, the Quick Menu) fade and slide in with transform
// and opacity only. Everything is skipped when the system asks for
// reduced motion or when Settings > Appearance > Animations is off.
(() => {
  const reducedQuery = window.matchMedia ? window.matchMedia("(prefers-reduced-motion: reduce)") : null;

  function reduced() {
    if (reducedQuery && reducedQuery.matches) return true;
    if (typeof settings !== "undefined" && settings && settings.animations === false) return true;
    return document.body.classList.contains("no-anim");
  }

  const EASE = (t) => 1 - Math.pow(1 - t, 3);

  // ---- Eased scrolling ------------------------------------------------

  const scrolls = new WeakMap();

  function animateScroll(el, prop, target, duration = 220) {
    const start = el[prop];
    const delta = target - start;
    const prev = scrolls.get(el);
    if (prev) cancelAnimationFrame(prev.raf);
    if (Math.abs(delta) < 1 || reduced() || duration <= 0) {
      el[prop] = target;
      return;
    }
    const state = { raf: 0 };
    const t0 = performance.now();
    const step = (now) => {
      const p = Math.min(1, (now - t0) / duration);
      el[prop] = start + delta * EASE(p);
      if (p < 1) state.raf = requestAnimationFrame(step);
    };
    state.raf = requestAnimationFrame(step);
    scrolls.set(el, state);
  }

  function isScrollable(el, axis) {
    const style = getComputedStyle(el);
    const overflow = axis === "x" ? style.overflowX : style.overflowY;
    if (!/(auto|scroll|overlay)/.test(overflow)) return false;
    return axis === "x" ? el.scrollWidth > el.clientWidth + 1 : el.scrollHeight > el.clientHeight + 1;
  }

  function scrollParent(el, axis) {
    for (let node = el.parentElement; node && node !== document.body; node = node.parentElement) {
      if (isScrollable(node, axis)) return node;
    }
    const root = document.scrollingElement || document.documentElement;
    return axis === "y" && root.scrollHeight > root.clientHeight + 1 ? root : null;
  }

  // Scrolls the nearest scroll containers so the element is fully visible,
  // keeping a margin for the sticky header and the focus glow.
  function smoothReveal(el, { center = false } = {}) {
    if (!el) return;
    const marginX = 56;
    const marginTop = 96;
    const marginBottom = 72;
    const strip = scrollParent(el, "x");
    if (strip) {
      const box = strip.getBoundingClientRect();
      const rect = el.getBoundingClientRect();
      let target = strip.scrollLeft;
      if (center) {
        target += rect.left + rect.width / 2 - (box.left + box.width / 2);
      } else if (rect.left < box.left + marginX) {
        target += rect.left - box.left - marginX;
      } else if (rect.right > box.right - marginX) {
        target += rect.right - box.right + marginX;
      }
      target = Math.max(0, Math.min(strip.scrollWidth - strip.clientWidth, target));
      animateScroll(strip, "scrollLeft", target);
    }
    const vertical = scrollParent(el, "y");
    if (vertical) {
      const box = vertical === document.scrollingElement || vertical === document.documentElement
        ? { top: 0, bottom: window.innerHeight }
        : vertical.getBoundingClientRect();
      const rect = el.getBoundingClientRect();
      let target = vertical.scrollTop;
      if (rect.top < box.top + marginTop) target += rect.top - box.top - marginTop;
      else if (rect.bottom > box.bottom - marginBottom) target += rect.bottom - box.bottom + marginBottom;
      target = Math.max(0, Math.min(vertical.scrollHeight - vertical.clientHeight, target));
      animateScroll(vertical, "scrollTop", target);
    }
  }

  // ---- Library focus without rebuilding the grid ----------------------

  function libraryVisible() {
    const grid = document.getElementById("grid");
    const main = document.querySelector("main");
    return grid && main && !main.hidden && !openPanel() && !activeModalOrPanel();
  }

  function sameOrder(cards, items) {
    if (cards.length !== items.length) return false;
    for (let i = 0; i < items.length; i++) {
      const item = items[i];
      if (item.isStoreTile) {
        if (!cards[i].classList.contains("store-tile")) return false;
      } else if (cards[i].dataset.gameId !== String(item.id || "")) {
        return false;
      }
    }
    return true;
  }

  // Returns true when the focus change was applied in place.
  function refocusLibrary() {
    if (!libraryVisible()) return false;
    const grid = document.getElementById("grid");
    if (section === "recent") {
      const rows = homeRows();
      if (!rows.length) return false;
      focusRow = Math.max(0, Math.min(focusRow, rows.length - 1));
      focusIndex = Math.max(0, Math.min(focusIndex, rows[focusRow].items.length - 1));
      const strips = grid.querySelectorAll(":scope > .tile-row > .row-strip");
      if (strips.length !== rows.length) return false;
      for (let r = 0; r < rows.length; r++) {
        if (!sameOrder(strips[r].querySelectorAll(":scope > .card"), rows[r].items)) return false;
      }
      grid.querySelectorAll(".card.focused").forEach((c) => c.classList.remove("focused"));
      const card = strips[focusRow].querySelector(`:scope > .card[data-idx="${focusIndex}"]`);
      if (!card) return false;
      card.classList.add("focused");
      renderHero(focusedItem());
      smoothReveal(card);
      return true;
    }
    if (!grid.classList.contains("grid-mode")) return false;
    const list = visibleGames();
    if (!list.length) return false;
    focusRow = 0;
    focusIndex = Math.max(0, Math.min(focusIndex, list.length - 1));
    const cards = grid.querySelectorAll(":scope > .card");
    if (!sameOrder(cards, list)) return false;
    grid.querySelectorAll(".card.focused").forEach((c) => c.classList.remove("focused"));
    const card = cards[focusIndex];
    card.classList.add("focused");
    renderHero(list[focusIndex]);
    smoothReveal(card);
    return true;
  }

  const baseMove = move;
  move = function (dx, dy) {
    if (!libraryVisible()) return baseMove(dx, dy);
    const grid = document.getElementById("grid");
    if (section === "recent") {
      const rows = homeRows();
      if (!rows.length) return;
      if (dy !== 0) {
        focusRow = Math.max(0, Math.min(rows.length - 1, focusRow + dy));
        focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex));
      }
      if (dx !== 0) {
        focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex + dx));
      }
    } else {
      const list = visibleGames();
      if (!list.length) return;
      const cols = Math.max(1, getComputedStyle(grid).gridTemplateColumns.split(" ").length);
      focusIndex = Math.max(0, Math.min(list.length - 1, focusIndex + dx + dy * cols));
    }
    if (!refocusLibrary()) render();
  };

  // Full renders (tab changes, filters, library reloads) still rebuild the
  // grid; reveal the focused tile instantly there, as before, but keep the
  // scroll position of untouched shelves stable.
  const baseRender = render;
  let lastViewKey = null;
  render = function (...args) {
    const result = baseRender.apply(this, args);
    const key = `${section}|${filter}|${searchText}`;
    if (lastViewKey !== null && key !== lastViewKey) animateViewIn(document.getElementById("grid"));
    lastViewKey = key;
    return result;
  };

  // ---- View transitions (transform + opacity only) ---------------------

  function animateViewIn(el, kind = "view") {
    if (!el || reduced()) return;
    el.classList.remove("om-anim-view", "om-anim-panel");
    // Restart the animation without reading layout: toggle on the next frame.
    requestAnimationFrame(() => {
      el.classList.add(kind === "panel" ? "om-anim-panel" : "om-anim-view");
    });
  }

  document.addEventListener("animationend", (e) => {
    if (e.target instanceof Element && (e.target.classList.contains("om-anim-view") || e.target.classList.contains("om-anim-panel"))) {
      e.target.classList.remove("om-anim-view", "om-anim-panel");
    }
  });

  const PANEL_SELECTOR = [...PANEL_IDS, "quick-panel", "feature-panel", "quit-dialog", "switcher-overlay", "firstrun", "osk-modal", "launch-log-modal", "collections-overlay", "profiles-overlay", "quick-search"]
    .map((id) => `#${id}`)
    .join(", ");

  const observer = new MutationObserver((records) => {
    for (const rec of records) {
      const el = rec.target;
      if (!(el instanceof Element)) continue;
      if (rec.attributeName === "hidden" && !el.hidden && el.matches(PANEL_SELECTOR)) {
        el.classList.remove("om-anim-panel");
        if (!reduced()) el.classList.add("om-anim-panel");
      }
    }
  });
  document.querySelectorAll(PANEL_SELECTOR).forEach((el) => observer.observe(el, { attributes: true, attributeFilter: ["hidden"] }));

  // Panel controls: keep the focused control visible with the same eased scroll.
  document.addEventListener("focusin", (e) => {
    const el = e.target;
    if (!(el instanceof Element)) return;
    const box = activeModalOrPanel();
    if (box && box.contains(el)) smoothReveal(el);
  });

  window.OmniPlayMotion = { reduced, smoothReveal, animateViewIn, refocusLibrary };
})();

// Clarify the existing Animations switch: turning it off reduces motion.
(() => {
  const input = document.getElementById("set-animations");
  const label = input && input.closest("label");
  if (!label || document.getElementById("set-animations-hint")) return;
  const hint = document.createElement("p");
  hint.id = "set-animations-hint";
  hint.className = "setting-hint";
  const sync = () => {
    hint.textContent = t("qs_reduce_motion_hint");
  };
  label.parentElement.appendChild(hint);
  const base = applyI18n;
  applyI18n = function (...args) {
    const r = base.apply(this, args);
    sync();
    return r;
  };
  sync();
})();
