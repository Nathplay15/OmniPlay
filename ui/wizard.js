// OmniPlay first-launch setup wizard.
//
// Loaded after app.js. Replaces the old one-screen welcome dialog
// (#firstrun) with a short, skippable, controller/touch/keyboard
// friendly flow: welcome + language, store detection and sign-in,
// GE-Proton on Linux, console mode (Big Picture, start at sign-in),
// optional profiles and parental controls, and an import summary.
// Completion is remembered in localStorage ("omniplay-welcomed");
// the wizard can be reopened from Settings -> General.
(() => {
  const DONE_KEY = "omniplay-welcomed";
  const LANGS = [
    ["en", "English"], ["fr", "Français"], ["es", "Español"], ["de", "Deutsch"],
    ["it", "Italiano"], ["pt", "Português"], ["nl", "Nederlands"], ["pl", "Polski"],
    ["ru", "Русский"], ["ja", "日本語"], ["ko", "한국어"], ["zh", "简体中文"],
    ["tr", "Türkçe"], ["ar", "العربية"],
  ];
  const STORE_ORDER = ["steam", "epic", "gog", "amazon", "itch", "xbox", "ea", "ubisoft", "battlenet", "manual"];

  const root = document.getElementById("firstrun");
  if (!root) return;

  const state = {
    open: false,
    step: 0,
    steps: [],
    fromSettings: false,
    scanning: false,
    scanned: false,
    device: null,
    deviceLoaded: false,
    autostart: null,
    runners: null,
    runnersLoaded: false,
    protonBusy: false,
    protonMessage: "",
    protonProgress: null,
    profiles: null,
    busyStore: null,
    demoAutostart: false,
    returnFocus: null,
  };

  const esc = (s) => escapeHtml(String(s ?? ""));
  function tr(key, vars = {}) {
    return t(key).replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  }
  const tx = (key, vars) => esc(tr(key, vars));
  const gamesWord = (n) => (n === 1 ? tr("wiz_game_one") : tr("wiz_games", { n }));

  function osName() {
    if (!invoke) {
      // Demo-only override so the Windows flow can be previewed in a browser.
      const forced = new URLSearchParams(location.search).get("wizard-os");
      if (forced === "windows" || forced === "macos" || forced === "linux") return forced;
    }
    return typeof hostOs === "string" ? hostOs : "linux";
  }
  const isLinux = () => osName() === "linux";
  const isWindows = () => osName() === "windows";

  function computeSteps() {
    const steps = ["welcome", "stores"];
    if (isLinux()) steps.push("proton");
    steps.push("console", "profiles", "summary");
    return steps;
  }

  // ---- Data -----------------------------------------------------------

  function stores() {
    const list = storeStatuses && storeStatuses.length ? storeStatuses : DEMO_STORES;
    return [...list].sort((a, b) => {
      const ia = STORE_ORDER.indexOf(a.id);
      const ib = STORE_ORDER.indexOf(b.id);
      return (ia < 0 ? 99 : ia) - (ib < 0 ? 99 : ib);
    });
  }

  function storeDetected(s) {
    if (s.id === "xbox" && !isWindows()) return false;
    if (s.id === "manual") return (s.games || 0) > 0;
    return s.state === "connected" || s.state === "ready" || s.state === "detect-only" || s.signed_in || (s.games || 0) > 0;
  }

  async function scan(refresh) {
    if (state.scanning) return;
    state.scanning = true;
    render();
    try {
      await loadLibrary(!!refresh);
    } catch { /* loadLibrary reports its own errors */ }
    state.scanning = false;
    state.scanned = true;
    const id = current();
    const steps = computeSteps();
    if (steps.join() !== state.steps.join()) {
      state.steps = steps;
      state.step = Math.max(0, steps.indexOf(id));
    }
    if (state.open) render({ keepFocus: true });
  }

  async function loadDevice() {
    if (state.deviceLoaded) return;
    state.deviceLoaded = true;
    if (invoke) {
      try { state.device = await invoke("detect_handheld_device"); } catch { state.device = null; }
    } else {
      const params = new URLSearchParams(location.search);
      const demo = params.get("wizard-device");
      if (demo === "ally") {
        state.device = { display_name: "ROG Ally X", is_handheld: true, screen_hint: '7" 1080p 120 Hz' };
      } else if (demo === "desktop" || window.innerWidth > 1400) {
        state.device = { display_name: "Desktop / Laptop", is_handheld: false };
      } else {
        state.device = null;
      }
    }
    if (state.open) render({ keepFocus: true });
  }

  async function loadAutostart() {
    if (!invoke) return;
    try { state.autostart = !!(await invoke("autostart_status")); } catch { state.autostart = null; }
    if (state.open && current() === "console") render({ keepFocus: true });
  }

  async function loadRunners() {
    if (!isLinux()) return;
    if (invoke) {
      try { state.runners = await invoke("runner_inventory"); } catch { state.runners = null; }
    } else {
      state.runners = { supported: true, runners: [{ id: "proton-experimental", name: "Proton Experimental", kind: "proton", source: "steam" }], umu_available: true };
    }
    state.runnersLoaded = true;
    if (state.open && current() === "proton") render({ keepFocus: true });
  }

  async function loadProfiles() {
    if (invoke) {
      try { state.profiles = await invoke("profiles_snapshot"); } catch { state.profiles = null; }
    } else {
      state.profiles = { profiles: [{ id: "default", name: "Player 1" }], has_admin_pin: false };
    }
    if (state.open && (current() === "profiles" || current() === "summary")) render({ keepFocus: true });
  }

  function geProton() {
    const runners = state.runners?.runners || [];
    return runners.find((r) => /ge-?proton/i.test(r.name || "") || /ge-?proton/i.test(r.id || "")) || null;
  }

  // ---- Rendering ------------------------------------------------------

  const current = () => state.steps[state.step] || "welcome";

  function stepLabel(id) {
    return tr("wiz_step_" + id);
  }

  function railHtml() {
    const items = state.steps
      .map((id, i) => {
        const done = i < state.step;
        return '<li><button type="button" class="wizard-step-btn' + (done ? " is-done" : "") + '" data-goto="' + i + '"' +
          (i === state.step ? ' aria-current="step"' : "") + '><span class="wizard-step-num" aria-hidden="true">' +
          (done ? "✓" : String(i + 1)) + '</span><span class="wizard-step-label">' + esc(stepLabel(id)) + "</span></button></li>";
      })
      .join("");
    return '<aside class="wizard-rail">' +
      '<div class="wizard-brand"><span class="brand-ring" aria-hidden="true"></span><span>OmniPlay</span></div>' +
      '<ol class="wizard-steps" aria-label="' + tx("wiz_setup") + '">' + items + "</ol>" +
      '<div class="wizard-rail-foot"><button type="button" class="btn-ghost" id="firstrun-skip" data-skip-setup>' + tx("wiz_skip_setup") + "</button></div>" +
      "</aside>";
  }

  function headHtml(id, titleKey, subKey) {
    const n = state.step + 1;
    return '<p class="wizard-kicker">' + tx("wiz_step_of", { n, total: state.steps.length }) + " · " + esc(stepLabel(id)) + "</p>" +
      '<h2 id="wizard-title">' + tx(titleKey) + "</h2>" +
      '<p class="wizard-lead">' + tx(subKey) + "</p>";
  }

  function welcomeHtml() {
    const lang = settings.language || "en";
    const langs = LANGS.map(([code, name]) =>
      '<button type="button" class="wizard-lang" data-lang="' + code + '" lang="' + code + '" aria-pressed="' + (code === lang) + '">' + esc(name) + "</button>"
    ).join("");
    return '<div class="wizard-hero"><div class="wizard-hero-ring" aria-hidden="true"></div><div>' +
      headHtml("welcome", "wiz_welcome_title", "wiz_welcome_sub") + "</div></div>" +
      '<ul class="wizard-points"><li>' + tx("wiz_welcome_p1") + "</li><li>" + tx("wiz_welcome_p2") + "</li><li>" + tx("wiz_welcome_p3") + "</li></ul>" +
      '<p class="wizard-section-label" id="wizard-lang-label">' + tx("wiz_language") + "</p>" +
      '<div class="wizard-langs" role="group" aria-labelledby="wizard-lang-label">' + langs + "</div>";
  }

  function storeStatusText(s) {
    if (s.id === "xbox" && !isWindows()) return tr("wiz_windows_only");
    if (s.id === "manual") return tr("wiz_manual");
    if (s.state === "connected") return s.username ? tr("wiz_connected_as", { name: s.username }) : tr("wiz_connected");
    if (s.state === "backend-missing") return tr("wiz_install_needed");
    if (s.state === "ready") return tr("wiz_ready");
    if (s.state === "detect-only") return tr("wiz_local");
    return storeDetected(s) ? tr("wiz_local") : tr("wiz_not_detected");
  }

  function storesHtml() {
    const list = stores();
    const detected = list.filter(storeDetected).length;
    const rows = list.map((s) => {
      const color = STORE_COLORS[s.id] || "#4f46e5";
      const logo = typeof storeLogoSvg === "function" ? storeLogoSvg(s.id, true) : "";
      const connected = s.state === "connected";
      const unsupported = s.id === "xbox" && !isWindows();
      let action = "";
      if (s.id === "manual" || unsupported) {
        action = "";
      } else if (s.action === "connect" && !connected) {
        const install = s.state === "backend-missing";
        const busy = state.busyStore === s.id;
        action = '<button type="button" class="btn-primary" data-connect="' + esc(s.id) + '" data-install="' + (install ? "1" : "0") + '"' +
          (busy ? " disabled" : "") + ">" + (busy ? tx(install ? "wiz_installing_engine" : "wiz_opening") : tx(install ? "wiz_install_connect" : "wiz_connect")) + "</button>";
      } else if (connected) {
        action = '<span class="wizard-pill ok">' + tx("wiz_connected") + "</span>";
      }
      const pillClass = connected ? "ok" : s.state === "ready" || s.state === "backend-missing" ? "ready" : "";
      return '<div class="wizard-store' + (connected ? " is-connected" : "") + '" data-store="' + esc(s.id) + '">' +
        '<div class="store-logo" style="background:' + storeBadgeBackground(color) + '">' + logo + "</div>" +
        '<div class="wizard-store-meta"><strong>' + esc(s.label) + ' <span class="wizard-pill ' + pillClass + '">' + esc(storeStatusText(s)) + "</span></strong>" +
        "<span>" + esc(gamesWord(s.games || 0)) + "</span></div>" +
        "<div>" + action + "</div></div>";
    }).join("");
    const status = state.scanning
      ? tr("wiz_scanning")
      : tr("wiz_found", { stores: detected, games: games.length });
    return headHtml("stores", "wiz_stores_title", "wiz_stores_sub") +
      '<div class="wizard-toolbar"><span class="wizard-status" role="status">' + esc(status) + "</span>" +
      '<button type="button" class="btn-ghost" data-rescan' + (state.scanning ? " disabled" : "") + ">" + tx("wiz_rescan") + "</button></div>" +
      '<div class="wizard-stores">' + rows + "</div>";
  }

  function protonHtml() {
    const ge = geProton();
    const others = (state.runners?.runners || []).filter((r) => r !== ge).length;
    let status;
    if (!state.runnersLoaded) status = tr("wiz_proton_checking");
    else if (ge) status = tr("wiz_proton_installed", { name: ge.name });
    else status = tr("wiz_proton_missing");
    const progress = state.protonProgress;
    return headHtml("proton", "wiz_proton_title", "wiz_proton_sub") +
      '<div class="wizard-card">' +
      '<h3><span class="wizard-pill ' + (ge ? "ok" : "") + '">' + esc(status) + "</span></h3>" +
      (state.runnersLoaded && others ? "<p>" + tx("wiz_proton_others", { n: others }) + "</p>" : "") +
      '<div class="wizard-actions-row"><button type="button" class="' + (ge ? "btn-ghost" : "btn-primary") + '" data-install-ge' +
      (state.protonBusy ? " disabled" : "") + ">" + tx(state.protonBusy ? "wiz_proton_installing" : "wiz_proton_install") + "</button></div>" +
      (progress !== null ? '<progress max="100" value="' + progress + '"></progress>' : "") +
      (state.protonMessage ? '<p role="status">' + esc(state.protonMessage) + "</p>" : "") +
      (!invoke ? "<p>" + tx("wiz_proton_demo") + "</p>" : "") +
      "</div>";
  }

  function toggleHtml(id, labelKey, hintKey, checked, disabled) {
    return '<label class="wizard-toggle" for="' + id + '"><span class="wizard-toggle-text"><strong>' + tx(labelKey) + "</strong><span>" + tx(hintKey) + "</span></span>" +
      '<input type="checkbox" id="' + id + '"' + (checked ? " checked" : "") + (disabled ? " disabled" : "") + "></label>";
  }

  function consoleHtml() {
    const d = state.device;
    let device;
    let handheld = false;
    if (!invoke && !d) {
      device = tr("wiz_device_demo");
    } else if (d && d.is_handheld) {
      handheld = true;
      device = tr("wiz_device_handheld", { name: d.display_name + (d.screen_hint ? " (" + d.screen_hint + ")" : "") });
    } else {
      device = tr("wiz_device_desktop", { name: d?.display_name || "" }).replace(/: $/, "");
    }
    const auto = invoke ? !!state.autostart : state.demoAutostart;
    return headHtml("console", "wiz_console_title", "wiz_console_sub") +
      '<div class="wizard-device' + (handheld ? "" : " is-desktop") + '"><span class="wizard-device-icon" aria-hidden="true">' + (handheld ? "🎮" : "🖥️") + "</span><strong>" + esc(device) + "</strong></div>" +
      toggleHtml("wizard-bp", "wiz_bp_label", "wiz_bp_hint", !!settings.bigPicture, false) +
      toggleHtml("wizard-autostart", "wiz_autostart_label", "wiz_autostart_hint", auto, false) +
      (!invoke ? '<p class="wizard-status">' + tx("wiz_autostart_demo") + "</p>" : "") +
      (isWindows()
        ? '<div class="wizard-note"><strong>' + tx("wiz_xbox_title") + "</strong><span>" + tx("wiz_xbox_body") + "</span></div>"
        : "");
  }

  function profilesHtml() {
    const p = state.profiles;
    const n = p?.profiles?.length || 0;
    const chips = p
      ? '<span class="wizard-pill">' + esc(n === 1 ? tr("wiz_profiles_one") : tr("wiz_profiles_count", { n })) + "</span> " +
        '<span class="wizard-pill ' + (p.has_admin_pin ? "ok" : "") + '">' + tx(p.has_admin_pin ? "wiz_profiles_pin" : "wiz_profiles_nopin") + "</span>"
      : "";
    return headHtml("profiles", "wiz_profiles_title", "wiz_profiles_sub") +
      '<div class="wizard-card"><h3>' + chips + "</h3>" +
      '<div class="wizard-actions-row"><button type="button" class="btn-primary" data-open-profiles>' + tx("wiz_profiles_open") + "</button></div>" +
      "<p>" + tx("wiz_profiles_later") + "</p>" +
      (!invoke ? "<p>" + tx("wiz_profiles_demo") + "</p>" : "") +
      "</div>";
  }

  function summaryHtml() {
    const list = stores();
    const connected = list.filter((s) => s.state === "connected").length;
    const detected = list.filter(storeDetected).length;
    const installed = games.filter((g) => g.installed).length;
    const langName = (LANGS.find(([c]) => c === (settings.language || "en")) || LANGS[0])[1];
    const auto = invoke ? !!state.autostart : state.demoAutostart;
    const stat = (value, labelKey) => '<div class="wizard-stat"><b>' + esc(value) + "</b><span>" + tx(labelKey) + "</span></div>";
    const byStore = {};
    for (const g of games) byStore[g.store] = (byStore[g.store] || 0) + 1;
    const chips = Object.entries(byStore)
      .sort((a, b) => b[1] - a[1])
      .map(([id, n]) => {
        const color = STORE_COLORS[id] || "#4f46e5";
        const logo = typeof storeLogoSvg === "function" ? storeLogoSvg(id, true) : "";
        const label = (STORE_LABELS && STORE_LABELS[id]) || id;
        return '<span class="wizard-chip"><span class="store-logo" style="background:' + storeBadgeBackground(color) + '">' + logo + "</span>" + esc(label) + " · " + n + "</span>";
      })
      .join("");
    const nProfiles = state.profiles?.profiles?.length || 0;
    return headHtml("summary", "wiz_summary_title", "wiz_summary_sub") +
      '<div class="wizard-summary">' +
      stat(games.length, "wiz_sum_games") +
      stat(installed, "wiz_sum_installed") +
      stat(connected, "wiz_sum_connected") +
      stat(detected, "wiz_sum_detected") +
      stat(langName, "wiz_sum_language") +
      stat(tr(settings.bigPicture ? "wiz_on" : "wiz_off"), "wiz_sum_bp") +
      stat(tr(auto ? "wiz_on" : "wiz_off"), "wiz_sum_autostart") +
      (isLinux() ? stat(tr(geProton() ? "wiz_yes" : "wiz_no"), "wiz_sum_proton") : "") +
      (state.profiles ? stat(nProfiles, "wiz_sum_profiles") : "") +
      "</div>" +
      (chips ? '<p class="wizard-section-label">' + tx("wiz_by_store") + '</p><div class="wizard-breakdown">' + chips + "</div>" : "");
  }

  function bodyHtml() {
    switch (current()) {
      case "stores": return storesHtml();
      case "proton": return protonHtml();
      case "console": return consoleHtml();
      case "profiles": return profilesHtml();
      case "summary": return summaryHtml();
      default: return welcomeHtml();
    }
  }

  function footHtml() {
    const last = state.step === state.steps.length - 1;
    return '<div class="wizard-foot"><div class="wizard-foot-hints">' +
      "<span>" + tx("wiz_hint_nav") + "</span><span>" + tx("wiz_hint_select") + "</span><span>" + tx("wiz_hint_back") + "</span></div>" +
      '<div class="wizard-foot-actions">' +
      (state.step > 0 ? '<button type="button" class="btn-ghost" data-back>' + tx("wiz_back") + "</button>" : "") +
      (!last ? '<button type="button" class="btn-ghost" data-skip-step>' + tx("wiz_skip_step") + "</button>" : "") +
      '<button type="button" class="btn-primary" data-next>' + tx(last ? "wiz_finish" : "wiz_next") + "</button>" +
      "</div></div>";
  }

  function focusKey(el) {
    if (!el || !root.contains(el)) return null;
    for (const attr of ["data-lang", "data-connect", "data-goto", "id"]) {
      if (el.hasAttribute && el.hasAttribute(attr)) return "[" + attr + '="' + CSS.escape(el.getAttribute(attr)) + '"]';
    }
    for (const attr of ["data-next", "data-back", "data-skip-step", "data-skip-setup", "data-rescan", "data-install-ge", "data-open-profiles"]) {
      if (el.hasAttribute && el.hasAttribute(attr)) return "[" + attr + "]";
    }
    return null;
  }

  function render(opts = {}) {
    if (!state.open) return;
    const key = opts.keepFocus ? focusKey(document.activeElement) : null;
    const scroll = opts.keepFocus ? root.querySelector(".wizard-body")?.scrollTop || 0 : 0;
    const pct = Math.round(((state.step + 1) / state.steps.length) * 100);
    root.innerHTML = '<div class="wizard-shell" role="document">' + railHtml() +
      '<div class="wizard-main"><div class="wizard-progress" aria-hidden="true"><span style="width:' + pct + '%"></span></div>' +
      '<div class="wizard-body" aria-live="polite">' + bodyHtml() + "</div>" + footHtml() + "</div></div>";
    bind();
    const body = root.querySelector(".wizard-body");
    if (body) body.scrollTop = scroll;
    requestAnimationFrame(() => {
      if (!state.open) return;
      let target = key ? root.querySelector(key) : null;
      if (target && (target.disabled || target.offsetParent === null)) target = null;
      if (!target && !opts.keepFocus) {
        target = current() === "welcome"
          ? root.querySelector('.wizard-lang[aria-pressed="true"]')
          : root.querySelector("[data-next]");
      }
      if (target) target.focus({ preventScroll: false });
    });
  }

  // ---- Actions --------------------------------------------------------

  function goTo(i) {
    state.step = Math.max(0, Math.min(state.steps.length - 1, i));
    render();
    const id = current();
    if (id === "stores" && !state.scanned) scan(false);
    if (id === "proton" && !state.runnersLoaded) loadRunners();
    if (id === "console") { loadDevice(); loadAutostart(); }
    if (id === "profiles" || id === "summary") { loadProfiles(); if (id === "summary") { loadAutostart(); loadRunners(); } }
  }

  function next() {
    if (state.step >= state.steps.length - 1) finish();
    else goTo(state.step + 1);
  }

  function prev() {
    if (state.step > 0) goTo(state.step - 1);
    else close(true);
  }

  function markDone() {
    try { localStorage.setItem(DONE_KEY, "1"); } catch { /* storage unavailable */ }
  }

  function finish() {
    close(true);
  }

  function close(done) {
    if (!state.open) return;
    if (done) markDone();
    state.open = false;
    root.hidden = true;
    root.classList.remove("wizard-active");
    root.innerHTML = "";
    window.scrollTo({ top: 0, behavior: "instant" });
    const back = state.returnFocus;
    state.returnFocus = null;
    if (back && document.contains(back)) back.focus();
  }

  function setLanguage(code) {
    if (!LANGS.some(([c]) => c === code)) return;
    settings.language = code;
    saveSettings();
    applySettings();
    try { render(); } catch { /* ignore */ }
    if (typeof updateGamingPill === "function") {
      try { updateGamingPill(gamingModeActive); } catch { /* ignore */ }
    }
    requestAnimationFrame(() => root.querySelector('[data-lang="' + code + '"]')?.focus());
  }

  async function connect(btn) {
    const id = btn.dataset.connect;
    const store = stores().find((s) => s.id === id);
    if (!store) return;
    if (!invoke) {
      toast(tr("wiz_demo_signin"));
      return;
    }
    state.busyStore = id;
    render({ keepFocus: true });
    try {
      if (btn.dataset.install === "1") toast(await invoke("install_backend", { store: id }));
      toast(await invoke("store_connect", { store: id }));
    } catch (e) {
      toast(String(e), true);
    } finally {
      state.busyStore = null;
      if (state.open) render({ keepFocus: true });
    }
  }

  async function installGe() {
    if (!invoke) {
      state.protonMessage = tr("wiz_proton_demo");
      render({ keepFocus: true });
      return;
    }
    state.protonBusy = true;
    state.protonMessage = tr("wiz_proton_installing");
    state.protonProgress = 0;
    render({ keepFocus: true });
    try {
      const msg = await invoke("install_ge_proton");
      state.protonMessage = msg || tr("wiz_proton_done", { tag: "GE-Proton" });
      toast(state.protonMessage);
    } catch (e) {
      state.protonMessage = tr("wiz_proton_failed", { error: String(e) });
      toast(state.protonMessage, true);
    } finally {
      state.protonBusy = false;
      state.protonProgress = null;
      state.runnersLoaded = false;
      await loadRunners();
      if (state.open) render({ keepFocus: true });
    }
  }

  async function setAutostart(enabled, input) {
    if (!invoke) {
      state.demoAutostart = enabled;
      toast(tr("wiz_autostart_demo"));
      return;
    }
    try {
      const val = !!(await invoke("autostart_set", { enabled }));
      state.autostart = val;
      input.checked = val;
      const a = document.getElementById("set-autostart");
      const b = document.getElementById("autostart-toggle");
      if (a) a.checked = val;
      if (b) b.checked = val;
    } catch (e) {
      input.checked = !!state.autostart;
      toast(tr("wiz_autostart_failed", { error: String(e) }), true);
    }
  }

  function openProfiles() {
    if (window.OmniPlayProfiles?.openPicker) {
      window.OmniPlayProfiles.openPicker();
      // Refresh the profile summary when the profiles overlay closes.
      const overlay = document.getElementById("profiles-overlay");
      if (overlay) {
        const observer = new MutationObserver(() => {
          if (overlay.hidden) {
            observer.disconnect();
            loadProfiles();
            if (state.open) root.querySelector("[data-open-profiles]")?.focus();
          }
        });
        observer.observe(overlay, { attributes: true, attributeFilter: ["hidden"] });
      }
    } else {
      toast(tr("wiz_profiles_demo"));
    }
  }

  function bind() {
    root.querySelectorAll("[data-goto]").forEach((b) => b.addEventListener("click", () => goTo(Number(b.dataset.goto))));
    root.querySelectorAll("[data-lang]").forEach((b) => b.addEventListener("click", () => setLanguage(b.dataset.lang)));
    root.querySelectorAll("[data-connect]").forEach((b) => b.addEventListener("click", () => connect(b)));
    root.querySelector("[data-rescan]")?.addEventListener("click", () => scan(true));
    root.querySelector("[data-install-ge]")?.addEventListener("click", installGe);
    root.querySelector("[data-open-profiles]")?.addEventListener("click", openProfiles);
    root.querySelector("[data-next]")?.addEventListener("click", next);
    root.querySelector("[data-skip-step]")?.addEventListener("click", next);
    root.querySelector("[data-back]")?.addEventListener("click", prev);
    root.querySelector("[data-skip-setup]")?.addEventListener("click", () => close(true));
    root.querySelector("#wizard-bp")?.addEventListener("change", (e) => {
      if (!!settings.bigPicture !== e.target.checked) toggleBigPicture(e.target.checked);
    });
    root.querySelector("#wizard-autostart")?.addEventListener("change", (e) => setAutostart(e.target.checked, e.target));
  }

  // ---- Open / close ---------------------------------------------------

  function profilesOverlayOpen() {
    const o = document.getElementById("profiles-overlay");
    return !!(o && !o.hidden);
  }

  function open(opts = {}) {
    state.fromSettings = !!opts.fromSettings;
    state.returnFocus = opts.fromSettings ? document.activeElement : null;
    state.steps = computeSteps();
    state.step = 0;
    state.open = true;
    root.classList.add("wizard-active");
    root.setAttribute("aria-modal", "true");
    root.hidden = false;
    render();
    scan(false);
    loadDevice();
    loadAutostart();
    loadProfiles();
    if (isLinux()) loadRunners();
  }

  // B / Esc / Backspace: previous step, or close on the first step.
  // Closing always remembers completion so the wizard never nags.
  function handleBack() {
    if (!state.open) return false;
    if (profilesOverlayOpen()) return false;
    prev();
    return true;
  }

  function maybeOpenFirstRun() {
    let done = false;
    try { done = !!localStorage.getItem(DONE_KEY); } catch { done = false; }
    if (done) return;
    // The legacy dialog may already be visible; take it over.
    const start = () => {
      if (profilesOverlayOpen()) {
        const overlay = document.getElementById("profiles-overlay");
        const observer = new MutationObserver(() => {
          if (!profilesOverlayOpen()) {
            observer.disconnect();
            start();
          }
        });
        observer.observe(overlay, { attributes: true, attributeFilter: ["hidden"] });
        return;
      }
      open();
    };
    start();
  }

  if (listen) {
    listen("store-auth", (event) => {
      const status = event.payload?.status;
      if (state.open && (status === "connected" || status === "error")) {
        setTimeout(() => { if (state.open) render({ keepFocus: true }); }, 400);
      }
    });
    listen("ge-proton-progress", (event) => {
      if (!state.open || !state.protonBusy) return;
      const p = event.payload || {};
      const pct = p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
      state.protonProgress = p.stage === "downloading" ? pct : 100;
      if (p.stage === "downloading") state.protonMessage = tr("wiz_proton_progress", { tag: p.tag || "GE-Proton", pct });
      const bar = root.querySelector(".wizard-card progress");
      if (bar) bar.value = state.protonProgress;
      const msg = root.querySelector(".wizard-card [role='status']");
      if (msg && p.stage === "downloading") msg.textContent = state.protonMessage;
    });
  }

  // Settings -> General entry to reopen the wizard.
  function addSettingsEntry() {
    const page = document.querySelector('.settings-page[data-page="general"]');
    if (!page || document.getElementById("wizard-settings-open")) return;
    const row = document.createElement("div");
    row.className = "setting-row wizard-settings-row";
    row.innerHTML = '<label>' + tx("wiz_settings_label") + '</label><button type="button" class="btn-ghost" id="wizard-settings-open">' +
      tx("wiz_settings_open") + '</button><p class="setting-hint">' + tx("wiz_settings_hint") + "</p>";
    page.appendChild(row);
    row.querySelector("button").addEventListener("click", () => {
      closeAllPanels();
      open({ fromSettings: true });
    });
  }
  addSettingsEntry();
  // Keep the Settings entry translated when the language changes.
  const langSelect = document.getElementById("set-language");
  langSelect?.addEventListener("change", () => {
    const row = document.getElementById("wizard-settings-open")?.parentElement;
    if (!row) return;
    row.querySelector("label").textContent = tr("wiz_settings_label");
    row.querySelector("button").textContent = tr("wiz_settings_open");
    row.querySelector(".setting-hint").textContent = tr("wiz_settings_hint");
  });

  window.OmniPlayWizard = {
    open: () => open({ fromSettings: true }),
    isOpen: () => state.open,
    handleBack,
    close: () => close(true),
  };

  maybeOpenFirstRun();
})();
