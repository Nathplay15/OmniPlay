// Readability settings, high-contrast theme generation and accessible names.
(() => {
  const KEY = "omniplay-accessibility";
  const root = document.documentElement;
  const byId = (id) => document.getElementById(id);
  const tr = (key) => (typeof t === "function" ? t(key) : key);

  function load() {
    try {
      const value = JSON.parse(localStorage.getItem(KEY) || "{}");
      return {
        highContrast: value?.highContrast === true,
        strongFocus: value?.strongFocus === true,
      };
    } catch {
      return { highContrast: false, strongFocus: false };
    }
  }
  let prefs = load();
  let generated = false;

  function setAttr(el, name, value) {
    if (!el) return;
    if (value === null) {
      if (el.hasAttribute(name)) el.removeAttribute(name);
    } else if (el.getAttribute(name) !== value) {
      el.setAttribute(name, value);
    }
  }

  function splitSelectors(text) {
    const out = [];
    let depth = 0, current = "", quote = "";
    for (const ch of text) {
      if (quote) {
        if (ch === quote) quote = "";
      } else if (ch === '"' || ch === "'") quote = ch;
      else if (ch === "(" || ch === "[") depth++;
      else if (ch === ")" || ch === "]") depth--;
      if (ch === "," && depth === 0 && !quote) {
        out.push(current.trim());
        current = "";
      } else current += ch;
    }
    if (current.trim()) out.push(current.trim());
    return out;
  }

  const HC = 'html[data-contrast="high"]';
  function scope(selector) {
    if (/^:root|^html/.test(selector)) {
      return HC + selector.replace(/^:root|^html/, "");
    }
    if (selector.includes("&")) return HC + " " + selector.replace(/&/g, "");
    return HC + " " + selector;
  }

  // Decorative indicators keep a bright color; everything else becomes a
  // dark surface behind white text.
  const decorative = /(#ambient|\.dl-fill|\.dl-dot|card-dl-strip span|progress|gd-ach-fill|stats-row-bar|stats-bar|brand-ring|about-ring|empty-ring|brand-dot|cold-splash-dot|row-head h3::before|#guide button\.active::before|\.dock-btn\.active::after|\.color-choice)/;
  const preserveLogo = /^(\.store-badge\.icon-only|\.store-logo|\.profile-avatar|\.guide-recent-thumb)$/;

  function backgroundOf(style) {
    const shorthand = style.getPropertyValue("background");
    if (shorthand) return shorthand;
    const color = style.getPropertyValue("background-color");
    const image = style.getPropertyValue("background-image");
    return [image, color].filter(Boolean).join(" ");
  }

  function generateHighContrast() {
    if (generated) return;
    generated = true;

    function walk(rules) {
      let out = "";
      for (const rule of rules) {
        if (rule.selectorText && rule.style) {
          const selectors = splitSelectors(rule.selectorText);
          const style = rule.style;
          const bg = backgroundOf(style);
          const opacity = style.getPropertyValue("opacity");
          for (const selector of selectors) {
            if (decorative.test(selector) || preserveLogo.test(selector)) continue;
            const declarations = [];
            if (bg) {
              if (/^(transparent|none|inherit|initial|unset)$/.test(bg.trim())) {
                declarations.push("background: transparent !important");
              } else if (/overlay|dialog$|#quit-dialog|#firstrun|osk-modal|launch-log-modal|shot-lightbox/.test(selector) && !/\.dialog-card/.test(selector)) {
                declarations.push("background: rgba(0, 0, 0, 0.94) !important");
              } else {
                declarations.push("background: #000000 !important");
              }
            }
            if (opacity !== "") {
              const n = parseFloat(opacity);
              if (n > 0 && n < 1 && !/cold-splash/.test(selector)) {
                declarations.push("opacity: 1 !important");
              }
            }
            if (declarations.length) out += scope(selector) + " { " + declarations.join("; ") + "; }\n";
          }
          if (rule.cssRules && rule.cssRules.length) out += walk(rule.cssRules);
        } else if (rule.cssRules) {
          if (rule.type === CSSRule.KEYFRAMES_RULE) continue;
          const inner = walk(rule.cssRules);
          if (!inner) continue;
          if (rule.media) out += "@media " + rule.media.mediaText + " {\n" + inner + "}\n";
          else if (rule.conditionText) out += "@supports " + rule.conditionText + " {\n" + inner + "}\n";
          else out += inner;
        }
      }
      return out;
    }

    let css = "";
    let finalSheet = null;
    for (const sheet of document.styleSheets) {
      const href = sheet.href || "";
      let rules;
      try { rules = sheet.cssRules; } catch { continue; }
      if (href.endsWith("/accessibility.css")) {
        finalSheet = rules;
        continue;
      }
      css += walk(rules);
    }
    // Copy default accessibility backgrounds too, but never the manual
    // high-contrast rules, which are appended below as-is.
    if (finalSheet) {
      const defaults = [...finalSheet].filter((r) => r.selectorText && !r.selectorText.includes("data-contrast") && !r.selectorText.includes("data-focus"));
      css += walk(defaults);
    }

    const style = document.createElement("style");
    style.id = "accessibility-high-contrast";
    style.textContent = css;
    // Insert before accessibility.css so its explicit high-contrast and
    // focus rules take precedence over the generated surfaces.
    const link = [...document.querySelectorAll('link[rel="stylesheet"]')].find((l) => l.getAttribute("href") === "accessibility.css");
    if (link) link.before(style);
    else document.head.appendChild(style);
  }

  function updateFooter() {
    const footer = document.querySelector("body > footer");
    if (!footer) return;
    if (root.hasAttribute("data-text-size")) {
      root.style.setProperty("--a11y-footer-h", Math.ceil(footer.getBoundingClientRect().height) + "px");
    } else {
      root.style.removeProperty("--a11y-footer-h");
    }
  }

  function apply() {
    const index = typeof textScaleIndex === "number" ? textScaleIndex : 0;
    if (index === 1 || index === 2) root.dataset.textSize = index === 1 ? "large" : "xlarge";
    else delete root.dataset.textSize;
    if (prefs.highContrast) {
      generateHighContrast();
      root.dataset.contrast = "high";
    } else delete root.dataset.contrast;
    if (prefs.strongFocus) root.dataset.focus = "strong";
    else delete root.dataset.focus;

    const contrast = byId("set-high-contrast");
    const focus = byId("set-strong-focus");
    if (contrast) contrast.checked = prefs.highContrast;
    if (focus) focus.checked = prefs.strongFocus;
    updateFooter();
  }

  function persistProfile() {
    window.OmniPlayProfiles?.savePreferences?.();
  }

  function save() {
    try { localStorage.setItem(KEY, JSON.stringify(prefs)); } catch { /* Keep the current session preference. */ }
    apply();
    persistProfile();
  }

  // Translate static labels while preserving any labels supplied by other modules.
  const labelMap = {
    "guide-quick": "nav_gaming",
    "guide-settings": "nav_settings",
    "search": "search_ph",
    "search-osk-btn": "a11y_open_osk",
    "win-minimize": "nav_minimize",
    "win-fullscreen": "a11y_fullscreen",
    "win-close": "nav_quit",
    "guide": "a11y_guide",
    "sections": "a11y_sections",
    "settings-nav": "a11y_settings_categories",
    "hero": "a11y_focused_game",
    "grid": "a11y_library",
    "settings": "nav_settings",
    "downloads-panel": "downloads_title",
    "stores": "stores_title",
    "game-settings": "btn_game_settings",
    "game-detail": "btn_details",
    "osk-modal": "a11y_osk",
    "osk-preview": "a11y_osk_preview",
    "rom-folder-input": "a11y_rom_folder",
    "hdr-status": "a11y_system_status",
  };

  let rowId = 0;
  function enhance(scopeRoot = document) {
    for (const [id, key] of Object.entries(labelMap)) {
      const value = tr(key);
      if (value && value !== key) setAttr(byId(id), "aria-label", value);
    }
    for (const el of document.querySelectorAll("[data-a11y-text]")) {
      const value = tr(el.getAttribute("data-a11y-text"));
      if (el.textContent !== value) el.textContent = value;
    }

    for (const group of document.querySelectorAll(".window-controls, .mode-dock")) {
      setAttr(group, "aria-label", tr(group.classList.contains("window-controls") ? "a11y_window" : "a11y_mode"));
    }
    const quick = byId("quick-panel");
    if (quick) {
      setAttr(quick, "role", "dialog");
      setAttr(quick, "aria-label", tr("nav_gaming"));
    }

    for (const b of document.querySelectorAll("#guide button, #sections button[data-section], #settings-nav button")) {
      setAttr(b, "aria-current", b.classList.contains("active") ? (b.closest("#guide") ? "page" : "true") : null);
    }
    for (const b of document.querySelectorAll("#dock-fullscreen, #dock-desktop, #filters button")) {
      setAttr(b, "aria-pressed", String(b.classList.contains("active")));
    }
    for (const [buttonId, panelId] of [
      ["gaming-pill", "quick-panel"],
      ["guide-quick", "quick-panel"],
      ["search-osk-btn", "osk-modal"],
      ["collections-open", "collections-overlay"],
    ]) {
      const button = byId(buttonId), panel = byId(panelId);
      if (button && panel) {
        setAttr(button, "aria-haspopup", "dialog");
        setAttr(button, "aria-controls", panelId);
        setAttr(button, "aria-expanded", String(!panel.hidden));
      }
    }

    for (const row of scopeRoot.querySelectorAll(".tile-row")) {
      const heading = row.querySelector(".row-head h3");
      if (heading) {
        if (!heading.id) heading.id = "a11y-row-" + (++rowId);
        setAttr(row, "role", "group");
        setAttr(row, "aria-labelledby", heading.id);
      }
    }
    for (const card of scopeRoot.querySelectorAll(".card")) {
      const title = card.querySelector(".title")?.textContent.trim() || "";
      if (!title) continue;
      const state = card.querySelector(".card-state")?.textContent.trim() || "";
      const store = card.querySelector(".store-badge")?.getAttribute("title") || "";
      setAttr(card, "role", "group");
      setAttr(card, "aria-label", [title, store, state].filter(Boolean).join(", "));
      const play = card.querySelector(".play-button");
      if (play) {
        const action = play.textContent.replace(/^[▶\s]+/u, "").trim();
        setAttr(play, "aria-label", action + ": " + title);
      }
      if (card.classList.contains("card-windows-only")) setAttr(card, "aria-description", card.title || null);
    }

    // Give unnamed controls a name without replacing existing accessible names.
    for (const el of scopeRoot.querySelectorAll("button, a[href], input, select, textarea")) {
      if (el.type === "hidden" || labelMap[el.id]) continue;
      if (el.hasAttribute("aria-labelledby")) continue;
      const existing = el.getAttribute("aria-label");
      const managed = el.hasAttribute("data-a11y-derived");
      if (existing && !managed) continue;
      const isField = ["INPUT", "SELECT", "TEXTAREA"].includes(el.tagName);
      if (isField && el.labels && el.labels.length) continue;
      const text = isField ? "" : (el.textContent || "").trim();
      if (!isField && /[\p{L}\p{N}]/u.test(text)) continue;
      if (!isField && el.querySelector("img[alt]:not([alt=''])")) continue;
      let name = (el.getAttribute("title") || "").trim();
      if (!name && isField) {
        name = (el.getAttribute("placeholder") || "").trim();
        if (/^[/\\]|^[A-Za-z]:[\\/]/.test(name)) name = "";
      }
      if (name) {
        setAttr(el, "aria-label", name);
        setAttr(el, "data-a11y-derived", "");
      }
    }

    for (const key of scopeRoot.querySelectorAll('.osk-key[data-k="⌫"]')) {
      setAttr(key, "aria-label", tr("a11y_backspace"));
    }

    // Images without an alternative are decorative covers; the card or row
    // already provides the game title.
    for (const img of scopeRoot.querySelectorAll("img:not([alt])")) setAttr(img, "alt", "");
    for (const svg of scopeRoot.querySelectorAll("button svg:not([aria-label]):not([role='img']), .store-badge svg")) {
      setAttr(svg, "aria-hidden", "true");
    }

    for (const dialog of document.querySelectorAll('[role="dialog"]')) {
      if (dialog.matches(".panel, #quick-panel")) continue;
      if (!dialog.hasAttribute("aria-label") && !dialog.hasAttribute("aria-labelledby")) {
        const heading = dialog.querySelector("h1, h2, h3");
        if (heading?.textContent.trim()) setAttr(dialog, "aria-label", heading.textContent.trim());
      }
    }
  }

  let scheduled = false;
  function schedule() {
    if (scheduled) return;
    scheduled = true;
    requestAnimationFrame(() => {
      scheduled = false;
      enhance();
      updateFooter();
    });
  }

  byId("set-high-contrast")?.addEventListener("change", (e) => {
    prefs.highContrast = e.target.checked;
    save();
  });
  byId("set-strong-focus")?.addEventListener("change", (e) => {
    prefs.strongFocus = e.target.checked;
    save();
  });
  byId("set-text-size")?.addEventListener("change", () => {
    apply();
    persistProfile();
  });

  const observer = new MutationObserver((records) => {
    for (const record of records) {
      if (record.type === "attributes" && record.attributeName?.startsWith("aria-")) continue;
      schedule();
      break;
    }
  });
  observer.observe(document.body, {
    subtree: true,
    childList: true,
    attributes: true,
    attributeFilter: ["class", "hidden", "title"],
  });
  new MutationObserver(schedule).observe(root, { attributes: true, attributeFilter: ["lang"] });

  // Keep the active library tab visible when large text makes the tab bar scroll.
  document.addEventListener("focusin", (e) => {
    const tab = e.target.closest?.("#sections button");
    if (tab && root.hasAttribute("data-text-size")) {
      tab.scrollIntoView({ block: "nearest", inline: "nearest" });
    }
  });

  const footer = document.querySelector("body > footer");
  if (footer && "ResizeObserver" in window) new ResizeObserver(updateFooter).observe(footer);

  window.OmniPlayAccessibility = {
    apply,
    get: () => ({ ...prefs }),
    set(next) {
      prefs = {
        highContrast: typeof next?.highContrast === "boolean" ? next.highContrast : prefs.highContrast,
        strongFocus: typeof next?.strongFocus === "boolean" ? next.strongFocus : prefs.strongFocus,
      };
      save();
    },
  };
  apply();
  enhance();
})();
