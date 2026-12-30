// OmniPlay local game streaming (Moonlight client + Sunshine host).
//
// Loaded after app.js and streaming-i18n.js.
// - Injects a "Stream from PC" shelf on Home (Big Picture & Desktop) for
//   streamable apps discovered from paired Moonlight hosts.
// - Intercepts playFocused() & renderHero() so pressing A / clicking a
//   streamable tile launches Moonlight directly with controller support.
// - Renders the full Moonlight & Sunshine management UI inside Console Hub
//   -> Streaming & WoL, including controller-accessible OSK input, PIN
//   pairing dialog, app listing, Wake-on-LAN, and opt-in Sunshine export.
(() => {
  const esc = (s) => escapeHtml(String(s == null ? "" : s));

  function tr(key, vars = {}) {
    return t("str_" + key).replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m));
  }
  const tx = (key, vars) => esc(tr(key, vars));

  // Register a clean visual identity for Moonlight stream tiles in app.js maps.
  if (typeof STORE_COLORS !== "undefined") STORE_COLORS.stream = "#0284c7";
  if (typeof STORE_LABELS !== "undefined") STORE_LABELS.stream = "Moonlight";

  const state = {
    overview: null,
    editingHost: null, // null | host draft object
    busyHostId: null,
    sunshinePreview: null,
    sunshineResult: "",
    sunshineIncludeOmniplay: true,
    sunshineOverride: "",
    pairModal: null, // { host, pin, status, done }
    pairOverlay: null,
  };

  async function refreshOverview(rerenderHome = true) {
    if (!invoke) return;
    try {
      state.overview = await invoke("streaming_overview");
      if (state.overview && state.overview.sunshine_apps_json_override && !state.sunshineOverride) {
        state.sunshineOverride = state.overview.sunshine_apps_json_override;
      }
      renderStreamingHub();
      if (rerenderHome && !openPanel()) render();
    } catch {
      /* keep previous overview */
    }
  }

  // ---- Home "Stream from PC" shelf & Big Picture launch --------------

  function streamAppToGameItem(app) {
    return {
      id: "stream:" + app.host_id + ":" + app.name,
      title: app.name,
      store: "stream",
      installed: true,
      isStreamApp: true,
      hostId: app.host_id,
      hostName: app.host_name,
      hostAddress: app.host_address,
      appName: app.name,
      developer: tr("ready_stream", { host: app.host_name }),
      note: app.host_name + " (" + app.host_address + ")",
      genres: [],
      categories: [],
    };
  }

  if (typeof homeRows === "function") {
    const baseHomeRows = homeRows;
    homeRows = function () {
      const rows = baseHomeRows();
      const apps = state.overview?.all_apps || [];
      if (!apps.length) return rows;
      const items = apps.map(streamAppToGameItem);
      const filtered = typeof searched === "function" ? searched(items) : items;
      if (!filtered.length) return rows;
      const shelf = { id: "stream-from-pc", title: tr("shelf_title"), items: filtered, stream: true };
      const at = rows.length && rows[0].id === "continue" ? 1 : 0;
      rows.splice(at, 0, shelf);
      return rows;
    };
  }

  if (typeof playFocused === "function") {
    const basePlayFocused = playFocused;
    playFocused = async function () {
      const item = typeof focusedItem === "function" ? focusedItem() : null;
      if (item && item.isStreamApp) {
        await launchStream(item.hostId, item.appName);
        return;
      }
      return basePlayFocused.apply(this, arguments);
    };
  }

  if (typeof renderHero === "function") {
    const baseRenderHero = renderHero;
    renderHero = function (item) {
      const res = baseRenderHero.apply(this, arguments);
      if (item && item.isStreamApp) {
        const playBtn = document.getElementById("hero-play");
        const statePill = document.getElementById("hero-state-pill");
        const chip = document.getElementById("hero-store");
        if (playBtn) playBtn.textContent = tr("btn_stream");
        if (statePill) {
          statePill.hidden = false;
          statePill.textContent = tr("ready_stream", { host: item.hostName });
        }
        if (chip) chip.textContent = tr("store_label");
      }
      return res;
    };
  }

  async function launchStream(hostId, appName) {
    if (!invoke) {
      toast("Demo mode: streaming " + appName + "…");
      return;
    }
    try {
      const msg = await invoke("streaming_launch", { hostId, appName });
      toast(msg);
    } catch (e) {
      toast(String(e));
    }
  }

  async function openExternal(url) {
    if (!invoke) {
      window.open(url, "_blank", "noopener,noreferrer");
      return;
    }
    try {
      await invoke("open_external_url", { url });
    } catch (e) {
      toast(String(e));
    }
  }

  // ---- Pair PIN modal ------------------------------------------------

  function ensurePairOverlay() {
    if (state.pairOverlay) return state.pairOverlay;
    const el = document.createElement("div");
    el.id = "streaming-pair-overlay";
    el.className = "str-pair-overlay";
    el.hidden = true;
    el.setAttribute("role", "dialog");
    el.setAttribute("aria-modal", "true");
    document.body.appendChild(el);
    state.pairOverlay = el;
    return el;
  }

  function renderPairModal() {
    const el = ensurePairOverlay();
    if (!state.pairModal) {
      el.hidden = true;
      el.innerHTML = "";
      return;
    }
    const { host, pin, status, done } = state.pairModal;
    const sunshineUrl = "https://" + host.address + ":47990";
    el.hidden = false;
    el.innerHTML = `
      <div class="str-pair-card">
        <h3>${tx("pair_title", { host: host.name })}</h3>
        <p>${tx("pair_step1")}</p>
        <div class="str-pin-code">${esc(pin)}</div>
        <p class="setting-hint">${tx("pair_step2", { url: sunshineUrl })}</p>
        <p class="str-pair-status">${esc(status)}</p>
        <div class="inline-actions" style="justify-content:center">
          <button id="str-pair-close" type="button" class="${done ? "btn-primary" : "btn-ghost"}">${tx(done ? "done" : "cancel")}</button>
        </div>
      </div>
    `;
    const btn = el.querySelector("#str-pair-close");
    if (btn) {
      btn.addEventListener("click", () => {
        state.pairModal = null;
        renderPairModal();
        renderStreamingHub();
      });
      requestAnimationFrame(() => btn.focus());
    }
  }

  async function startPairing(host) {
    if (!invoke) return;
    let pin = "0000";
    try {
      pin = await invoke("streaming_generate_pin");
    } catch {
      pin = String(Math.floor(1000 + Math.random() * 9000));
    }
    state.pairModal = { host, pin, status: tr("pair_waiting"), done: false };
    renderPairModal();
    try {
      const res = await invoke("streaming_pair_host", { hostId: host.id, pin });
      state.overview = res.overview;
      if (state.pairModal && state.pairModal.host.id === host.id) {
        state.pairModal.pin = res.pin || pin;
        state.pairModal.status = res.paired ? tr("pair_done") + " " + res.message : res.message;
        state.pairModal.done = true;
        renderPairModal();
      }
      if (res.paired) {
        await listHostApps(host.id, true);
      }
      renderStreamingHub();
    } catch (e) {
      if (state.pairModal && state.pairModal.host.id === host.id) {
        state.pairModal.status = String(e);
        state.pairModal.done = true;
        renderPairModal();
      }
    }
  }

  async function listHostApps(hostId, silent = false) {
    if (!invoke) return;
    state.busyHostId = hostId;
    renderStreamingHub();
    try {
      const res = await invoke("streaming_list_apps", { hostId });
      state.overview = res.overview;
      if (res.error) {
        if (!silent) toast(res.error);
      } else if (!silent) {
        toast(tr("apps_count", { n: res.apps.length }));
      }
    } catch (e) {
      if (!silent) toast(String(e));
    } finally {
      state.busyHostId = null;
      renderStreamingHub();
    }
  }

  // ---- On-screen keyboard integration for streaming text fields ------

  let oskTargetInputId = null;
  let oskPrevDoneLabel = "";

  function openFieldOsk(inputId) {
    const input = document.getElementById(inputId);
    if (!input) return;
    if (settings.oskEnabled === false) {
      input.focus();
      return;
    }
    const modal = document.getElementById("osk-modal");
    if (!modal) {
      input.focus();
      return;
    }
    oskTargetInputId = inputId;
    oskValue = input.value || "";
    oskRow = 0;
    oskCol = 0;
    modal.hidden = false;
    const done = document.getElementById("osk-done");
    if (done) {
      oskPrevDoneLabel = done.textContent;
      done.textContent = tr("done");
    }
    renderOsk();
  }

  if (typeof closeOsk === "function") {
    const baseCloseOsk = closeOsk;
    closeOsk = function (apply) {
      if (!oskTargetInputId) return baseCloseOsk.apply(this, arguments);
      const id = oskTargetInputId;
      oskTargetInputId = null;
      const modal = document.getElementById("osk-modal");
      if (modal) modal.hidden = true;
      const done = document.getElementById("osk-done");
      if (done) done.textContent = oskPrevDoneLabel;
      const input = document.getElementById(id);
      if (input) {
        if (apply) {
          input.value = oskValue;
          input.dispatchEvent(new Event("input", { bubbles: true }));
        }
        input.focus();
      }
    };
  }

  // ---- Hub UI rendering ----------------------------------------------

  function renderHostEditorHtml(draft) {
    return `
      <form id="str-host-form" class="str-form">
        <div class="inline-two">
          <div class="setting-row">
            <label for="str-f-name">${tx("host_name")}</label>
            <div class="str-input-row">
              <input id="str-f-name" type="text" value="${esc(draft.name || "")}" placeholder="${tx("host_name_ph")}">
              <button type="button" class="btn-ghost str-osk-btn" data-osk="str-f-name" aria-label="On-screen keyboard">${tx("osk_btn")}</button>
            </div>
          </div>
          <div class="setting-row">
            <label for="str-f-addr">${tx("host_addr")}</label>
            <div class="str-input-row">
              <input id="str-f-addr" type="text" value="${esc(draft.address || "")}" placeholder="${tx("host_addr_ph")}" required>
              <button type="button" class="btn-ghost str-osk-btn" data-osk="str-f-addr" aria-label="On-screen keyboard">${tx("osk_btn")}</button>
            </div>
          </div>
        </div>
        <div class="inline-two">
          <div class="setting-row">
            <label for="str-f-mac">${tx("host_mac")}</label>
            <div class="str-input-row">
              <input id="str-f-mac" type="text" value="${esc(draft.mac || "")}" placeholder="${tx("host_mac_ph")}">
              <button type="button" class="btn-ghost str-osk-btn" data-osk="str-f-mac" aria-label="On-screen keyboard">${tx("osk_btn")}</button>
            </div>
          </div>
          <div class="setting-row">
            <label for="str-f-quality">${tx("quality")}</label>
            <select id="str-f-quality">
              <option value="saver" ${draft.quality === "saver" ? "selected" : ""}>${tx("q_saver")}</option>
              <option value="balanced" ${!draft.quality || draft.quality === "balanced" ? "selected" : ""}>${tx("q_balanced")}</option>
              <option value="max" ${draft.quality === "max" ? "selected" : ""}>${tx("q_max")}</option>
            </select>
          </div>
        </div>
        <div class="inline-two">
          <div class="setting-row">
            <label for="str-f-res">${tx("resolution")}</label>
            <select id="str-f-res">
              <option value="" ${!draft.resolution ? "selected" : ""}>${tx("res_auto")}</option>
              <option value="720p" ${draft.resolution === "720p" ? "selected" : ""}>720p</option>
              <option value="1080p" ${draft.resolution === "1080p" ? "selected" : ""}>1080p</option>
              <option value="1440p" ${draft.resolution === "1440p" ? "selected" : ""}>1440p</option>
              <option value="4k" ${draft.resolution === "4k" ? "selected" : ""}>4K</option>
            </select>
          </div>
          <div class="setting-row">
            <label for="str-f-fps">${tx("fps")}</label>
            <select id="str-f-fps">
              <option value="" ${!draft.fps ? "selected" : ""}>${tx("res_auto")}</option>
              <option value="30" ${draft.fps === 30 ? "selected" : ""}>30 fps</option>
              <option value="60" ${draft.fps === 60 ? "selected" : ""}>60 fps</option>
              <option value="90" ${draft.fps === 90 ? "selected" : ""}>90 fps</option>
              <option value="120" ${draft.fps === 120 ? "selected" : ""}>120 fps</option>
            </select>
          </div>
        </div>
        <div class="setting-row">
          <label for="str-f-bitrate">${tx("bitrate")}</label>
          <input id="str-f-bitrate" type="number" min="1000" max="150000" step="1000" value="${esc(draft.bitrate_kbps || "")}" placeholder="25000">
        </div>
        <div class="str-checks">
          <label><input id="str-f-fullscreen" type="checkbox" ${draft.fullscreen !== false ? "checked" : ""}> ${tx("fullscreen")}</label>
          <label><input id="str-f-audio-host" type="checkbox" ${draft.audio_on_host ? "checked" : ""}> ${tx("audio_host")}</label>
        </div>
        <div class="inline-actions">
          <button type="submit" class="btn-primary">${tx("save_host")}</button>
          <button id="str-f-cancel" type="button" class="btn-ghost">${tx("cancel")}</button>
        </div>
      </form>
    `;
  }

  function renderStreamingHub() {
    const root = document.getElementById("streaming-root");
    if (!root) return;
    const ov = state.overview || {
      moonlight: { installed: false, kind: "none", command: null, download_url: "https://moonlight-stream.org/" },
      sunshine: { installed: false, kind: "none", apps_json_path: null, apps_json_exists: false, download_url: "https://github.com/LizardByte/Sunshine/releases" },
      hosts: [],
      all_apps: [],
    };

    const moonBadge = ov.moonlight.installed
      ? `<span class="str-badge ok">● ${ov.moonlight.kind === "flatpak" ? tx("detected_flatpak") : tx("detected_native", { path: ov.moonlight.command || "moonlight" })}</span>`
      : `<span class="str-badge warn">● ${tx("not_detected")}</span>`;

    const sunBadge = ov.sunshine.installed
      ? `<span class="str-badge ok">● ${tx("sunshine_detected")}${ov.sunshine.apps_json_path ? " — " + esc(ov.sunshine.apps_json_path) : ""}</span>`
      : `<span class="str-badge warn">● ${tx("sunshine_missing")}</span>`;

    const hostsHtml = ov.hosts.length
      ? `<div class="str-hosts-grid">${ov.hosts.map((h) => {
          const busy = state.busyHostId === h.id;
          const pairBadge = h.paired
            ? `<span class="str-badge ok">${tx("paired")}</span>`
            : `<span class="str-badge warn">${tx("unpaired")}</span>`;
          const appsHtml = h.apps && h.apps.length
            ? `<div class="str-apps-list">${h.apps.map((a) =>
                `<button type="button" class="str-app-chip" data-stream-host="${esc(h.id)}" data-stream-app="${esc(a.name)}">▶ ${esc(a.name)}</button>`
              ).join("")}</div>`
            : `<p class="setting-hint">${tx("apps_none")}</p>`;
          return `
            <div class="str-host-card">
              <div class="str-host-top">
                <div>
                  <h4 class="str-host-title">${esc(h.name)}</h4>
                  <div class="str-host-meta">${esc(h.address)}${h.mac ? " • WoL " + esc(h.mac) : ""}</div>
                </div>
                ${pairBadge}
              </div>
              <div class="str-host-actions">
                <button type="button" class="btn-primary" data-act="list" data-id="${esc(h.id)}" ${busy || !ov.moonlight.installed ? "disabled" : ""}>${busy ? "…" : tx("refresh_apps")}</button>
                <button type="button" class="btn-ghost" data-act="pair" data-id="${esc(h.id)}" ${!ov.moonlight.installed ? "disabled" : ""}>${tx("pair")}</button>
                <button type="button" class="btn-ghost" data-act="desktop" data-id="${esc(h.id)}" ${!ov.moonlight.installed ? "disabled" : ""}>${tx("stream_desktop")}</button>
                ${h.mac ? `<button type="button" class="btn-ghost" data-act="wake" data-id="${esc(h.id)}">${tx("wake")}</button>` : ""}
                <button type="button" class="btn-ghost" data-act="edit" data-id="${esc(h.id)}">${tx("edit_host")}</button>
                <button type="button" class="btn-ghost" data-act="delete" data-id="${esc(h.id)}">${tx("delete_host")}</button>
              </div>
              ${appsHtml}
            </div>
          `;
        }).join("")}</div>`
      : `<p class="setting-hint">${tx("no_hosts")}</p>`;

    const previewHtml = state.sunshinePreview
      ? `<div class="str-preview-box">${tx("preview_summary", {
          exported: state.sunshinePreview.entries_to_export.length,
          existing: state.sunshinePreview.existing_user_apps,
          total: state.sunshinePreview.total_after_export,
          path: state.sunshinePreview.apps_json_path || "(not set)",
        })}</div>`
      : "";

    const resultHtml = state.sunshineResult
      ? `<div class="str-preview-box">${esc(state.sunshineResult)}</div>`
      : "";

    root.innerHTML = `
      <div class="str-stack">
        <div class="panel-card">
          <div class="str-head-bar">
            <div>
              <h3>${tx("hub_title")}</h3>
              <p class="setting-hint">${tx("hub_sub")}</p>
            </div>
            <button id="str-refresh-btn" type="button" class="btn-ghost">${tx("refresh_all")}</button>
          </div>
          <div class="str-status-row">
            <div>
              <strong>${tx("client_heading")}:</strong> ${moonBadge}
            </div>
            ${!ov.moonlight.installed
              ? `<button id="str-dl-moonlight" type="button" class="btn-primary">${tx("download_moonlight")}</button>`
              : ""}
          </div>
        </div>

        <div class="panel-card">
          <div class="str-head-bar">
            <h3>${tx("hosts_heading")}</h3>
            <button id="str-add-host" type="button" class="btn-primary">${tx("add_host")}</button>
          </div>
          ${state.editingHost ? renderHostEditorHtml(state.editingHost) : ""}
          ${hostsHtml}
        </div>

        <div class="panel-card">
          <div class="str-head-bar">
            <div>
              <h3>${tx("host_heading")}</h3>
              <p class="setting-hint">${tx("host_sub")}</p>
            </div>
            ${!ov.sunshine.installed
              ? `<button id="str-dl-sunshine" type="button" class="btn-ghost">${tx("download_sunshine")}</button>`
              : ""}
          </div>
          <div class="str-status-row" style="margin-bottom:0.75rem">${sunBadge}</div>
          <div class="setting-row">
            <label for="str-sun-path">${tx("apps_json_label")}</label>
            <div class="str-input-row">
              <input id="str-sun-path" type="text" value="${esc(state.sunshineOverride || ov.sunshine.apps_json_path || "")}" placeholder="/home/user/.config/sunshine/apps.json">
              <button type="button" class="btn-ghost str-osk-btn" data-osk="str-sun-path" aria-label="On-screen keyboard">${tx("osk_btn")}</button>
            </div>
          </div>
          <div class="str-checks" style="margin:0.65rem 0">
            <label><input id="str-sun-include-op" type="checkbox" ${state.sunshineIncludeOmniplay ? "checked" : ""}> ${tx("include_omniplay")}</label>
          </div>
          <div class="inline-actions">
            <button id="str-sun-preview" type="button" class="btn-ghost">${tx("preview_export")}</button>
            <button id="str-sun-export" type="button" class="btn-primary">${tx("run_export")}</button>
            <button id="str-sun-clean" type="button" class="btn-ghost">${tx("clean_export")}</button>
          </div>
          ${previewHtml}
          ${resultHtml}
        </div>
      </div>
    `;

    // Bind events
    root.querySelector("#str-refresh-btn")?.addEventListener("click", () => refreshOverview(true));
    root.querySelector("#str-dl-moonlight")?.addEventListener("click", () => openExternal(ov.moonlight.download_url));
    root.querySelector("#str-dl-sunshine")?.addEventListener("click", () => openExternal(ov.sunshine.download_url));
    root.querySelector("#str-add-host")?.addEventListener("click", () => {
      state.editingHost = { id: null, name: "", address: "", mac: "", quality: "balanced", fullscreen: true, audio_on_host: false };
      renderStreamingHub();
      root.querySelector("#str-f-name")?.focus();
    });

    root.querySelectorAll("[data-osk]").forEach((btn) => {
      btn.addEventListener("click", () => openFieldOsk(btn.dataset.osk));
    });

    const form = root.querySelector("#str-host-form");
    if (form) {
      form.addEventListener("submit", async (e) => {
        e.preventDefault();
        if (!invoke) return;
        const fpsVal = root.querySelector("#str-f-fps")?.value;
        const brVal = root.querySelector("#str-f-bitrate")?.value;
        const payload = {
          id: state.editingHost.id || null,
          name: root.querySelector("#str-f-name")?.value.trim() || "",
          address: root.querySelector("#str-f-addr")?.value.trim() || "",
          mac: root.querySelector("#str-f-mac")?.value.trim() || null,
          quality: root.querySelector("#str-f-quality")?.value || "balanced",
          resolution: root.querySelector("#str-f-res")?.value || null,
          fps: fpsVal ? Number(fpsVal) : null,
          bitrate_kbps: brVal ? Number(brVal) : null,
          fullscreen: !!root.querySelector("#str-f-fullscreen")?.checked,
          audio_on_host: !!root.querySelector("#str-f-audio-host")?.checked,
        };
        try {
          state.overview = await invoke("streaming_save_host", { host: payload });
          state.editingHost = null;
          renderStreamingHub();
          toast(tr("save_host") + " ✓");
        } catch (err) {
          toast(String(err));
        }
      });
      root.querySelector("#str-f-cancel")?.addEventListener("click", () => {
        state.editingHost = null;
        renderStreamingHub();
      });
    }

    root.querySelectorAll("[data-stream-host]").forEach((btn) => {
      btn.addEventListener("click", () => launchStream(btn.dataset.streamHost, btn.dataset.streamApp));
    });

    root.querySelectorAll("[data-act]").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const act = btn.dataset.act;
        const id = btn.dataset.id;
        const host = (state.overview?.hosts || []).find((h) => h.id === id);
        if (!host) return;
        if (act === "pair") {
          await startPairing(host);
        } else if (act === "list") {
          await listHostApps(host.id, false);
        } else if (act === "desktop") {
          await launchStream(host.id, "Desktop");
        } else if (act === "wake") {
          try {
            toast(await invoke("streaming_wake_host", { hostId: host.id }));
          } catch (e) {
            toast(String(e));
          }
        } else if (act === "edit") {
          state.editingHost = { ...host };
          renderStreamingHub();
        } else if (act === "delete") {
          try {
            state.overview = await invoke("streaming_delete_host", { hostId: host.id });
            renderStreamingHub();
          } catch (e) {
            toast(String(e));
          }
        }
      });
    });

    root.querySelector("#str-sun-path")?.addEventListener("input", (e) => {
      state.sunshineOverride = e.target.value;
    });
    root.querySelector("#str-sun-include-op")?.addEventListener("change", (e) => {
      state.sunshineIncludeOmniplay = !!e.target.checked;
    });

    root.querySelector("#str-sun-preview")?.addEventListener("click", async () => {
      if (!invoke) return;
      try {
        state.sunshinePreview = await invoke("streaming_sunshine_preview", {
          includeOmniplay: state.sunshineIncludeOmniplay,
          appsJsonOverride: state.sunshineOverride.trim() || null,
        });
        state.sunshineResult = "";
        renderStreamingHub();
      } catch (e) {
        toast(String(e));
      }
    });

    root.querySelector("#str-sun-export")?.addEventListener("click", async () => {
      if (!invoke) return;
      try {
        const rep = await invoke("streaming_sunshine_export", {
          includeOmniplay: state.sunshineIncludeOmniplay,
          appsJsonOverride: state.sunshineOverride.trim() || null,
        });
        state.sunshinePreview = null;
        state.sunshineResult = rep.backup_path
          ? tr("export_done", {
              exported: rep.exported_count,
              existing: rep.preserved_existing_count,
              backup: rep.backup_path,
            })
          : tr("export_done_nobak", {
              exported: rep.exported_count,
              existing: rep.preserved_existing_count,
            });
        toast(state.sunshineResult);
        renderStreamingHub();
      } catch (e) {
        toast(String(e));
      }
    });

    root.querySelector("#str-sun-clean")?.addEventListener("click", async () => {
      if (!invoke) return;
      try {
        const rep = await invoke("streaming_sunshine_clean", {
          appsJsonOverride: state.sunshineOverride.trim() || null,
        });
        state.sunshinePreview = null;
        state.sunshineResult = tr("clean_done", { existing: rep.preserved_existing_count });
        toast(state.sunshineResult);
        renderStreamingHub();
      } catch (e) {
        toast(String(e));
      }
    });
  }

  // Hook hub tab switching so opening Streaming refreshes detection + hosts.
  if (typeof switchHubTab === "function") {
    const baseSwitchHubTab = switchHubTab;
    switchHubTab = function (tab) {
      const r = baseSwitchHubTab.apply(this, arguments);
      if (tab === "streaming") refreshOverview(false);
      return r;
    };
  }

  // Hook back() and OVERLAY_IDS for the Pair PIN modal.
  if (typeof OVERLAY_IDS !== "undefined" && Array.isArray(OVERLAY_IDS)) {
    OVERLAY_IDS.unshift("streaming-pair-overlay");
  }
  if (typeof back === "function") {
    const baseBack = back;
    back = function () {
      if (state.pairModal) {
        state.pairModal = null;
        renderPairModal();
        return;
      }
      return baseBack.apply(this, arguments);
    };
  }

  if (typeof applyI18n === "function") {
    const baseApplyI18n = applyI18n;
    applyI18n = function () {
      const r = baseApplyI18n.apply(this, arguments);
      renderStreamingHub();
      if (state.pairModal) renderPairModal();
      return r;
    };
  }

  window.OmniPlayStreaming = { refresh: refreshOverview, launch: launchStream };

  renderStreamingHub();
  refreshOverview(true);
})();
