// OmniPlay custom smart collections.
//
// Loaded after app.js. Users create rule-based collections (store,
// platform, tags, installed state, playtime, recently played,
// favorites), pin them to the Home screen and reorder them. Collections
// are stored per profile by the backend (user_collections.json); in a
// plain browser (demo mode) they fall back to localStorage.
(() => {
  const DEMO_KEY = "omniplay-collections-demo";
  const MAX_NAME = 40;
  const STORE_ORDER = ["steam", "epic", "gog", "amazon", "itch", "ea", "ubisoft", "xbox", "battlenet", "manual", "emulation"];
  const PLATFORM_LABELS = {
    pc: "PC",
    nes: "NES", snes: "SNES", n64: "Nintendo 64", gb: "Game Boy", gbc: "Game Boy Color",
    gba: "Game Boy Advance", nds: "Nintendo DS", genesis: "Mega Drive / Genesis", psx: "PlayStation",
    ps2: "PlayStation 2", psp: "PSP", gamecube: "GameCube", wii: "Wii", switch: "Switch",
    arcade: "Arcade", emulation: "Emulation",
  };

  const state = {
    collections: [],
    readOnly: false,
    profileId: "default",
    overlay: null,
    view: "list", // list | editor | confirm
    draft: null,
    editingId: null,
    confirmId: null,
    error: "",
    loading: null,
  };

  const esc = (s) => escapeHtml(s);

  function tr(key, vars = {}) {
    return t("col_" + key).replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  }
  const tx = (key, vars) => esc(tr(key, vars));

  function plural(n, one, many) {
    let singular = n === 1;
    if ((settings?.language || "en") === "fr") singular = n === 0 || n === 1;
    return tr(singular ? one : many, { n });
  }

  function storeLabel(id) {
    if (id === "manual" || id === "emulation") return tr(id);
    return STORE_LABELS[id] || id;
  }

  function platformLabel(id, fallback) {
    if (id === "pc" || id === "arcade" || id === "emulation") return tr(id);
    return PLATFORM_LABELS[id] || fallback;
  }

  // Translate known backend error messages for display.
  function errorText(e) {
    const msg = String(e && e.message ? e.message : e);
    let m;
    if ((m = /^Collection name must be 1 to (\d+) characters\.$/.exec(msg))) return tr("err_name", { max: m[1] });
    if ((m = /^A collection named "([\s\S]*)" already exists\.$/.exec(msg))) return tr("err_dup", { name: m[1] });
    if ((m = /^At most (\d+) collections are supported per profile\.$/.exec(msg))) return tr("err_limit", { max: m[1] });
    if ((m = /^Could not save collections: ([\s\S]*)$/.exec(msg))) return tr("err_save", { error: m[1] });
    if (msg === "Unknown collection.") return tr("err_unknown");
    if (msg === "Settings are blocked by parental controls on this profile.") return tr("err_blocked");
    return msg;
  }

  function playData() {
    return {
      favorites: [...favorites],
      recent: [...recent],
      played: Object.keys(localPlay || {}),
    };
  }

  // ---- Demo (browser) storage and evaluation ------------------------

  function demoLoad() {
    try { return JSON.parse(localStorage.getItem(DEMO_KEY) || "[]"); } catch { return []; }
  }
  function demoSave(list) {
    localStorage.setItem(DEMO_KEY, JSON.stringify(list));
  }

  function platformOf(g) {
    if (g.store === "emulation") return String((g.categories && g.categories[0]) || "emulation").trim().toLowerCase();
    return "pc";
  }

  function demoMatches(rules, g, now) {
    const r = rules || {};
    const checks = [];
    const has = (list, v) => (list || []).some((x) => String(x).toLowerCase() === String(v).toLowerCase());
    if ((r.stores || []).length) checks.push(has(r.stores, g.store));
    if ((r.platforms || []).length) checks.push(has(r.platforms, platformOf(g)));
    if ((r.tags || []).length) {
      checks.push(r.tags.some((t) => has(g.genres, t) || has(g.categories, t)));
    }
    if (r.installed === "installed") checks.push(!!g.installed);
    if (r.installed === "not-installed") checks.push(!g.installed);
    if (r.favorites_only) checks.push(favorites.has(g.id) || !!g.favorite);
    const played = (g.playtime_minutes || 0) > 0 || !!g.last_played || !!localPlay[g.id] || recent.includes(g.id);
    if (r.unplayed_only) checks.push(!played);
    const minutes = g.playtime_minutes || 0;
    if (r.min_playtime_minutes != null) checks.push(minutes >= r.min_playtime_minutes);
    if (r.max_playtime_minutes != null) checks.push(minutes <= r.max_playtime_minutes);
    if (r.played_within_days) {
      if (g.last_played) checks.push(now - g.last_played <= r.played_within_days * 86400);
      else checks.push(recent.includes(g.id));
    }
    if (!checks.length) return true;
    return r.mode === "any" ? checks.some(Boolean) : checks.every(Boolean);
  }

  function demoMembers(c) {
    const now = Math.floor(Date.now() / 1000);
    const list = games.filter((g) => demoMatches(c.rules, g, now));
    const byTitle = (a, b) => a.title.localeCompare(b.title);
    const sort = (c.rules && c.rules.sort) || "title";
    if (sort === "playtime") list.sort((a, b) => (b.playtime_minutes || 0) - (a.playtime_minutes || 0) || byTitle(a, b));
    else if (sort === "recent") {
      const rank = (g) => g.last_played || (recent.includes(g.id) ? 1e12 - recent.indexOf(g.id) : 0);
      list.sort((a, b) => rank(b) - rank(a) || byTitle(a, b));
    } else list.sort(byTitle);
    return list.map((g) => g.id);
  }

  function demoSnapshot() {
    const list = demoLoad();
    return {
      profile_id: "demo",
      read_only: false,
      collections: list.map((c) => ({ ...c, game_ids: demoMembers(c) })),
    };
  }

  function demoMutate(fn) {
    const list = demoLoad();
    const err = fn(list);
    if (err) throw new Error(err);
    demoSave(list);
    return demoSnapshot();
  }

  function cleanName(name) {
    const n = String(name || "").trim().replace(/\s+/g, " ");
    if (!n || n.length > MAX_NAME) throw new Error(`Collection name must be 1 to ${MAX_NAME} characters.`);
    return n;
  }

  // ---- Backend access ------------------------------------------------

  async function call(cmd, args = {}) {
    const data = playData();
    if (invoke) return invoke(cmd, { ...args, ...data });
    // Demo fallback mirrors the backend rules.
    if (cmd === "collections_list") return demoSnapshot();
    return demoMutate((list) => {
      const dup = (name, except) => list.some((c) => c.name.toLowerCase() === name.toLowerCase() && c.id !== except);
      if (cmd === "collections_create") {
        const name = cleanName(args.name);
        if (dup(name)) return `A collection named "${name}" already exists.`;
        list.push({ id: `col-${Date.now().toString(16)}`, name, pinned: !!args.pinned, rules: args.rules });
      } else if (cmd === "collections_update") {
        const c = list.find((x) => x.id === args.id);
        if (!c) return "Unknown collection.";
        if (args.name != null) {
          const name = cleanName(args.name);
          if (dup(name, c.id)) return `A collection named "${name}" already exists.`;
          c.name = name;
        }
        if (args.rules) c.rules = args.rules;
        if (args.pinned != null) c.pinned = args.pinned;
      } else if (cmd === "collections_delete") {
        const i = list.findIndex((x) => x.id === args.id);
        if (i < 0) return "Unknown collection.";
        list.splice(i, 1);
      } else if (cmd === "collections_move") {
        const i = list.findIndex((x) => x.id === args.id);
        if (i < 0) return "Unknown collection.";
        const j = Math.max(0, Math.min(list.length - 1, i + args.delta));
        const [item] = list.splice(i, 1);
        list.splice(j, 0, item);
      }
      return null;
    });
  }

  function applySnapshot(snap) {
    state.collections = (snap && snap.collections) || [];
    state.readOnly = !!(snap && snap.read_only);
    state.profileId = (snap && snap.profile_id) || "default";
  }

  async function refreshCollections(rerender = true) {
    try {
      applySnapshot(await call("collections_list"));
    } catch {
      /* keep the previous list */
    }
    if (rerender && !overlayOpen()) render();
    else if (rerender) render();
  }

  // ---- Home shelves --------------------------------------------------

  const baseHomeRows = homeRows;
  homeRows = function () {
    const rows = baseHomeRows();
    const pinned = state.collections.filter((c) => c.pinned);
    if (!pinned.length) return rows;
    const pool = searched(games);
    const byId = new Map(pool.map((g) => [g.id, g]));
    const shelves = [];
    for (const c of pinned) {
      const items = (c.game_ids || []).map((id) => byId.get(id)).filter(Boolean);
      if (items.length) shelves.push({ id: `collection:${c.id}`, title: c.name, items, collection: true });
    }
    if (!shelves.length) return rows;
    // Place pinned collections after "Continue playing" (or first).
    const at = rows.length && rows[0].id === "continue" ? 1 : 0;
    rows.splice(at, 0, ...shelves);
    return rows;
  };

  const baseRenderSections = renderSections;
  renderSections = function () {
    baseRenderSections();
    const nav = document.getElementById("sections");
    if (!nav || document.getElementById("collections-open")) return;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.id = "collections-open";
    btn.className = "collections-open-btn";
    btn.textContent = state.collections.length ? tr("button_count", { n: state.collections.length }) : tr("button");
    btn.title = tr("button_title");
    btn.addEventListener("click", () => {
      playUiSound("select");
      openCollections();
    });
    nav.appendChild(btn);
  };

  if (typeof loadLibrary === "function") {
    const baseLoadLibrary = loadLibrary;
    loadLibrary = async function (...args) {
      const result = await baseLoadLibrary.apply(this, args);
      await refreshCollections();
      return result;
    };
  }

  // Favorite toggles change collection membership.
  const baseToggleFavorite = typeof toggleFavorite === "function" ? toggleFavorite : null;
  if (baseToggleFavorite) {
    toggleFavorite = function (...args) {
      const r = baseToggleFavorite.apply(this, args);
      refreshCollections();
      return r;
    };
  }

  // ---- Overlay -------------------------------------------------------

  function overlay() {
    if (state.overlay) return state.overlay;
    const el = document.createElement("div");
    el.id = "collections-overlay";
    el.className = "collections-overlay";
    el.hidden = true;
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-modal", "true");
    el.setAttribute("aria-label", tr("title"));
    // Keep the controller/keyboard focused control visible while scrolling.
    el.addEventListener("focusin", (e) => {
      if (e.target && e.target.scrollIntoView) e.target.scrollIntoView({ block: "nearest", inline: "nearest" });
    });
    document.body.appendChild(el);
    state.overlay = el;
    return el;
  }

  function overlayOpen() {
    return !!(state.overlay && !state.overlay.hidden);
  }

  function focusIn(selector) {
    requestAnimationFrame(() => {
      const el = state.overlay && (selector ? state.overlay.querySelector(selector) : null);
      const target = el || (state.overlay && [...state.overlay.querySelectorAll("button, input, select")].find((x) => !x.disabled && x.offsetParent !== null));
      if (target) target.focus();
    });
  }

  function show(html, focusSelector) {
    const el = overlay();
    el.setAttribute("aria-label", tr("title"));
    el.innerHTML = `<div class="collections-card">${html}</div>`;
    el.hidden = false;
    bindOverlay(el);
    focusIn(focusSelector);
  }

  function closeCollections() {
    if (state.overlay) state.overlay.hidden = true;
    state.view = "list";
    state.draft = null;
    render();
  }

  async function openCollections() {
    state.view = "list";
    state.error = "";
    await refreshCollections(false);
    renderList();
  }

  function backInOverlay() {
    if (state.view === "editor" || state.view === "confirm") {
      state.view = "list";
      state.error = "";
      renderList();
    } else {
      closeCollections();
    }
  }

  function errorHtml() {
    return state.error ? `<p class="collections-error" role="alert">${esc(state.error)}</p>` : "";
  }

  function describeRules(rules) {
    const r = rules || {};
    const parts = [];
    if ((r.stores || []).length) parts.push(r.stores.map(storeLabel).join(" / "));
    if ((r.platforms || []).length) parts.push(r.platforms.map((p) => platformLabel(p, p)).join(" / "));
    if ((r.tags || []).length) parts.push(tr("tags") + ((settings?.language || "en") === "fr" ? "\u00a0: " : ": ") + r.tags.join(", "));
    if (r.installed === "installed") parts.push(tr("installed"));
    if (r.installed === "not-installed") parts.push(tr("not_installed"));
    if (r.favorites_only) parts.push(tr("favorites"));
    if (r.unplayed_only) parts.push(tr("unplayed"));
    if (r.min_playtime_minutes != null) parts.push(tr("min_played", { time: fmtMinutes(r.min_playtime_minutes) }));
    if (r.max_playtime_minutes != null) parts.push(tr("max_played", { time: fmtMinutes(r.max_playtime_minutes) }));
    if (r.played_within_days) parts.push(r.played_within_days === 1 ? tr("recent_one") : tr("recent", { n: r.played_within_days }));
    if (!parts.length) return tr("all_games");
    return parts.join(r.mode === "any" ? " · " + tr("or") + " · " : " · ");
  }

  function fmtMinutes(m) {
    if (m < 60) return tr("minutes", { n: m });
    const h = m / 60;
    return tr("hours", { n: Number.isInteger(h) ? String(h) : h.toLocaleString(settings?.language || "en", { minimumFractionDigits: 1, maximumFractionDigits: 1 }) });
  }

  function renderList(focusSelector) {
    state.view = "list";
    const ro = state.readOnly;
    const items = state.collections
      .map((c, i) => {
        const count = (c.game_ids || []).length;
        const dis = ro ? "disabled" : "";
        return `<li class="collection-item" data-id="${esc(c.id)}">
          <div class="collection-info">
            <strong>${c.pinned ? ("<span class='collection-pin' aria-label='" + tx("pinned") + "'>📌</span> ") : ""}${esc(c.name)}</strong>
            <span class="collection-rules">${esc(describeRules(c.rules))}</span>
            <span class="collection-count">${esc(plural(count, "game_one", "games"))}</span>
          </div>
          <div class="collection-actions">
            <button type="button" class="btn-ghost" data-act="open" data-id="${esc(c.id)}">${tx("open")}</button>
            <button type="button" class="btn-ghost" data-act="pin" data-id="${esc(c.id)}" aria-pressed="${c.pinned}" ${dis}>${c.pinned ? tx("unpin") : tx("pin")}</button>
            <button type="button" class="btn-ghost" data-act="up" data-id="${esc(c.id)}" aria-label="${tx("up", { name: c.name })}" ${dis || i === 0 ? "disabled" : ""}>▲</button>
            <button type="button" class="btn-ghost" data-act="down" data-id="${esc(c.id)}" aria-label="${tx("down", { name: c.name })}" ${dis || i === state.collections.length - 1 ? "disabled" : ""}>▼</button>
            <button type="button" class="btn-ghost" data-act="edit" data-id="${esc(c.id)}" ${dis}>${tx("edit")}</button>
            <button type="button" class="btn-danger" data-act="delete" data-id="${esc(c.id)}" ${dis}>${tx("delete")}</button>
          </div>
        </li>`;
      })
      .join("");
    show(
      `<div class="collections-head">
        <h2>${tx("title")}</h2>
        <button type="button" class="btn-ghost" data-act="close" aria-label="${tx("close")}">✕</button>
      </div>
      <p class="collections-sub">${tx("subtitle")}</p>
      ${ro ? `<p class="collections-note">${tx("read_only")}</p>` : ""}
      ${errorHtml()}
      ${state.collections.length ? `<ul class="collections-list">${items}</ul>` : `<p class="collections-empty">${tx("empty")}</p>`}
      <div class="collections-footer">
        <button type="button" class="btn-primary" data-act="new" ${ro ? "disabled" : ""}>${tx("new_button")}</button>
        <button type="button" class="btn-ghost" data-act="close">${tx("close")}</button>
      </div>`,
      focusSelector
    );
  }

  function emptyRules() {
    return {
      mode: "all", stores: [], platforms: [], tags: [], installed: "any",
      favorites_only: false, unplayed_only: false,
      min_playtime_minutes: null, max_playtime_minutes: null,
      played_within_days: null, sort: "title",
    };
  }

  function openEditor(id) {
    const c = id ? state.collections.find((x) => x.id === id) : null;
    state.editingId = c ? c.id : null;
    state.draft = c
      ? { name: c.name, pinned: !!c.pinned, rules: { ...emptyRules(), ...JSON.parse(JSON.stringify(c.rules || {})) } }
      : { name: "", pinned: true, rules: emptyRules() };
    state.error = "";
    renderEditor();
  }

  function chip(kind, value, label, selected) {
    return `<button type="button" class="collection-chip${selected ? " selected" : ""}" data-chip="${kind}" data-value="${esc(value)}" aria-pressed="${selected}">${esc(label)}</button>`;
  }

  function knownPlatforms() {
    const set = new Set(["pc"]);
    for (const g of games) if (g.store === "emulation") set.add(platformOf(g));
    for (const p of state.draft.rules.platforms || []) set.add(p);
    return [...set];
  }

  function knownTags() {
    const set = new Map();
    for (const g of games) {
      for (const t of [...(g.genres || []), ...(g.store === "emulation" ? [] : g.categories || [])]) {
        const k = String(t).trim();
        if (k && !set.has(k.toLowerCase())) set.set(k.toLowerCase(), k);
      }
    }
    for (const t of state.draft.rules.tags || []) if (!set.has(t.toLowerCase())) set.set(t.toLowerCase(), t);
    return [...set.entries()].slice(0, 60);
  }

  function previewCount() {
    const d = state.draft;
    const ids = demoMembers({ rules: d.rules });
    const visible = new Set(searched(games).map((g) => g.id));
    return ids.filter((id) => visible.has(id)).length;
  }

  function hoursValue(minutes) {
    return minutes == null ? "" : String(minutes / 60);
  }

  function renderEditor(focusSelector) {
    state.view = "editor";
    const d = state.draft;
    const r = d.rules;
    const stores = STORE_ORDER.filter((s) => games.some((g) => g.store === s) || (r.stores || []).includes(s));
    const tags = knownTags();
    show(
      `<div class="collections-head">
        <h2>${tx(state.editingId ? "edit_title" : "new")}</h2>
        <button type="button" class="btn-ghost" data-act="cancel" aria-label="${tx("back")}">✕</button>
      </div>
      ${errorHtml()}
      <div class="collection-field">
        <label for="collection-name">${tx("name")}</label>
        <div class="collection-name-row">
          <input id="collection-name" type="text" maxlength="${MAX_NAME}" value="${esc(d.name)}" placeholder="${tx("name_ph")}" autocomplete="off">
          <button type="button" class="btn-ghost osk-trigger" data-act="osk" aria-label="${tx("osk_name")}">⌨</button>
        </div>
      </div>
      <div class="collection-field collection-inline">
        <label><input id="collection-pinned" type="checkbox" ${d.pinned ? "checked" : ""}> ${tx("pin_screen")}</label>
      </div>
      <div class="collection-field collection-inline">
        <label for="collection-mode">${tx("match")}</label>
        <select id="collection-mode">
          <option value="all" ${r.mode !== "any" ? "selected" : ""}>${tx("match_all")}</option>
          <option value="any" ${r.mode === "any" ? "selected" : ""}>${tx("match_any")}</option>
        </select>
        <label for="collection-sort">${tx("sort")}</label>
        <select id="collection-sort">
          <option value="title" ${r.sort === "title" || !r.sort ? "selected" : ""}>${tx("sort_title")}</option>
          <option value="recent" ${r.sort === "recent" ? "selected" : ""}>${tx("sort_recent")}</option>
          <option value="playtime" ${r.sort === "playtime" ? "selected" : ""}>${tx("sort_playtime")}</option>
        </select>
      </div>
      <fieldset class="collection-field"><legend>${tx("stores")}</legend><div class="collection-chips">
        ${stores.map((s) => chip("stores", s, storeLabel(s), (r.stores || []).includes(s))).join("") || `<span class="collections-sub">${tx("no_stores")}</span>`}
      </div></fieldset>
      <fieldset class="collection-field"><legend>${tx("platforms")}</legend><div class="collection-chips">
        ${knownPlatforms().map((p) => chip("platforms", p, platformLabel(p, p.toUpperCase()), (r.platforms || []).includes(p))).join("")}
      </div></fieldset>
      <fieldset class="collection-field"><legend>${tx("tags_legend")}</legend><div class="collection-chips">
        ${tags.map(([k, label]) => chip("tags", k, label, (r.tags || []).map((t) => t.toLowerCase()).includes(k))).join("")}
        <span class="collection-tag-add">
          <input id="collection-tag-input" type="text" maxlength="64" placeholder="${tx("add_tag")}" aria-label="${tx("add_tag")}" autocomplete="off">
          <button type="button" class="btn-ghost osk-trigger" data-act="osk-tag" aria-label="${tx("osk_tag")}">⌨</button>
          <button type="button" class="btn-ghost" data-act="add-tag">${tx("add")}</button>
        </span>
      </div></fieldset>
      <div class="collection-field collection-inline">
        <label for="collection-installed">${tx("installed_state")}</label>
        <select id="collection-installed">
          <option value="any" ${r.installed === "any" || !r.installed ? "selected" : ""}>${tx("any")}</option>
          <option value="installed" ${r.installed === "installed" ? "selected" : ""}>${tx("installed")}</option>
          <option value="not-installed" ${r.installed === "not-installed" ? "selected" : ""}>${tx("not_installed")}</option>
        </select>
        <label><input id="collection-favorites" type="checkbox" ${r.favorites_only ? "checked" : ""}> ${tx("favorites_only")}</label>
        <label><input id="collection-unplayed" type="checkbox" ${r.unplayed_only ? "checked" : ""}> ${tx("unplayed_only")}</label>
      </div>
      <div class="collection-field collection-inline">
        <label for="collection-min">${tx("min")}</label>
        <input id="collection-min" type="number" min="0" step="0.5" inputmode="decimal" value="${hoursValue(r.min_playtime_minutes)}">
        <label for="collection-max">${tx("max")}</label>
        <input id="collection-max" type="number" min="0" step="0.5" inputmode="decimal" value="${hoursValue(r.max_playtime_minutes)}">
        <label for="collection-recent">${tx("days")}</label>
        <input id="collection-recent" type="number" min="1" step="1" inputmode="numeric" value="${r.played_within_days || ""}">
      </div>
      <p class="collection-preview" id="collection-preview">${esc(plural(previewCount(), "match_one", "matches"))}</p>
      <div class="collections-footer">
        <button type="button" class="btn-primary" data-act="save">${tx("save")}</button>
        <button type="button" class="btn-ghost" data-act="cancel">${tx("cancel")}</button>
      </div>`,
      focusSelector || "#collection-name"
    );
  }

  function readEditor() {
    const el = state.overlay;
    const d = state.draft;
    if (!el || !d) return;
    const q = (s) => el.querySelector(s);
    if (q("#collection-name")) d.name = q("#collection-name").value;
    if (q("#collection-pinned")) d.pinned = q("#collection-pinned").checked;
    if (q("#collection-mode")) d.rules.mode = q("#collection-mode").value;
    if (q("#collection-sort")) d.rules.sort = q("#collection-sort").value;
    if (q("#collection-installed")) d.rules.installed = q("#collection-installed").value;
    if (q("#collection-favorites")) d.rules.favorites_only = q("#collection-favorites").checked;
    if (q("#collection-unplayed")) d.rules.unplayed_only = q("#collection-unplayed").checked;
    const hours = (s) => {
      const v = q(s) ? q(s).value.trim() : "";
      if (v === "") return null;
      const n = Number(v);
      return Number.isFinite(n) && n >= 0 ? Math.round(n * 60) : null;
    };
    d.rules.min_playtime_minutes = hours("#collection-min");
    d.rules.max_playtime_minutes = hours("#collection-max");
    const days = q("#collection-recent") ? Number(q("#collection-recent").value) : 0;
    d.rules.played_within_days = Number.isFinite(days) && days > 0 ? Math.round(days) : null;
  }

  function updatePreview() {
    readEditor();
    const p = state.overlay && state.overlay.querySelector("#collection-preview");
    if (p) p.textContent = plural(previewCount(), "match_one", "matches");
  }

  async function saveEditor() {
    readEditor();
    const d = state.draft;
    try {
      const snap = state.editingId
        ? await call("collections_update", { id: state.editingId, name: d.name, rules: d.rules, pinned: d.pinned })
        : await call("collections_create", { name: d.name, rules: d.rules, pinned: d.pinned });
      applySnapshot(snap);
      toast(state.editingId ? tr("updated") : tr("created"));
      state.draft = null;
      renderList();
      render();
    } catch (e) {
      state.error = errorText(e);
      renderEditor();
    }
  }

  function renderConfirm(id) {
    const c = state.collections.find((x) => x.id === id);
    if (!c) return renderList();
    state.view = "confirm";
    state.confirmId = id;
    show(
      `<h2>${tx("delete_title")}</h2>
      <p class="collections-sub">${tx("delete_msg", { name: c.name })}</p>
      ${errorHtml()}
      <div class="collections-footer">
        <button type="button" class="btn-danger" data-act="confirm-delete" data-id="${esc(id)}">${tx("delete")}</button>
        <button type="button" class="btn-ghost" data-act="cancel">${tx("cancel")}</button>
      </div>`,
      '[data-act="cancel"]'
    );
  }

  async function mutate(cmd, args, focusSelector) {
    try {
      applySnapshot(await call(cmd, args));
      state.error = "";
    } catch (e) {
      state.error = errorText(e);
    }
    renderList(focusSelector);
    render();
  }

  function openCollection(id) {
    const c = state.collections.find((x) => x.id === id);
    if (!c) return;
    closeCollections();
    closeAllPanels();
    section = `collection:${id}`;
    focusRow = 0;
    focusIndex = 0;
    render();
  }

  // Collection view: a grid of the collection's games, plus collection tabs.
  const baseVisibleGames = visibleGames;
  visibleGames = function () {
    if (typeof section === "string" && section.startsWith("collection:")) {
      const c = state.collections.find((x) => `collection:${x.id}` === section);
      if (!c) return [];
      const pool = searched(games);
      const byId = new Map(pool.map((g) => [g.id, g]));
      return (c.game_ids || []).map((id) => byId.get(id)).filter(Boolean);
    }
    return baseVisibleGames();
  };

  const baseRenderSections2 = renderSections;
  renderSections = function () {
    baseRenderSections2();
    const nav = document.getElementById("sections");
    if (!nav || !state.collections.length) return;
    const anchor = document.getElementById("collections-open");
    for (const c of state.collections) {
      const b = document.createElement("button");
      b.type = "button";
      b.dataset.section = `collection:${c.id}`;
      b.className = section === `collection:${c.id}` ? "active" : "";
      b.textContent = `${c.pinned ? "📌 " : ""}${c.name} (${(c.game_ids || []).length})`;
      b.addEventListener("click", () => {
        playUiSound("move");
        section = `collection:${c.id}`;
        focusRow = 0;
        focusIndex = 0;
        closeAllPanels();
        render();
      });
      if (anchor) nav.insertBefore(b, anchor);
      else nav.appendChild(b);
    }
    if (typeof section === "string" && section.startsWith("collection:") && !state.collections.some((c) => `collection:${c.id}` === section)) {
      section = "recent";
    }
  };

  function bindOverlay(el) {
    el.querySelectorAll("button[data-act]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const act = btn.dataset.act;
        const id = btn.dataset.id;
        playUiSound("select");
        if (act === "close") closeCollections();
        else if (act === "new") openEditor(null);
        else if (act === "edit") openEditor(id);
        else if (act === "open") openCollection(id);
        else if (act === "pin") {
          const c = state.collections.find((x) => x.id === id);
          await mutate("collections_update", { id, pinned: !(c && c.pinned) }, `[data-act="pin"][data-id="${CSS.escape(id)}"]`);
        } else if (act === "up" || act === "down") {
          const delta = act === "up" ? -1 : 1;
          await mutate("collections_move", { id, delta }, `[data-act="${act}"][data-id="${CSS.escape(id)}"]`);
          // Keep focus on the moved item even when it reached an end.
          const again = state.overlay.querySelector(`[data-act="${act}"][data-id="${CSS.escape(id)}"]`);
          if (again && again.disabled) {
            const other = state.overlay.querySelector(`[data-act="open"][data-id="${CSS.escape(id)}"]`);
            if (other) other.focus();
          }
        } else if (act === "delete") renderConfirm(id);
        else if (act === "confirm-delete") {
          state.view = "list";
          await mutate("collections_delete", { id });
        } else if (act === "cancel") {
          state.error = "";
          renderList();
        } else if (act === "save") await saveEditor();
        else if (act === "add-tag") addTag();
        else if (act === "osk") openNameOsk("name");
        else if (act === "osk-tag") openNameOsk("tag");
      });
    });
    el.querySelectorAll("button[data-chip]").forEach((btn) => {
      btn.addEventListener("click", () => {
        readEditor();
        const kind = btn.dataset.chip;
        const value = btn.dataset.value;
        const list = state.draft.rules[kind] || [];
        const i = list.findIndex((v) => String(v).toLowerCase() === value.toLowerCase());
        if (i >= 0) list.splice(i, 1);
        else list.push(value);
        state.draft.rules[kind] = list;
        playUiSound("move");
        renderEditor(`button[data-chip="${kind}"][data-value="${CSS.escape(value)}"]`);
      });
    });
    el.querySelectorAll("input, select").forEach((input) => {
      input.addEventListener("change", updatePreview);
      input.addEventListener("input", updatePreview);
    });
    const tagInput = el.querySelector("#collection-tag-input");
    if (tagInput) {
      tagInput.addEventListener("keydown", (e) => {
        if (e.key === "Enter") {
          e.preventDefault();
          addTag();
        }
      });
    }
  }

  function addTag(value) {
    readEditor();
    const input = state.overlay.querySelector("#collection-tag-input");
    const tag = String(value != null ? value : (input ? input.value : "")).trim().toLowerCase();
    if (tag && !(state.draft.rules.tags || []).includes(tag)) state.draft.rules.tags.push(tag);
    renderEditor("#collection-tag-input");
  }

  // ---- On-screen keyboard for text fields ----------------------------

  let oskField = null;
  let oskPreviousLabel = "";

  function openNameOsk(field) {
    readEditor();
    if (settings.oskEnabled === false) {
      const input = state.overlay.querySelector(field === "tag" ? "#collection-tag-input" : "#collection-name");
      if (input) input.focus();
      return;
    }
    const modal = document.getElementById("osk-modal");
    if (!modal) return;
    oskField = field;
    oskValue = field === "tag" ? "" : state.draft.name || "";
    oskRow = 0;
    oskCol = 0;
    modal.hidden = false;
    const done = document.getElementById("osk-done");
    if (done) { oskPreviousLabel = done.textContent; done.textContent = tr("done"); }
    renderOsk();
  }

  const baseCloseOsk = closeOsk;
  closeOsk = function (apply) {
    if (!oskField) return baseCloseOsk(apply);
    const field = oskField;
    oskField = null;
    const modal = document.getElementById("osk-modal");
    if (modal) modal.hidden = true;
    const done = document.getElementById("osk-done");
    if (done) done.textContent = oskPreviousLabel;
    if (apply) {
      if (field === "tag") {
        addTag(oskValue);
        return;
      }
      state.draft.name = oskValue.slice(0, MAX_NAME);
    }
    renderEditor(field === "tag" ? "#collection-tag-input" : "#collection-name");
  };

  // ---- Back button integration ---------------------------------------

  const baseBack = back;
  back = function () {
    if (overlayOpen()) {
      const osk = document.getElementById("osk-modal");
      if (osk && !osk.hidden) {
        closeOsk(false);
        return;
      }
      backInOverlay();
      return;
    }
    return baseBack();
  };

  OVERLAY_IDS.unshift("collections-overlay");

  const baseApplyI18n = applyI18n;
  applyI18n = function (...args) {
    const result = baseApplyI18n.apply(this, args);
    if (overlayOpen()) {
      if (state.view === "editor" && state.draft) {
        if (!oskField) readEditor();
        renderEditor();
      } else if (state.view === "confirm") renderConfirm(state.confirmId);
      else renderList();
      const done = document.getElementById("osk-done");
      if (oskField && done) done.textContent = tr("done");
    }
    render();
    return result;
  };

  window.OmniPlayCollections = { open: openCollections, refresh: refreshCollections };

  refreshCollections();
})();
