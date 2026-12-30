// OmniPlay controller quick search.
//
// A global search overlay for Big Picture and desktop mode. It searches
// the library, smart collections, stores and settings at once, is typed
// with the built-in controller on-screen keyboard, keeps recent searches
// and offers an A-Z letter jump.
//
// Open it with the right stick click (R3), Ctrl+K, Ctrl+F, or the search
// button in the header. Y keeps its mapped action (game settings).
(() => {
  const RECENT_KEY = "omniplay-quick-search-recent";
  const MAX_RECENT = 8;
  const MAX_GAMES = 12;
  const LETTERS = ["#", ..."ABCDEFGHIJKLMNOPQRSTUVWXYZ"];

  const tr = (key, vars = {}) => t("qs_" + key).replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  const esc = (s) => escapeHtml(s);

  const state = {
    open: false,
    query: "",
    zone: "keys", // keys | results | letters | recent
    keyRow: 0,
    keyCol: 0,
    symbols: false,
    resultIndex: 0,
    letterIndex: 1,
    recentIndex: 0,
    results: [],
    returnFocus: null,
    stickAt: 0,
  };

  // ---- Recent searches ------------------------------------------------

  function readRecent() {
    try {
      const list = JSON.parse(localStorage.getItem(RECENT_KEY) || "[]");
      return Array.isArray(list) ? list.filter((s) => typeof s === "string" && s.trim()).slice(0, MAX_RECENT) : [];
    } catch {
      return [];
    }
  }

  let lastTyped = "";

  function remember(query) {
    const q = query.trim();
    if (!q) return;
    const list = readRecent().filter((s) => s.toLowerCase() !== q.toLowerCase());
    list.unshift(q);
    try {
      localStorage.setItem(RECENT_KEY, JSON.stringify(list.slice(0, MAX_RECENT)));
    } catch {
      /* storage unavailable */
    }
  }

  function clearRecent() {
    try {
      localStorage.removeItem(RECENT_KEY);
    } catch {
      /* storage unavailable */
    }
    state.recentIndex = 0;
    renderAll();
  }

  // ---- Search index ---------------------------------------------------

  const fold = (s) => String(s || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

  function score(text, q) {
    const hay = fold(text);
    if (!q) return 0;
    if (hay === q) return 100;
    if (hay.startsWith(q)) return 80;
    if (hay.split(/[\s:\-_/]+/).some((w) => w.startsWith(q))) return 60;
    if (hay.includes(q)) return 40;
    return 0;
  }

  function libraryPool() {
    // Reuse the library filters (duplicates, hidden, playable) without the text search.
    const saved = searchText;
    searchText = "";
    try {
      return searched(games);
    } finally {
      searchText = saved;
    }
  }

  function collectionList() {
    return [...document.querySelectorAll('#sections button[data-section^="collection:"]')].map((b) => ({
      id: b.dataset.section.slice("collection:".length),
      name: b.textContent.replace(/^📌\s*/, "").replace(/\s*\(\d+\)\s*$/, "").trim(),
      count: (b.textContent.match(/\((\d+)\)\s*$/) || [])[1] || "",
    }));
  }

  function storeList() {
    const list = storeStatuses.length ? storeStatuses : DEMO_STORES;
    return list.map((s) => ({ id: s.id, label: s.label || STORE_LABELS[s.id] || s.id, games: s.games || 0 }));
  }

  function settingsList() {
    const out = [];
    document.querySelectorAll("#settings-nav button[data-cat]").forEach((b) => {
      if (b.hidden) return;
      out.push({ kind: "category", cat: b.dataset.cat, label: b.textContent.trim(), group: tr("settings") });
    });
    document.querySelectorAll("#settings .setting-row").forEach((row) => {
      const page = row.closest(".settings-page");
      if (page && page.dataset.unsupported === "1") return;
      const label = row.querySelector("label");
      const control = row.querySelector("input, select, button");
      if (!label || !control) return;
      const clone = label.cloneNode(true);
      clone.querySelectorAll("select, input, button").forEach((n) => n.remove());
      const text = clone.textContent.replace(/\s+/g, " ").trim();
      if (!text) return;
      const cat = page ? page.dataset.page : "general";
      const catBtn = document.querySelector(`#settings-nav button[data-cat="${cat}"]`);
      out.push({ kind: "row", cat, control, label: text, group: catBtn ? catBtn.textContent.trim() : tr("settings") });
    });
    // Guide destinations that behave like settings pages.
    for (const [id, key] of [["guide-stores", "stores"], ["guide-downloads", "downloads"], ["guide-tools", "hub"], ["guide-cloud", "cloud"], ["guide-free", "free"]]) {
      const btn = document.getElementById(id);
      if (btn && !btn.hidden) out.push({ kind: "guide", guide: id, label: (btn.getAttribute("title") || btn.textContent).trim(), group: tr("pages"), key });
    }
    return out;
  }

  function computeResults() {
    const q = fold(state.query.trim());
    const results = [];
    const pool = libraryPool();
    let gameMatches;
    if (q) {
      gameMatches = pool
        .map((g) => ({ g, s: Math.max(score(g.title, q), score(g.developer, q) - 20, score(STORE_LABELS[g.store] || g.store, q) - 30) }))
        .filter((m) => m.s > 0)
        .sort((a, b) => b.s - a.s || a.g.title.localeCompare(b.g.title))
        .map((m) => m.g);
    } else {
      gameMatches = [...pool].sort((a, b) => a.title.localeCompare(b.title));
    }
    for (const g of gameMatches.slice(0, q ? MAX_GAMES : 40)) {
      results.push({ type: "game", id: g.id, title: g.title, game: g, meta: STORE_LABELS[g.store] || g.store });
    }
    const cols = collectionList()
      .map((c) => ({ c, s: q ? score(c.name, q) : 1 }))
      .filter((m) => m.s > 0)
      .sort((a, b) => b.s - a.s);
    for (const { c } of cols.slice(0, q ? 5 : 6)) {
      results.push({ type: "collection", id: c.id, title: c.name, meta: c.count ? tr("games_count", { n: c.count }) : "" });
    }
    const stores = storeList()
      .map((s) => ({ s, v: q ? score(s.label, q) : 1 }))
      .filter((m) => m.v > 0)
      .sort((a, b) => b.v - a.v);
    for (const { s } of stores.slice(0, q ? 4 : 6)) {
      results.push({ type: "store", id: s.id, title: s.label, meta: tr("games_count", { n: s.games }) });
    }
    if (q) {
      const sets = settingsList()
        .map((s) => ({ s, v: Math.max(score(s.label, q), score(s.group, q) - 25) }))
        .filter((m) => m.v > 0)
        .sort((a, b) => b.v - a.v);
      for (const { s } of sets.slice(0, 6)) {
        results.push({ type: "setting", title: s.label, meta: s.group, setting: s });
      }
    }
    return results;
  }

  // ---- DOM ------------------------------------------------------------

  let root = null;

  function build() {
    if (root) return root;
    root = document.createElement("div");
    root.id = "quick-search";
    root.className = "qs-overlay";
    root.hidden = true;
    root.setAttribute("role", "dialog");
    root.setAttribute("aria-modal", "true");
    root.innerHTML = `
      <div class="qs-shell">
        <div class="qs-head">
          <span class="qs-title"></span>
          <div class="qs-query" aria-live="polite"><span class="qs-query-text"></span><span class="qs-caret" aria-hidden="true"></span></div>
          <button type="button" class="btn-ghost qs-close"></button>
        </div>
        <div class="qs-recent" hidden><span class="qs-recent-label"></span><div class="qs-recent-list"></div><button type="button" class="btn-ghost qs-recent-clear"></button></div>
        <div class="qs-letters" role="listbox"></div>
        <div class="qs-body">
          <div class="qs-keyboard"></div>
          <div class="qs-results" role="listbox"></div>
        </div>
        <div class="qs-hints"></div>
      </div>`;
    document.body.appendChild(root);
    root.addEventListener("click", (e) => {
      if (e.target === root) close();
    });
    root.querySelector(".qs-close").addEventListener("click", () => close());
    root.querySelector(".qs-recent-clear").addEventListener("click", clearRecent);
    if (typeof OVERLAY_IDS !== "undefined" && !OVERLAY_IDS.includes("quick-search")) OVERLAY_IDS.unshift("quick-search");
    return root;
  }

  function keyRows() {
    return state.symbols ? OSK_SYMBOLS : OSK_ALPHA;
  }

  function renderKeyboard() {
    const box = root.querySelector(".qs-keyboard");
    const rows = keyRows();
    state.keyRow = Math.max(0, Math.min(state.keyRow, rows.length - 1));
    state.keyCol = Math.max(0, Math.min(state.keyCol, rows[state.keyRow].length - 1));
    box.innerHTML = rows
      .map((row, r) => `<div class="osk-row">${row
        .map((key, c) => {
          const active = state.zone === "keys" && r === state.keyRow && c === state.keyCol;
          const cls = ["osk-key", "qs-key", key === "Space" ? "space" : key.length > 2 ? "wide" : "", active ? "active" : ""].filter(Boolean).join(" ");
          return `<button type="button" class="${cls}" data-r="${r}" data-c="${c}" tabindex="-1">${esc(key)}</button>`;
        })
        .join("")}</div>`)
      .join("");
    box.querySelectorAll(".qs-key").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.zone = "keys";
        state.keyRow = Number(btn.dataset.r);
        state.keyCol = Number(btn.dataset.c);
        pressKey(keyRows()[state.keyRow][state.keyCol]);
      });
    });
  }

  function typeLabel(type) {
    return tr("type_" + type);
  }

  function renderResults() {
    const box = root.querySelector(".qs-results");
    state.results = computeResults();
    if (state.resultIndex >= state.results.length) state.resultIndex = Math.max(0, state.results.length - 1);
    if (!state.results.length) {
      box.innerHTML = `<p class="qs-empty">${esc(tr("no_results"))}</p>`;
      return;
    }
    let html = "";
    let lastType = null;
    state.results.forEach((r, i) => {
      if (r.type !== lastType) {
        html += `<div class="qs-group">${esc(typeLabel(r.type))}</div>`;
        lastType = r.type;
      }
      const focused = state.zone === "results" && i === state.resultIndex;
      const art = r.type === "game" ? gameArt(r.game, "card") : "";
      const icon = r.type === "game"
        ? (art ? `<img src="${esc(art)}" alt="" loading="lazy">` : `<span class="qs-icon">🎮</span>`)
        : `<span class="qs-icon">${r.type === "collection" ? "📚" : r.type === "store" ? "🏬" : "⚙️"}</span>`;
      html += `<button type="button" class="qs-result${focused ? " focused" : ""}" role="option" aria-selected="${focused}" data-i="${i}" tabindex="-1">
        <span class="qs-thumb">${icon}</span>
        <span class="qs-text"><span class="qs-result-title">${esc(r.title)}</span><span class="qs-result-meta">${esc(r.meta || "")}</span></span>
      </button>`;
    });
    box.innerHTML = html;
    box.querySelectorAll(".qs-result").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.resultIndex = Number(btn.dataset.i);
        activateResult();
      });
    });
    const focused = box.querySelector(".qs-result.focused");
    if (focused && window.OmniPlayMotion) window.OmniPlayMotion.smoothReveal(focused);
    else if (focused) focused.scrollIntoView({ block: "nearest" });
  }

  function renderLetters() {
    const box = root.querySelector(".qs-letters");
    box.innerHTML = LETTERS.map((l, i) => `<button type="button" class="qs-letter${state.zone === "letters" && i === state.letterIndex ? " active" : ""}" data-i="${i}" tabindex="-1" aria-label="${esc(tr("jump_to", { letter: l }))}">${l}</button>`).join("");
    box.querySelectorAll(".qs-letter").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.letterIndex = Number(btn.dataset.i);
        jumpToLetter(LETTERS[state.letterIndex]);
      });
    });
  }

  function renderRecent() {
    const wrap = root.querySelector(".qs-recent");
    const list = readRecent();
    const show = !state.query && list.length > 0;
    wrap.hidden = !show;
    if (!show) return;
    if (state.recentIndex >= list.length) state.recentIndex = list.length - 1;
    root.querySelector(".qs-recent-label").textContent = tr("recent");
    root.querySelector(".qs-recent-clear").textContent = tr("clear_recent");
    root.querySelector(".qs-recent-list").innerHTML = list
      .map((q, i) => `<button type="button" class="qs-recent-item${state.zone === "recent" && i === state.recentIndex ? " active" : ""}" data-i="${i}" tabindex="-1">${esc(q)}</button>`)
      .join("");
    wrap.querySelectorAll(".qs-recent-item").forEach((btn) => {
      btn.addEventListener("click", () => {
        state.query = list[Number(btn.dataset.i)];
        state.resultIndex = 0;
        state.zone = "results";
        renderAll();
      });
    });
  }

  function renderHints() {
    root.querySelector(".qs-title").textContent = tr("title");
    root.querySelector(".qs-close").textContent = tr("close");
    root.setAttribute("aria-label", tr("title"));
    const q = root.querySelector(".qs-query-text");
    q.textContent = state.query || tr("placeholder");
    q.classList.toggle("placeholder", !state.query);
    root.querySelector(".qs-hints").innerHTML = [
      ["A", tr("hint_select")],
      ["B", tr("hint_close")],
      ["X", tr("hint_backspace")],
      ["Y", tr("hint_space")],
      ["LB/RB", tr("hint_zone")],
      ["LT/RT", tr("hint_letter")],
    ].map(([k, v]) => `<span><kbd>${esc(k)}</kbd> ${esc(v)}</span>`).join("");
  }

  function renderAll() {
    if (!root) return;
    renderHints();
    renderRecent();
    renderLetters();
    renderKeyboard();
    renderResults();
  }

  // ---- Actions --------------------------------------------------------

  function pressKey(key) {
    if (key === "⌫") { state.query = state.query.slice(0, -1); lastTyped = state.query; }
    else if (key === "Clear") { state.query = ""; lastTyped = ""; }
    else if (key === "Space") state.query += " ";
    else if (key === "123" || key === "ABC") state.symbols = !state.symbols;
    else if (key === "Search") {
      if (state.results.length) {
        state.zone = "results";
      }
      renderAll();
      return;
    } else state.query += key.toLowerCase();
    state.resultIndex = 0;
    renderAll();
  }

  function jumpToLetter(letter) {
    // Letter jump browses the whole library alphabetically.
    if (state.query) state.query = "";
    state.results = computeResults();
    const idx = state.results.findIndex((r) => {
      if (r.type !== "game") return false;
      const first = fold(r.title).trim().charAt(0).toUpperCase();
      return letter === "#" ? !/[A-Z]/.test(first) : first === letter;
    });
    if (idx >= 0) state.resultIndex = idx;
    state.zone = "results";
    renderAll();
  }

  function stepLetter(dir) {
    state.letterIndex = (state.letterIndex + dir + LETTERS.length) % LETTERS.length;
    jumpToLetter(LETTERS[state.letterIndex]);
  }

  function focusGame(id) {
    closeAllPanels();
    if (searchText) {
      searchText = "";
      const s = document.getElementById("search");
      if (s) s.value = "";
    }
    section = "all";
    filter = "all";
    focusRow = 0;
    render();
    const list = visibleGames();
    const idx = list.findIndex((g) => g.id === id);
    focusIndex = idx >= 0 ? idx : 0;
    updateRailActive("guide-library");
    render();
    const item = list[idx];
    if (item && typeof openGameDetail === "function") openGameDetail(item);
  }

  function activateResult() {
    const r = state.results[state.resultIndex];
    if (!r) return;
    remember(state.query || (r.type === "game" ? "" : r.title));
    playUiSound("select");
    close({ restore: false });
    if (r.type === "game") {
      focusGame(r.id);
    } else if (r.type === "collection") {
      closeAllPanels();
      section = `collection:${r.id}`;
      focusRow = 0;
      focusIndex = 0;
      render();
    } else if (r.type === "store") {
      closeAllPanels();
      section = "all";
      filter = r.id;
      focusRow = 0;
      focusIndex = 0;
      updateRailActive("guide-library");
      render();
    } else if (r.type === "setting") {
      const s = r.setting;
      if (s.kind === "guide") {
        document.getElementById(s.guide)?.click();
        return;
      }
      openSettings();
      const cat = document.querySelector(`#settings-nav button[data-cat="${s.cat}"]`);
      if (cat && !cat.hidden) cat.click();
      requestAnimationFrame(() => {
        const target = s.kind === "row" && s.control && s.control.isConnected ? s.control : cat;
        if (target) {
          target.focus();
          if (window.OmniPlayMotion) window.OmniPlayMotion.smoothReveal(target);
        }
      });
    }
  }

  function open() {
    if (state.open) return;
    const osk = document.getElementById("osk-modal");
    if (osk && !osk.hidden) closeOsk(false);
    build();
    state.open = true;
    state.returnFocus = document.activeElement;
    state.query = "";
    state.zone = "keys";
    state.keyRow = 0;
    state.keyCol = 0;
    state.resultIndex = 0;
    state.recentIndex = 0;
    root.hidden = false;
    renderAll();
    playUiSound("select");
  }

  function close({ restore = true } = {}) {
    if (!state.open) return;
    state.open = false;
    remember(state.query.trim() ? state.query : lastTyped);
    lastTyped = "";
    root.hidden = true;
    if (restore && state.returnFocus && state.returnFocus.focus && state.returnFocus !== document.body) {
      try { state.returnFocus.focus(); } catch { /* ignore */ }
    }
  }

  function toggle() {
    if (state.open) close();
    else open();
  }

  // ---- Navigation -----------------------------------------------------

  const ZONES_WITH_RECENT = () => !state.query && readRecent().length > 0;

  function cycleZone(dir) {
    const zones = ["letters", "keys", "results"];
    if (ZONES_WITH_RECENT()) zones.unshift("recent");
    let i = zones.indexOf(state.zone);
    if (i < 0) i = 0;
    state.zone = zones[(i + dir + zones.length) % zones.length];
    if (state.zone === "results" && !state.results.length) state.zone = "keys";
    renderAll();
  }

  function nav(dx, dy) {
    if (state.zone === "keys") {
      const rows = keyRows();
      if (dx > 0 && state.keyCol === rows[state.keyRow].length - 1 && state.results.length) {
        state.zone = "results";
      } else if (dy < 0 && state.keyRow === 0) {
        state.zone = "letters";
      } else {
        if (dy !== 0) {
          state.keyRow = (state.keyRow + dy + rows.length) % rows.length;
          state.keyCol = Math.min(state.keyCol, rows[state.keyRow].length - 1);
        }
        if (dx !== 0) {
          const cols = rows[state.keyRow].length;
          state.keyCol = (state.keyCol + dx + cols) % cols;
        }
      }
    } else if (state.zone === "results") {
      if (dx < 0) state.zone = "keys";
      else if (dy !== 0 && state.results.length) {
        state.resultIndex = Math.max(0, Math.min(state.results.length - 1, state.resultIndex + dy));
      }
    } else if (state.zone === "letters") {
      if (dx !== 0) state.letterIndex = (state.letterIndex + dx + LETTERS.length) % LETTERS.length;
      if (dy > 0) state.zone = "keys";
      if (dy < 0 && ZONES_WITH_RECENT()) state.zone = "recent";
    } else if (state.zone === "recent") {
      const list = readRecent();
      if (dx !== 0 && list.length) state.recentIndex = Math.max(0, Math.min(list.length - 1, state.recentIndex + dx));
      if (dy > 0) state.zone = "letters";
    }
    playUiSound("move");
    renderAll();
  }

  function accept() {
    playUiSound("select");
    if (state.zone === "keys") pressKey(keyRows()[state.keyRow][state.keyCol]);
    else if (state.zone === "results") activateResult();
    else if (state.zone === "letters") jumpToLetter(LETTERS[state.letterIndex]);
    else if (state.zone === "recent") {
      const list = readRecent();
      if (list[state.recentIndex]) {
        state.query = list[state.recentIndex];
        state.resultIndex = 0;
        state.zone = "results";
        renderAll();
      }
    }
  }

  function backspace() {
    state.query = state.query.slice(0, -1);
    lastTyped = state.query;
    state.resultIndex = 0;
    renderAll();
  }

  // ---- Controller -----------------------------------------------------

  function otherOverlayOpen() {
    const ids = ["osk-modal", "launch-log-modal", "shot-lightbox", "switcher-overlay", "quit-dialog", "firstrun", "collections-overlay", "profiles-overlay"];
    return ids.some((id) => {
      const el = document.getElementById(id);
      return el && !el.hidden;
    });
  }

  window.OmniPlayGamepadHook = (pad, edge) => {
    if (!state.open) {
      // Right stick click (R3) opens quick search, unless another dialog owns input.
      if (edge(11) && !otherOverlayOpen()) {
        open();
        return true;
      }
      edge(11);
      return false;
    }
    if (edge(11)) { close(); return true; }
    if (edge(12)) nav(0, -1);
    if (edge(13)) nav(0, 1);
    if (edge(14)) nav(-1, 0);
    if (edge(15)) nav(1, 0);
    if (edge(0)) accept();
    if (edge(1)) { playUiSound("back"); close(); }
    if (edge(2)) backspace();
    if (edge(3)) { state.query += " "; state.resultIndex = 0; renderAll(); }
    if (edge(4)) cycleZone(-1);
    if (edge(5)) cycleZone(1);
    if (edge(6)) stepLetter(-1);
    if (edge(7)) stepLetter(1);
    if (edge(9)) {
      if (state.results.length) {
        state.resultIndex = 0;
        activateResult();
      }
    }
    const now = performance.now();
    if (now - state.stickAt > 180) {
      const dz = settings.deadzone || 0.5;
      const ax = pad.axes[0] || 0;
      const ay = pad.axes[1] || 0;
      if (Math.abs(ax) > dz) { nav(ax > 0 ? 1 : -1, 0); state.stickAt = now; }
      else if (Math.abs(ay) > dz) { nav(0, ay > 0 ? 1 : -1); state.stickAt = now; }
    }
    return true;
  };

  // ---- Keyboard and mouse ---------------------------------------------

  document.addEventListener("keydown", (e) => {
    const k = e.key.toLowerCase();
    if ((e.ctrlKey || e.metaKey) && (k === "k" || k === "f")) {
      e.preventDefault();
      e.stopPropagation();
      toggle();
      return;
    }
    if (!state.open) return;
    e.stopPropagation();
    if (e.key === "Escape") { e.preventDefault(); close(); }
    else if (e.key === "ArrowDown") { e.preventDefault(); nav(0, 1); }
    else if (e.key === "ArrowUp") { e.preventDefault(); nav(0, -1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); nav(-1, 0); }
    else if (e.key === "ArrowRight") { e.preventDefault(); nav(1, 0); }
    else if (e.key === "Enter") { e.preventDefault(); accept(); }
    else if (e.key === "Backspace") { e.preventDefault(); backspace(); }
    else if (e.key === "Tab") { e.preventDefault(); cycleZone(e.shiftKey ? -1 : 1); }
    else if (e.key === "PageDown") { e.preventDefault(); stepLetter(1); }
    else if (e.key === "PageUp") { e.preventDefault(); stepLetter(-1); }
    else if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      e.preventDefault();
      state.query += e.key;
      lastTyped = state.query;
      state.resultIndex = 0;
      renderAll();
    }
  }, true);

  // Header search button and a dedicated touch/mouse button.
  function addHeaderButton() {
    // Reuse the header keyboard button: it opens quick search, which embeds
    // the same on-screen keyboard and adds collections, stores and settings.
    const btn = document.getElementById("search-osk-btn");
    if (!btn || btn.dataset.quickSearch) return;
    btn.dataset.quickSearch = "1";
    btn.addEventListener("click", (e) => {
      e.preventDefault();
      e.stopImmediatePropagation();
      open();
    }, true);
    const sync = () => {
      btn.title = tr("open_hint");
      btn.setAttribute("aria-label", tr("open_hint"));
    };
    sync();
    const baseApplyI18n = applyI18n;
    applyI18n = function (...args) {
      const r = baseApplyI18n.apply(this, args);
      sync();
      if (state.open) renderAll();
      return r;
    };
    // Footer hint for controllers.
    const glyphs = document.querySelector("footer .foot-glyphs");
    if (glyphs && !document.getElementById("qs-foot-hint")) {
      const span = document.createElement("span");
      span.id = "qs-foot-hint";
      span.innerHTML = `<kbd>R3</kbd> <em></em>`;
      glyphs.appendChild(span);
      const syncFoot = () => { span.querySelector("em").textContent = tr("title"); };
      syncFoot();
      const prev = applyI18n;
      applyI18n = function (...args) {
        const r = prev.apply(this, args);
        syncFoot();
        return r;
      };
    }
  }

  const baseBack = back;
  back = function (...args) {
    if (state.open) {
      close();
      return;
    }
    return baseBack.apply(this, args);
  };

  addHeaderButton();

  window.OmniPlayQuickSearch = {
    open,
    close,
    toggle,
    isOpen: () => state.open,
    state,
  };
})();
