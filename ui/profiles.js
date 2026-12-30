// OmniPlay user profiles & parental controls UI.
//
// Loaded before app.js. Per-profile favorites, recent games and UI
// preferences live in the usual localStorage keys; when the active
// profile changes, this file swaps those keys before app.js reads them,
// so the rest of the UI needs no changes. With a single profile nothing
// is swapped and OmniPlay behaves exactly as before.

(() => {
  const tauri = window.__TAURI__;
  const rawInvoke = tauri?.core?.invoke ? tauri.core.invoke.bind(tauri.core) : null;
  const listen = tauri?.event?.listen;
  const CACHE_KEY = "omniplay-profiles-cache";
  const PREF_KEYS = [
    "omniplay-settings",
    "omniplay-advanced",
    "omniplay-text-scale",
    "omniplay-accessibility",
    "omniplay-favorites",
    "omniplay-recent",
    "omniplay-game-settings",
    "omniplay-local-play",
    "omniplay-update-channel",
    "omniplay-update-auto",
  ];
  const AVATARS = ["🎮", "🕹️", "👾", "🚀", "🐉", "🦊", "🐼", "⭐", "🎧", "🏆", "🐱", "🌈"];
  const COLORS = ["#8b5cf6", "#107c10", "#2563eb", "#db2777", "#f59e0b", "#ef4444", "#14b8a6", "#64748b"];
  const DAYS = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

  const readJson = (key, fallback) => {
    try {
      const v = JSON.parse(localStorage.getItem(key) || "null");
      return v ?? fallback;
    } catch {
      return fallback;
    }
  };
  const cache = readJson(CACHE_KEY, null);

  function currentPrefs() {
    const out = {};
    for (const key of PREF_KEYS) {
      const v = localStorage.getItem(key);
      if (v !== null) out[key] = v;
    }
    return out;
  }

  function applyPrefs(prefs) {
    for (const key of PREF_KEYS) {
      if (prefs && Object.prototype.hasOwnProperty.call(prefs, key)) localStorage.setItem(key, prefs[key]);
      else localStorage.removeItem(key);
    }
  }

  // Swap localStorage to the cached active profile before app.js runs.
  if (cache && cache.multi && cache.active && cache.prefs && cache.prefs[cache.active]) {
    applyPrefs(cache.prefs[cache.active]);
  }

  const state = {
    snap: null,
    cache: cache || { multi: false, active: "default", prefs: {}, known: [] },
    overlay: null,
    pinRequest: null,
    adminPinForEdits: null,
    blurredSinceLaunch: false,
    untrackedSession: false,
  };
  state.cache.prefs = state.cache.prefs || {};
  state.cache.known = state.cache.known || [];

  const invoke = (cmd, args) => (rawInvoke ? rawInvoke(cmd, args) : Promise.reject(new Error("Not running inside OmniPlay")));

  function esc(text) {
    return String(text ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c]);
  }

  function notify(message, isError = false) {
    const box = document.getElementById("toast");
    if (!box) return;
    box.textContent = message;
    box.classList.toggle("error", !!isError);
    box.hidden = false;
    setTimeout(() => { box.hidden = true; }, isError ? 9000 : 5000);
  }

  function activeProfile() {
    if (!state.snap) return null;
    return state.snap.profiles.find((p) => p.id === state.snap.active_profile_id) || null;
  }

  function saveCache(snap) {
    const c = state.cache;
    const previousActive = c.active;
    if (previousActive && (c.multi || snap.profiles.length > 1)) c.prefs[previousActive] = currentPrefs();
    c.multi = snap.profiles.length > 1;
    c.active = snap.active_profile_id;
    for (const p of snap.profiles) {
      if (!c.known.includes(p.id)) {
        c.known.push(p.id);
        // Brand-new profiles start with empty favorites/recent.
        if (!(p.id in c.prefs) && p.id !== "default") c.prefs[p.id] = {};
      }
    }
    localStorage.setItem(CACHE_KEY, JSON.stringify(c));
    return previousActive !== c.active;
  }

  async function persistActivePrefs() {
    const c = state.cache;
    if (!c.active || !c.multi) return;
    c.prefs[c.active] = currentPrefs();
    localStorage.setItem(CACHE_KEY, JSON.stringify(c));
    if (!rawInvoke) return;
    try {
      await invoke("profiles_save_prefs", {
        id: c.active,
        favorites: readJson("omniplay-favorites", []),
        recent: readJson("omniplay-recent", []),
        uiPrefs: { local: c.prefs[c.active] },
      });
    } catch { /* blocked profile or offline: the local cache still holds the prefs */ }
  }

  async function refresh() {
    if (!rawInvoke) return null;
    const snap = await invoke("profiles_snapshot");
    state.snap = snap;
    return snap;
  }

  // ---- Overlay -------------------------------------------------------

  function overlay() {
    if (state.overlay) return state.overlay;
    const el = document.createElement("div");
    el.id = "profiles-overlay";
    el.className = "profiles-overlay";
    el.hidden = true;
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-modal", "true");
    el.setAttribute("aria-label", "Profiles");
    document.body.appendChild(el);
    state.overlay = el;
    return el;
  }

  function showOverlay(html) {
    const el = overlay();
    el.innerHTML = '<div class="profiles-card">' + html + "</div>";
    el.hidden = false;
    el.onclick = null;
    el.onkeydown = null;
    requestAnimationFrame(() => {
      const first = el.querySelector("button, input, select");
      if (first) first.focus();
    });
    return el;
  }

  function hideOverlay() {
    if (state.overlay) state.overlay.hidden = true;
    state.pinRequest = null;
  }

  function overlayOpen() {
    return !!(state.overlay && !state.overlay.hidden);
  }

  function avatarHtml(p, small = false) {
    return '<span class="profile-avatar' + (small ? " small" : "") + '" style="background:' + esc(p.color) + '">' + esc(p.avatar) + "</span>";
  }

  // ---- PIN pad -------------------------------------------------------

  // Resolves with the entered PIN, or null when cancelled. Stays open
  // after a wrong PIN so the user can retry (see pinError()).
  function askPin(title) {
    return new Promise((resolve) => {
      let entered = "";
      const el = showOverlay(
        "<h2>" + esc(title) + "</h2>" +
        '<p class="profiles-sub">Enter the admin PIN.</p>' +
        '<div class="pin-dots" aria-live="polite"></div>' +
        '<p class="pin-error" hidden></p>' +
        '<div class="pin-pad">' +
        [1, 2, 3, 4, 5, 6, 7, 8, 9].map((n) => '<button type="button" data-digit="' + n + '">' + n + "</button>").join("") +
        '<button type="button" data-pin-cancel>Cancel</button>' +
        '<button type="button" data-digit="0">0</button>' +
        '<button type="button" data-pin-ok>OK</button>' +
        "</div>");
      const dots = el.querySelector(".pin-dots");
      state.pinDigits = "";
      const draw = () => { dots.textContent = "●".repeat((state.pinDigits || "").length) || " "; };
      draw();
      const finish = (value) => {
        resolve(value);
      };
      state.pinRequest = {
        cancel: () => { state.pinRequest = null; hideOverlay(); finish(null); },
        submit: () => { if (entered.length >= 4) finish(entered); },
        error: (msg) => {
          const e = el.querySelector(".pin-error");
          e.textContent = msg;
          e.hidden = false;
          entered = "";
          state.pinDigits = "";
          draw();
        },
        draw,
        digit: (d) => { if (entered.length < 8) { entered += d; state.pinDigits = entered; draw(); } },
        backspace: () => { entered = entered.slice(0, -1); state.pinDigits = entered; draw(); },
      };
      el.onclick = (ev) => {
        const b = ev.target.closest("button");
        if (!b || !state.pinRequest) return;
        if (b.dataset.digit !== undefined) state.pinRequest.digit(b.dataset.digit);
        else if (b.hasAttribute("data-pin-ok")) state.pinRequest.submit();
        else if (b.hasAttribute("data-pin-cancel")) state.pinRequest.cancel();
      };
      el.onkeydown = (ev) => {
        if (!state.pinRequest) return;
        if (/^[0-9]$/.test(ev.key)) state.pinRequest.digit(ev.key);
        else if (ev.key === "Backspace" && entered.length) {
          ev.stopPropagation();
          state.pinRequest.backspace();
        }
      };
    });
  }

  // Ask for the PIN and verify it, retrying on error. Resolves to the
  // PIN or null if cancelled.
  async function askPinVerified(title) {
    let pin = await askPin(title);
    while (pin !== null) {
      try {
        await invoke("profiles_verify_admin_pin", { pin });
        state.pinRequest = null;
        return pin;
      } catch (e) {
        const req = state.pinRequest;
        if (!req) return null;
        req.error(String(e));
        pin = await new Promise((resolve) => {
          req.submit = () => {
            const digits = state.pinDigits || "";
            if (digits.length >= 4) resolve(digits);
          };
          req.digit = (d) => {
            if ((state.pinDigits || "").length < 8) state.pinDigits = (state.pinDigits || "") + d;
            req.draw();
          };
          req.backspace = () => {
            state.pinDigits = (state.pinDigits || "").slice(0, -1);
            req.draw();
          };
          req.cancel = () => {
            state.pinRequest = null;
            hideOverlay();
            resolve(null);
          };
        });
      }
    }
    return null;
  }

  // ---- Picker --------------------------------------------------------

  function renderPicker(startup) {
    const snap = state.snap;
    if (!snap) return;
    state.pinRequest = null;
    const el = showOverlay(
      "<h2>Who's playing?</h2>" +
      '<div class="profile-grid">' +
      snap.profiles.map((p) =>
        '<button type="button" class="profile-tile' + (p.id === snap.active_profile_id ? " current" : "") + '" data-profile="' + esc(p.id) + '">' +
        avatarHtml(p) +
        '<span class="profile-name">' + esc(p.name) + "</span>" +
        '<span class="profile-kind">' + (p.is_admin ? "Admin" : p.restricted ? "Child" : "") + "</span>" +
        "</button>").join("") +
      "</div>" +
      '<div class="profiles-actions">' +
      '<button type="button" class="btn-ghost" data-manage>Manage profiles</button>' +
      (startup && !snap.active_restricted ? '<button type="button" class="btn-ghost" data-close>Continue as ' + esc(activeProfile()?.name || "current profile") + "</button>" : "") +
      (startup ? "" : '<button type="button" class="btn-ghost" data-close>Close</button>') +
      "</div>");
    el.dataset.startup = startup ? "1" : "";
    el.onclick = async (ev) => {
      const b = ev.target.closest("button");
      if (!b) return;
      if (b.dataset.profile) await chooseProfile(b.dataset.profile, startup);
      else if (b.hasAttribute("data-manage")) await openManager(startup);
      else if (b.hasAttribute("data-close")) hideOverlay();
    };
  }

  async function chooseProfile(id, startup) {
    const snap = state.snap;
    const target = snap.profiles.find((p) => p.id === id);
    if (!target) return;
    if (id === snap.active_profile_id && !startup) {
      hideOverlay();
      return;
    }
    let pin = null;
    const needsPin = snap.active_restricted && snap.has_admin_pin && id !== snap.active_profile_id;
    if (needsPin) {
      pin = await askPinVerified("Switch to " + target.name);
      if (pin === null) {
        renderPicker(startup);
        return;
      }
      state.pinRequest = null;
    }
    try {
      await persistActivePrefs();
      const next = await invoke("profiles_switch", { id, pin });
      const changed = id !== snap.active_profile_id;
      state.snap = next;
      saveCache(next);
      if (changed) {
        const prefs = state.cache.prefs[id];
        applyPrefs(prefs || {});
        location.reload();
        return;
      }
      hideOverlay();
    } catch (e) {
      notify(String(e), true);
      renderPicker(startup);
    }
  }

  // ---- Manager -------------------------------------------------------

  async function ensureAdminAccess() {
    const snap = state.snap;
    if (snap.active_restricted && snap.has_admin_pin) {
      if (state.adminPinForEdits) return true;
      const pin = await askPinVerified("Parental controls");
      if (pin === null) return false;
      state.adminPinForEdits = pin;
      state.pinRequest = null;
      return true;
    }
    return !snap.active_restricted;
  }

  async function openManager(startup) {
    state.managerStartup = !!startup;
    if (!(await ensureAdminAccess())) {
      renderPicker(!!startup);
      return;
    }
    await refresh();
    renderManager();
  }

  function renderManager() {
    const snap = state.snap;
    state.pinRequest = null;
    const el = showOverlay(
      "<h2>Profiles &amp; parental controls</h2>" +
      '<div class="profile-list">' +
      snap.profiles.map((p) =>
        '<button type="button" class="profile-row" data-edit="' + esc(p.id) + '">' +
        avatarHtml(p, true) +
        '<span class="profile-name">' + esc(p.name) + "</span>" +
        '<span class="profile-kind">' + (p.is_admin ? "Admin" : p.restricted ? "Child · parental controls" : "") + (p.id === snap.active_profile_id ? " · active" : "") + "</span>" +
        "</button>").join("") +
      "</div>" +
      '<div class="profiles-actions">' +
      '<button type="button" data-add>Add profile</button>' +
      (snap.active_restricted ? "" : '<button type="button" data-pin>' + (snap.has_admin_pin ? "Change admin PIN" : "Set admin PIN") + "</button>") +
      '<button type="button" class="btn-ghost" data-back>Back</button>' +
      "</div>");
    el.dataset.startup = "";
    el.onclick = async (ev) => {
      const b = ev.target.closest("button");
      if (!b) return;
      if (b.dataset.edit) renderEditor(b.dataset.edit);
      else if (b.hasAttribute("data-add")) renderEditor(null);
      else if (b.hasAttribute("data-pin")) renderPinChange();
      else if (b.hasAttribute("data-back")) renderPicker(!!state.managerStartup);
    };
  }

  function renderPinChange() {
    const snap = state.snap;
    const el = showOverlay(
      "<h2>" + (snap.has_admin_pin ? "Change admin PIN" : "Set admin PIN") + "</h2>" +
      '<p class="profiles-sub">4 to 8 digits. Required to leave a child profile or edit parental controls.</p>' +
      (snap.has_admin_pin ? '<label>Current PIN <input type="password" inputmode="numeric" maxlength="8" data-current></label>' : "") +
      '<label>New PIN <input type="password" inputmode="numeric" maxlength="8" data-new></label>' +
      '<label>Confirm new PIN <input type="password" inputmode="numeric" maxlength="8" data-confirm></label>' +
      '<p class="pin-error" data-err hidden></p>' +
      '<div class="profiles-actions">' +
      '<button type="button" data-save>Save</button>' +
      (snap.has_admin_pin ? '<button type="button" class="btn-ghost" data-clear>Remove PIN</button>' : "") +
      '<button type="button" class="btn-ghost" data-back>Back</button>' +
      "</div>");
    const err = (m) => { const e = el.querySelector("[data-err]"); e.textContent = m; e.hidden = false; };
    el.onclick = async (ev) => {
      const b = ev.target.closest("button");
      if (!b) return;
      const current = el.querySelector("[data-current]")?.value || null;
      if (b.hasAttribute("data-back")) { renderManager(); return; }
      try {
        if (b.hasAttribute("data-clear")) {
          state.snap = await invoke("profiles_set_admin_pin", { current, newPin: null });
        } else if (b.hasAttribute("data-save")) {
          const np = el.querySelector("[data-new]").value.trim();
          if (np !== el.querySelector("[data-confirm]").value.trim()) { err("The PINs do not match."); return; }
          state.snap = await invoke("profiles_set_admin_pin", { current, newPin: np });
        } else return;
        notify("Admin PIN updated.");
        renderManager();
      } catch (e) {
        err(String(e));
      }
    };
  }

  function minutesToTime(m) {
    return String(Math.floor(m / 60)).padStart(2, "0") + ":" + String(m % 60).padStart(2, "0");
  }
  function timeToMinutes(t) {
    const [h, m] = String(t || "0:0").split(":").map(Number);
    return (h || 0) * 60 + (m || 0);
  }

  function windowRow(w) {
    return '<div class="window-row">' +
      DAYS.map((d, i) => `<button type="button" class="day-choice${(w.days || []).includes(i) ? " selected" : ""}" data-day="${i}">${d}</button>`).join("") +
      '<input type="time" data-start value="' + minutesToTime(w.start_minute) + '">' +
      "<span>–</span>" +
      '<input type="time" data-end value="' + minutesToTime(w.end_minute) + '">' +
      '<button type="button" class="btn-ghost" data-del-window aria-label="Remove window">✕</button>' +
      "</div>";
  }

  function renderEditor(id) {
    const snap = state.snap;
    const p = id ? snap.profiles.find((x) => x.id === id) : null;
    const pc = p ? p.parental : { child: false, access_mode: "all", allowed_games: [], max_age_rating: null, ratings: {}, daily_limit_minutes: null, warn_before_minutes: 5, windows: [], block_stores: true, block_settings: true };
    const games = Array.isArray(window.__omniplayGames) ? window.__omniplayGames : [];
    const known = new Map(games.map((g) => [g.id, g.title]));
    for (const gid of [...(pc.allowed_games || []), ...Object.keys(pc.ratings || {}), ...(p ? p.hidden : [])]) if (!known.has(gid)) known.set(gid, gid);
    const childControls = p && p.is_admin ? '<p class="profiles-sub">Admin profile: no restrictions.</p>' :
      '<label class="check"><input type="checkbox" data-child ' + (pc.child ? "checked" : "") + "> Child profile (parental controls)</label>" +
      '<div data-child-options>' +
      "<label>Allowed games " +
      '<select data-mode>' +
      '<option value="all">All games</option>' +
      '<option value="allow-list">Only the games checked below</option>' +
      '<option value="age-limit">By age rating</option>' +
      "</select></label>" +
      "<label>Maximum age rating " +
      '<select data-age><option value="">No limit</option>' +
      [3, 7, 12, 16, 18].map((n) => '<option value="' + n + '">' + n + "+</option>").join("") +
      "</select></label>" +
      '<p class="profiles-sub">Stores do not expose age ratings yet: set a rating per game below. Games without a rating are blocked by an age limit unless checked as allowed.</p>' +
      '<div class="profile-games">' +
      ([...known.entries()].map(([gid, title]) =>
        '<div class="profile-game">' +
        '<label class="check"><input type="checkbox" data-allow="' + esc(gid) + '" ' + ((pc.allowed_games || []).includes(gid) ? "checked" : "") + "> " + esc(title) + "</label>" +
        '<select data-rating="' + esc(gid) + '" aria-label="Age rating for ' + esc(title) + '"><option value="">Rating ?</option>' +
        [3, 7, 12, 16, 18].map((n) => '<option value="' + n + '" ' + (pc.ratings && pc.ratings[gid] === n ? "selected" : "") + ">" + n + "+</option>").join("") +
        "</select>" +
        (p ? '<label class="check"><input type="checkbox" data-hide="' + esc(gid) + '" ' + (p.hidden.includes(gid) ? "checked" : "") + "> Hidden</label>" : "") +
        "</div>").join("") || '<p class="profiles-sub">No games found yet.</p>') +
      "</div>" +
      '<label>Daily play-time limit (minutes, empty = none) <input type="number" min="1" max="1440" data-limit value="' + (pc.daily_limit_minutes ?? "") + '"></label>' +
      '<label>Warn before the end (minutes) <input type="number" min="1" max="60" data-warn value="' + (pc.warn_before_minutes ?? 5) + '"></label>' +
      '<div class="profile-windows"><span>Allowed play hours (no window = any time)</span>' +
      '<div data-windows>' + (pc.windows || []).map((w) => windowRow(w)).join("") + "</div>" +
      '<button type="button" class="btn-ghost" data-add-window>Add time window</button>' +
      "</div>" +
      '<label class="check"><input type="checkbox" data-block-stores ' + (pc.block_stores ? "checked" : "") + "> Block store pages and purchase links</label>" +
      '<label class="check"><input type="checkbox" data-block-settings ' + (pc.block_settings ? "checked" : "") + "> Block settings</label>" +
      "</div>";
    const el = showOverlay(
      "<h2>" + (p ? "Edit " + esc(p.name) : "Add profile") + "</h2>" +
      '<div class="profile-form">' +
      '<label>Name <input type="text" maxlength="24" data-name value="' + esc(p ? p.name : "") + '"></label>' +
      '<div class="profile-choice"><span>Avatar</span>' +
      AVATARS.map((a) => `<button type="button" class="avatar-choice${(p ? p.avatar : "🎮") === a ? " selected" : ""}" data-avatar="${a}">${a}</button>`).join("") +
      "</div>" +
      '<div class="profile-choice"><span>Color</span>' +
      COLORS.map((c) => `<button type="button" class="color-choice${(p ? p.color : COLORS[0]) === c ? " selected" : ""}" data-color="${c}" style="background:${c}" aria-label="Color ${c}"></button>`).join("") +
      "</div>" +
      childControls +
      "</div>" +
      '<p class="pin-error" data-err hidden></p>' +
      '<div class="profiles-actions">' +
      '<button type="button" data-save>Save</button>' +
      (p && !p.is_admin && p.id !== snap.active_profile_id ? '<button type="button" class="btn-ghost danger" data-delete>Delete profile</button>' : "") +
      '<button type="button" class="btn-ghost" data-back>Back</button>' +
      "</div>");
    el.dataset.startup = "";
    const modeSel = el.querySelector("[data-mode]");
    if (modeSel) modeSel.value = pc.access_mode || "all";
    const ageSel = el.querySelector("[data-age]");
    if (ageSel) ageSel.value = pc.max_age_rating ?? "";
    const childBox = el.querySelector("[data-child]");
    const syncChild = () => {
      const opts = el.querySelector("[data-child-options]");
      if (opts && childBox) opts.hidden = !childBox.checked;
    };
    syncChild();
    childBox?.addEventListener("change", syncChild);
    const err = (m) => { const e = el.querySelector("[data-err]"); e.textContent = m; e.hidden = false; };

    el.onclick = async (ev) => {
      const b = ev.target.closest("button");
      if (!b) return;
      if (b.dataset.avatar) {
        el.querySelectorAll("[data-avatar]").forEach((x) => x.classList.toggle("selected", x === b));
      } else if (b.dataset.color) {
        el.querySelectorAll("[data-color]").forEach((x) => x.classList.toggle("selected", x === b));
      } else if (b.dataset.day !== undefined) {
        b.classList.toggle("selected");
      } else if (b.hasAttribute("data-add-window")) {
        el.querySelector("[data-windows]").insertAdjacentHTML("beforeend", windowRow({ days: [], start_minute: 16 * 60, end_minute: 19 * 60 }));
      } else if (b.hasAttribute("data-del-window")) {
        b.closest(".window-row").remove();
      } else if (b.hasAttribute("data-back")) {
        renderManager();
      } else if (b.hasAttribute("data-delete")) {
        try {
          state.snap = await invoke("profiles_delete", { id: p.id, pin: state.adminPinForEdits });
          saveCache(state.snap);
          renderManager();
        } catch (e) { err(String(e)); }
      } else if (b.hasAttribute("data-save")) {
        const name = el.querySelector("[data-name]").value.trim();
        const avatar = el.querySelector("[data-avatar].selected")?.dataset.avatar || "🎮";
        const color = el.querySelector("[data-color].selected")?.dataset.color || COLORS[0];
        const pin = state.adminPinForEdits;
        try {
          if (!p) {
            const child = !!childBox?.checked;
            if (child && !state.snap.has_admin_pin) { err("Set an admin PIN first (Manage profiles → Set admin PIN)."); return; }
            state.snap = await invoke("profiles_create", { name, avatar, color, child, pin });
            if (child) {
              const created = state.snap.profiles[state.snap.profiles.length - 1];
              state.snap = await invoke("profiles_set_parental", { id: created.id, controls: collectControls(el, true), pin });
            }
          } else {
            state.snap = await invoke("profiles_update", { id: p.id, name, avatar, color, pin });
            if (!p.is_admin && childBox) {
              const controls = collectControls(el, childBox.checked);
              if (controls.child && !state.snap.has_admin_pin) { err("Set an admin PIN first."); return; }
              state.snap = await invoke("profiles_set_parental", { id: p.id, controls, pin });
              const hidden = [...el.querySelectorAll("[data-hide]")].filter((x) => x.checked).map((x) => x.dataset.hide);
              await invoke("profiles_save_prefs", { id: p.id, hidden });
              if (p.id === state.snap.active_profile_id) { location.reload(); return; }
            } else if (p && el.querySelector("[data-hide]")) {
              const hidden = [...el.querySelectorAll("[data-hide]")].filter((x) => x.checked).map((x) => x.dataset.hide);
              await invoke("profiles_save_prefs", { id: p.id, hidden });
            }
          }
          saveCache(state.snap);
          renderManager();
        } catch (e) { err(String(e)); }
      }
    };
  }

  function collectControls(el, child) {
    const allowed = [...el.querySelectorAll("[data-allow]")].filter((x) => x.checked).map((x) => x.dataset.allow);
    const ratings = {};
    el.querySelectorAll("[data-rating]").forEach((s) => { if (s.value) ratings[s.dataset.rating] = Number(s.value); });
    const windows = [...el.querySelectorAll(".window-row")].map((row) => ({
      days: [...row.querySelectorAll("[data-day]")].filter((d) => d.classList.contains("selected")).map((d) => Number(d.dataset.day)),
      start_minute: timeToMinutes(row.querySelector("[data-start]").value),
      end_minute: timeToMinutes(row.querySelector("[data-end]").value),
    }));
    const limit = el.querySelector("[data-limit]").value;
    const ageSel = el.querySelector("[data-age]");
    return {
      child,
      access_mode: el.querySelector("[data-mode]").value,
      allowed_games: allowed,
      max_age_rating: ageSel.value ? Number(ageSel.value) : null,
      ratings,
      daily_limit_minutes: limit ? Number(limit) : null,
      warn_before_minutes: Number(el.querySelector("[data-warn]").value) || 5,
      windows,
      block_stores: el.querySelector("[data-block-stores]").checked,
      block_settings: el.querySelector("[data-block-settings]").checked,
    };
  }

  // ---- Restrictions in the main UI ----------------------------------

  function applyRestrictions() {
    const p = activeProfile();
    const restricted = !!(p && p.restricted);
    document.body.classList.toggle("profile-restricted", restricted);
    document.body.classList.toggle("profile-block-stores", restricted && p.parental.block_stores);
    document.body.classList.toggle("profile-block-settings", restricted && p.parental.block_settings);
    updateProfileButton();
    updateTimePill();
  }

  function updateProfileButton() {
    const p = activeProfile();
    const host = document.querySelector(".guide-profile-actions");
    if (!p || !host || !state.snap) return;
    let btn = document.getElementById("guide-profiles");
    if (!btn) {
      btn = document.createElement("button");
      btn.id = "guide-profiles";
      btn.type = "button";
      btn.className = "icon-btn profile-switch-btn";
      btn.title = "Switch profile";
      btn.addEventListener("click", () => renderPicker(false));
      host.insertBefore(btn, host.firstChild);
    }
    btn.innerHTML = avatarHtml(p, true);
    btn.setAttribute("aria-label", "Profile: " + p.name + ". Switch profile");
    const tag = document.querySelector(".guide-user .guide-tag");
    if (tag && state.snap.profiles.length > 1) tag.textContent = p.name.toUpperCase();
  }

  function updateTimePill() {
    const snap = state.snap;
    let pill = document.getElementById("profile-time-pill");
    if (!snap || !snap.active_restricted || !snap.time || snap.time.limit_minutes == null) {
      if (pill) pill.hidden = true;
      return;
    }
    if (!pill) {
      pill = document.createElement("div");
      pill.id = "profile-time-pill";
      pill.className = "profile-time-pill";
      document.body.appendChild(pill);
    }
    const remaining = Math.ceil((snap.time.remaining_seconds || 0) / 60);
    pill.textContent = snap.time.state === "exhausted" ? "Play time is over for today" : remaining + " min of play time left today";
    pill.classList.toggle("warning", snap.time.state === "warning" || snap.time.state === "exhausted");
    pill.hidden = false;
  }

  const STORE_BUTTON_IDS = ["guide-stores", "stores-toggle", "guide-free", "guide-cloud"];
  const SETTINGS_BUTTON_IDS = ["guide-settings", "settings-toggle", "guide-add"];

  document.addEventListener("click", (ev) => {
    const p = activeProfile();
    if (!p || !p.restricted || overlayOpen()) return;
    const b = ev.target.closest?.("button, a");
    if (!b) return;
    if (p.parental.block_stores && (STORE_BUTTON_IDS.includes(b.id) || b.dataset.url)) {
      ev.preventDefault();
      ev.stopImmediatePropagation();
      notify("Store pages are blocked by parental controls.", true);
    } else if (p.parental.block_settings && SETTINGS_BUTTON_IDS.includes(b.id)) {
      ev.preventDefault();
      ev.stopImmediatePropagation();
      notify("Settings are blocked by parental controls.", true);
    }
  }, true);

  document.addEventListener("keydown", (ev) => {
    if (overlayOpen()) {
      const req = state.pinRequest;
      if (ev.key === "Escape") {
        ev.preventDefault();
        ev.stopImmediatePropagation();
        if (req) req.cancel();
        else if (!state.overlay.dataset.startup) hideOverlay();
        return;
      }
      if (ev.key === "Backspace") {
        const tag = document.activeElement?.tagName;
        if (tag === "INPUT" || tag === "TEXTAREA") return;
        ev.stopImmediatePropagation();
        if (req) { ev.preventDefault(); req.backspace(); }
        return;
      }
      if (req && /^[0-9]$/.test(ev.key)) {
        req.digit(ev.key);
        return;
      }
      if (ev.key === "Enter" && document.activeElement && state.overlay.contains(document.activeElement) && document.activeElement.tagName === "BUTTON") {
        ev.preventDefault();
        ev.stopImmediatePropagation();
        document.activeElement.click();
      }
      return;
    }
    const p = activeProfile();
    if (p && p.restricted && p.parental.block_settings && (ev.key === "s" || ev.key === "S")) {
      const tag = document.activeElement?.tagName;
      if (tag === "INPUT" || tag === "TEXTAREA") return;
      ev.preventDefault();
      ev.stopImmediatePropagation();
      notify("Settings are blocked by parental controls.", true);
    }
  }, true);

  // Wrap invoke: track untracked game sessions.
  if (rawInvoke) {
    tauri.core.invoke = async (cmd, args, opts) => {
      const result = await rawInvoke(cmd, args, opts);
      try {
        // ROM launches are tracked by the backend until the emulator exits.
        const trackedRom = cmd === "launch_rom"
          || (cmd === "launch_game" && typeof args?.id === "string" && args.id.startsWith("emulation:"));
        if (!trackedRom && ["launch_game", "launch_xbox_cloud"].includes(cmd)) {
          const id = args?.id || (args?.path ? "rom:" + args.path : "cloud");
          state.untrackedSession = true;
          state.blurredSinceLaunch = false;
          rawInvoke("profiles_session_started", { id }).catch(() => {});
        }
      } catch { /* ignore */ }
      return result;
    };
  }

  window.addEventListener("blur", () => { if (state.untrackedSession) state.blurredSinceLaunch = true; });
  window.addEventListener("focus", () => {
    if (state.untrackedSession && state.blurredSinceLaunch) {
      state.untrackedSession = false;
      invoke("profiles_session_ended").catch(() => {});
    }
  });
  window.addEventListener("beforeunload", () => { persistActivePrefs(); });
  setInterval(() => { persistActivePrefs(); }, 20000);

  async function startup() {
    if (!rawInvoke) return;
    let snap;
    try {
      snap = await refresh();
    } catch {
      return;
    }
    try {
      const report = await rawInvoke("scan_report", { refresh: false });
      window.__omniplayGames = report.games || [];
    } catch { /* ignore */ }
    const c = state.cache;
    for (const p of snap.profiles) {
      if (p.ui_prefs && p.ui_prefs.local && !(p.id in c.prefs) && p.id !== snap.active_profile_id) {
        c.prefs[p.id] = p.ui_prefs.local;
      }
    }
    const cachedActive = c.active;
    saveCache(snap);
    if (snap.profiles.length > 1 && cachedActive !== snap.active_profile_id) {
      applyPrefs(c.prefs[snap.active_profile_id] || {});
      location.reload();
      return;
    }
    applyRestrictions();
    if (snap.picker_needed) renderPicker(true);
    if (listen) {
      listen("profile-time-warning", (e) => notify(e.payload?.message || "Play time is almost over.", true));
      listen("profile-time-up", (e) => {
        notify(e.payload?.message || "Play time is over.", true);
        refresh().then(updateTimePill).catch(() => {});
      });
      listen("game-exited", () => { refresh().then(updateTimePill).catch(() => {}); });
    }
    setInterval(() => { refresh().then(() => { updateTimePill(); }).catch(() => {}); }, 60000);
  }

  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", startup);
  else startup();

  window.OmniPlayProfiles = {
    savePreferences: () => persistActivePrefs(),
    openPicker: () => renderPicker(false),
    back: () => {
      if (state.pinRequest) state.pinRequest.cancel();
      else if (state.overlay && !state.overlay.dataset.startup) hideOverlay();
    },
  };
})();
