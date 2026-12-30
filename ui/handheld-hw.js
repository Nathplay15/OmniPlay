// Modular frontend for handheld hardware control:
// - Quick Menu per-watt APU TDP slider, presets, safety options, restore default
// - Per-game custom TDP in Game Settings
// - Back paddles (M1/M2) & gyro detection status + opt-in Gyro Aim editor
//   in both Global and Per-Game Controller Remapping.
(() => {
  const invokeFn =
    typeof invoke === "function"
      ? invoke
      : window.__TAURI__?.core?.invoke || window.__TAURI_INTERNALS__?.invoke || null;

  function tr(key, vars) {
    let s = typeof t === "function" ? t(key) : key;
    if (s === key && typeof I18N_EXTRA !== "undefined" && I18N_EXTRA.en?.[key]) {
      s = I18N_EXTRA.en[key];
    }
    if (vars) {
      for (const [k, v] of Object.entries(vars)) {
        s = s.replaceAll(`{${k}}`, String(v));
      }
    }
    return s;
  }

  function esc(str) {
    return typeof escapeHtml === "function"
      ? escapeHtml(String(str ?? ""))
      : String(str ?? "")
          .replaceAll("&", "&amp;")
          .replaceAll("<", "&lt;")
          .replaceAll(">", "&gt;")
          .replaceAll('"', "&quot;");
  }

  function showToast(msg, isError) {
    if (typeof toast === "function") toast(msg, !!isError);
  }

  function defaultGyro() {
    return {
      enabled: false,
      mode: "off",
      activation: "left-trigger",
      sensitivity: 1.0,
      deadzone: 0.05,
      invert_x: false,
      invert_y: false,
      smoothing: 0.2,
    };
  }

  function normalizeGyro(raw) {
    const base = defaultGyro();
    if (!raw || typeof raw !== "object") return base;
    const validModes = ["off", "mouse", "right-stick", "left-stick"];
    const validActs = ["left-trigger", "right-trigger", "back1", "back2", "always-on"];
    let mode = validModes.includes(raw.mode) ? raw.mode : base.mode;
    const enabled = !!raw.enabled && (mode !== "off" || !!raw.enabled);
    if (enabled && mode === "off") mode = "mouse";
    const sensNum = Number(raw.sensitivity);
    const dzNum = Number(raw.deadzone);
    const smNum = Number(raw.smoothing);
    return {
      enabled: enabled && mode !== "off",
      mode,
      activation: validActs.includes(raw.activation) ? raw.activation : base.activation,
      sensitivity: Number.isFinite(sensNum)
        ? Math.round(Math.max(0.1, Math.min(5.0, sensNum)) * 100) / 100
        : base.sensitivity,
      deadzone: Number.isFinite(dzNum)
        ? Math.round(Math.max(0, Math.min(0.5, dzNum)) * 100) / 100
        : base.deadzone,
      invert_x: !!raw.invert_x,
      invert_y: !!raw.invert_y,
      smoothing: Number.isFinite(smNum)
        ? Math.round(Math.max(0, Math.min(0.9, smNum)) * 100) / 100
        : base.smoothing,
    };
  }

  let hwStatus = null;
  let tdpDebounce = null;
  const gyroChangeCallbacks = { global: null, game: null };

  function backendLabel(kind) {
    return tr(`hw_backend_${kind || "unsupported"}`);
  }

  function inputBackendLabel(kind) {
    return tr(`hw_input_backend_${kind || "none"}`);
  }

  // ---- 1. Quick Menu Per-Watt TDP Card ------------------------------------

  function mountQuickMenuTdp() {
    const powerRow = document.querySelector("#quick-panel .quick-power-row");
    if (!powerRow || document.getElementById("hw-tdp-card")) return;

    const card = document.createElement("div");
    card.id = "hw-tdp-card";
    card.className = "hw-tdp-card";
    card.innerHTML = `
      <div class="hw-tdp-head">
        <span class="tele-label" id="hw-tdp-title">${esc(tr("hw_tdp_title"))}</span>
        <span id="hw-tdp-backend-badge" class="hw-badge">—</span>
      </div>
      <div class="hw-tdp-toggle-row">
        <label>
          <input id="hw-tdp-enable" type="checkbox">
          <span>${esc(tr("hw_tdp_enable"))}</span>
        </label>
        <strong id="hw-tdp-val">—</strong>
      </div>
      <div id="hw-tdp-controls" hidden>
        <div class="hw-tdp-slider-row">
          <button id="hw-tdp-dec" type="button" class="btn-ghost hw-step-btn" aria-label="Decrease TDP">−</button>
          <input id="hw-tdp-slider" type="range" min="7" max="30" step="1" value="17" aria-label="APU TDP in watts">
          <button id="hw-tdp-inc" type="button" class="btn-ghost hw-step-btn" aria-label="Increase TDP">+</button>
        </div>
        <div id="hw-tdp-presets" class="hw-tdp-presets" role="group" aria-label="TDP presets"></div>
        <div class="hw-tdp-options">
          <label>
            <input id="hw-tdp-yield" type="checkbox" checked>
            <span>${esc(tr("hw_tdp_yield"))}</span>
          </label>
          <label>
            <input id="hw-tdp-battery-turbo" type="checkbox">
            <span id="hw-tdp-battery-turbo-lbl">${esc(tr("hw_tdp_battery_turbo", { w: 25 }))}</span>
          </label>
          <label>
            <input id="hw-tdp-restore-exit" type="checkbox" checked>
            <span>${esc(tr("hw_tdp_restore_exit"))}</span>
          </label>
        </div>
        <div class="hw-tdp-actions">
          <button id="hw-tdp-restore" type="button" class="btn-ghost quick-mini-btn">${esc(tr("hw_tdp_restore"))}</button>
          <span id="hw-tdp-ppt-readout" class="setting-hint"></span>
        </div>
      </div>
      <p id="hw-tdp-hint" class="setting-hint"></p>
    `;
    powerRow.insertAdjacentElement("afterend", card);

    const enableEl = document.getElementById("hw-tdp-enable");
    const sliderEl = document.getElementById("hw-tdp-slider");
    const decBtn = document.getElementById("hw-tdp-dec");
    const incBtn = document.getElementById("hw-tdp-inc");
    const restoreBtn = document.getElementById("hw-tdp-restore");
    const yieldEl = document.getElementById("hw-tdp-yield");
    const battTurboEl = document.getElementById("hw-tdp-battery-turbo");
    const restoreExitEl = document.getElementById("hw-tdp-restore-exit");

    async function saveHwConfig() {
      const nextCfg = {
        custom_tdp_enabled: !!enableEl?.checked,
        manual_tdp_watts: hwStatus?.config?.manual_tdp_watts ?? null,
        allow_turbo_on_battery: !!battTurboEl?.checked,
        yield_to_external_manager: !!yieldEl?.checked,
        restore_default_on_exit: !!restoreExitEl?.checked,
      };
      if (!invokeFn) {
        if (hwStatus) hwStatus.config = nextCfg;
        renderHwStatus();
        return;
      }
      try {
        hwStatus = await invokeFn("handheld_set_hw_config", { config: nextCfg });
        renderHwStatus();
      } catch (e) {
        showToast(String(e), true);
      }
    }

    function scheduleApplyTdp(watts) {
      const valEl = document.getElementById("hw-tdp-val");
      if (valEl) valEl.textContent = tr("hw_tdp_watts", { w: watts });
      if (tdpDebounce) clearTimeout(tdpDebounce);
      tdpDebounce = setTimeout(async () => {
        if (!invokeFn) {
          if (hwStatus) hwStatus.current_tdp_watts = watts;
          renderHwStatus();
          return;
        }
        try {
          hwStatus = await invokeFn("handheld_set_tdp", { watts });
          renderHwStatus();
          showToast(
            tr("hw_tdp_applied", {
              w: hwStatus.current_tdp_watts ?? watts,
              backend: backendLabel(hwStatus.tdp_backend),
            })
          );
        } catch (e) {
          showToast(String(e), true);
          await refreshHwStatus();
        }
      }, 180);
    }

    enableEl?.addEventListener("change", saveHwConfig);
    yieldEl?.addEventListener("change", saveHwConfig);
    battTurboEl?.addEventListener("change", saveHwConfig);
    restoreExitEl?.addEventListener("change", saveHwConfig);

    sliderEl?.addEventListener("input", () => {
      const w = Number(sliderEl.value);
      if (Number.isFinite(w)) scheduleApplyTdp(w);
    });

    decBtn?.addEventListener("click", () => {
      if (!sliderEl || sliderEl.disabled) return;
      const next = Math.max(Number(sliderEl.min), Number(sliderEl.value) - 1);
      sliderEl.value = String(next);
      scheduleApplyTdp(next);
    });

    incBtn?.addEventListener("click", () => {
      if (!sliderEl || sliderEl.disabled) return;
      const next = Math.min(Number(sliderEl.max), Number(sliderEl.value) + 1);
      sliderEl.value = String(next);
      scheduleApplyTdp(next);
    });

    restoreBtn?.addEventListener("click", async () => {
      if (!invokeFn) return;
      try {
        hwStatus = await invokeFn("handheld_restore_tdp");
        renderHwStatus();
        showToast(tr("hw_tdp_restored"));
      } catch (e) {
        showToast(String(e), true);
      }
    });
  }

  // ---- 2. Per-Game TDP Input in Game Settings -----------------------------

  function mountGameSettingsTdp() {
    const perfSel = document.getElementById("settings-perf-profile");
    if (!perfSel || document.getElementById("settings-tdp-watts")) return;
    const perfRow = perfSel.closest(".setting-row");
    if (!perfRow) return;

    const row = document.createElement("div");
    row.className = "setting-row";
    row.id = "settings-tdp-row";
    row.innerHTML = `
      <label for="settings-tdp-watts">${esc(tr("hw_tdp_game_label"))}</label>
      <input id="settings-tdp-watts" type="number" min="3" max="35" step="1" placeholder="${esc(tr("hw_tdp_auto"))}">
      <p id="settings-tdp-hint" class="setting-hint">${esc(tr("hw_tdp_game_hint", { min: 7, max: 30 }))}</p>
    `;
    perfRow.insertAdjacentElement("afterend", row);
  }

  // ---- 3. Back Paddles & Gyro Status + Gyro Editor ------------------------

  function mountGyroSection(containerId, scope) {
    const container = document.getElementById(containerId);
    if (!container || document.getElementById(`hw-gyro-box-${scope}`)) return;

    const box = document.createElement("div");
    box.id = `hw-gyro-box-${scope}`;
    box.className = "hw-gyro-box";
    box.innerHTML = `
      <div class="hw-gyro-head">
        <strong>${esc(tr("hw_input_title"))}</strong>
        <span id="hw-input-backend-${scope}" class="hw-badge">—</span>
      </div>
      <div id="hw-input-status-${scope}" class="hw-input-status"></div>
      <p id="hw-input-hint-${scope}" class="setting-hint"></p>
      <div class="hw-gyro-head" style="margin-top:10px;">
        <label>
          <input id="hw-gyro-enable-${scope}" type="checkbox">
          <strong>${esc(tr("hw_gyro_section"))}</strong>
        </label>
      </div>
      <div id="hw-gyro-fields-${scope}" hidden>
        <div class="hw-gyro-grid">
          <div class="hw-gyro-field">
            <label for="hw-gyro-mode-${scope}">${esc(tr("hw_gyro_mode"))}</label>
            <select id="hw-gyro-mode-${scope}">
              <option value="off">${esc(tr("hw_gyro_mode_off"))}</option>
              <option value="mouse">${esc(tr("hw_gyro_mode_mouse"))}</option>
              <option value="right-stick">${esc(tr("hw_gyro_mode_right_stick"))}</option>
              <option value="left-stick">${esc(tr("hw_gyro_mode_left_stick"))}</option>
            </select>
          </div>
          <div class="hw-gyro-field">
            <label for="hw-gyro-act-${scope}">${esc(tr("hw_gyro_activation"))}</label>
            <select id="hw-gyro-act-${scope}">
              <option value="left-trigger">${esc(tr("hw_gyro_act_lt"))}</option>
              <option value="right-trigger">${esc(tr("hw_gyro_act_rt"))}</option>
              <option value="back1">${esc(tr("hw_gyro_act_back1"))}</option>
              <option value="back2">${esc(tr("hw_gyro_act_back2"))}</option>
              <option value="always-on">${esc(tr("hw_gyro_act_always"))}</option>
            </select>
          </div>
          <div class="hw-gyro-field">
            <label for="hw-gyro-sens-${scope}">${esc(tr("hw_gyro_sens"))}: <strong id="hw-gyro-sens-val-${scope}">1.00×</strong></label>
            <input id="hw-gyro-sens-${scope}" type="range" min="0.1" max="5.0" step="0.05" value="1.0">
          </div>
          <div class="hw-gyro-field">
            <label for="hw-gyro-dz-${scope}">${esc(tr("hw_gyro_deadzone"))}: <strong id="hw-gyro-dz-val-${scope}">0.05</strong></label>
            <input id="hw-gyro-dz-${scope}" type="range" min="0" max="0.5" step="0.01" value="0.05">
          </div>
        </div>
        <div class="hw-gyro-checks">
          <label><input id="hw-gyro-invx-${scope}" type="checkbox"> <span>${esc(tr("hw_gyro_invert_x"))}</span></label>
          <label><input id="hw-gyro-invy-${scope}" type="checkbox"> <span>${esc(tr("hw_gyro_invert_y"))}</span></label>
        </div>
      </div>
    `;
    container.appendChild(box);

    const notify = () => {
      const g = readGyroEditor(scope);
      const fields = document.getElementById(`hw-gyro-fields-${scope}`);
      if (fields) fields.hidden = !document.getElementById(`hw-gyro-enable-${scope}`)?.checked;
      const sensVal = document.getElementById(`hw-gyro-sens-val-${scope}`);
      if (sensVal) sensVal.textContent = `${g.sensitivity.toFixed(2)}×`;
      const dzVal = document.getElementById(`hw-gyro-dz-val-${scope}`);
      if (dzVal) dzVal.textContent = g.deadzone.toFixed(2);
      if (typeof gyroChangeCallbacks[scope] === "function") {
        gyroChangeCallbacks[scope](g);
      }
    };

    const en = document.getElementById(`hw-gyro-enable-${scope}`);
    const mode = document.getElementById(`hw-gyro-mode-${scope}`);
    en?.addEventListener("change", () => {
      if (en.checked && mode && mode.value === "off") mode.value = "mouse";
      notify();
    });
    for (const id of ["mode", "act", "sens", "dz", "invx", "invy"]) {
      const el = document.getElementById(`hw-gyro-${id}-${scope}`);
      el?.addEventListener(id === "sens" || id === "dz" ? "input" : "change", notify);
    }
  }

  function syncGyroEditor(scope, rawGyro) {
    const g = normalizeGyro(rawGyro);
    const setVal = (id, v) => {
      const el = document.getElementById(`hw-gyro-${id}-${scope}`);
      if (el) el.value = String(v);
    };
    const setChk = (id, v) => {
      const el = document.getElementById(`hw-gyro-${id}-${scope}`);
      if (el) el.checked = !!v;
    };
    setChk("enable", g.enabled);
    setVal("mode", g.mode);
    setVal("act", g.activation);
    setVal("sens", g.sensitivity);
    setVal("dz", g.deadzone);
    setChk("invx", g.invert_x);
    setChk("invy", g.invert_y);
    const fields = document.getElementById(`hw-gyro-fields-${scope}`);
    if (fields) fields.hidden = !g.enabled;
    const sensVal = document.getElementById(`hw-gyro-sens-val-${scope}`);
    if (sensVal) sensVal.textContent = `${g.sensitivity.toFixed(2)}×`;
    const dzVal = document.getElementById(`hw-gyro-dz-val-${scope}`);
    if (dzVal) dzVal.textContent = g.deadzone.toFixed(2);
  }

  function readGyroEditor(scope) {
    const en = !!document.getElementById(`hw-gyro-enable-${scope}`)?.checked;
    const mode = document.getElementById(`hw-gyro-mode-${scope}`)?.value || "off";
    const activation = document.getElementById(`hw-gyro-act-${scope}`)?.value || "left-trigger";
    const sensitivity = Number(document.getElementById(`hw-gyro-sens-${scope}`)?.value || 1.0);
    const deadzone = Number(document.getElementById(`hw-gyro-dz-${scope}`)?.value || 0.05);
    const invert_x = !!document.getElementById(`hw-gyro-invx-${scope}`)?.checked;
    const invert_y = !!document.getElementById(`hw-gyro-invy-${scope}`)?.checked;
    return normalizeGyro({
      enabled: en,
      mode: en && mode === "off" ? "mouse" : mode,
      activation,
      sensitivity,
      deadzone,
      invert_x,
      invert_y,
      smoothing: 0.2,
    });
  }

  // ---- Render status into all mounted UI sections -------------------------

  function renderHwStatus() {
    const st = hwStatus;
    if (!st) return;

    const card = document.getElementById("hw-tdp-card");
    if (card) {
      const limits = st.tdp_limits;
      const badge = document.getElementById("hw-tdp-backend-badge");
      if (badge) {
        badge.textContent = backendLabel(st.tdp_backend);
        badge.classList.toggle("warn", !!st.needs_elevation || st.tdp_backend === "external_manager");
      }

      const enableEl = document.getElementById("hw-tdp-enable");
      const controlsEl = document.getElementById("hw-tdp-controls");
      const sliderEl = document.getElementById("hw-tdp-slider");
      const valEl = document.getElementById("hw-tdp-val");
      const hintEl = document.getElementById("hw-tdp-hint");
      const pptEl = document.getElementById("hw-tdp-ppt-readout");
      const yieldEl = document.getElementById("hw-tdp-yield");
      const battTurboEl = document.getElementById("hw-tdp-battery-turbo");
      const battTurboLbl = document.getElementById("hw-tdp-battery-turbo-lbl");
      const restoreExitEl = document.getElementById("hw-tdp-restore-exit");

      if (enableEl) {
        enableEl.checked = !!st.config?.custom_tdp_enabled;
        enableEl.disabled = !limits;
      }
      if (yieldEl) yieldEl.checked = st.config?.yield_to_external_manager !== false;
      if (battTurboEl) battTurboEl.checked = !!st.config?.allow_turbo_on_battery;
      if (restoreExitEl) restoreExitEl.checked = st.config?.restore_default_on_exit !== false;

      if (limits) {
        const effMax =
          st.on_battery && !st.config?.allow_turbo_on_battery
            ? limits.battery_max_watts
            : limits.max_watts;
        const cur = st.current_tdp_watts ?? limits.default_watts;
        if (sliderEl) {
          sliderEl.min = String(limits.min_watts);
          sliderEl.max = String(effMax);
          sliderEl.value = String(Math.min(effMax, Math.max(limits.min_watts, cur)));
          sliderEl.disabled = !st.tdp_writable || !st.config?.custom_tdp_enabled;
        }
        if (valEl) valEl.textContent = tr("hw_tdp_watts", { w: cur });
        if (battTurboLbl) {
          battTurboLbl.textContent = tr("hw_tdp_battery_turbo", { w: limits.battery_max_watts });
        }
        if (controlsEl) controlsEl.hidden = !st.config?.custom_tdp_enabled;

        const presetsWrap = document.getElementById("hw-tdp-presets");
        if (presetsWrap) {
          presetsWrap.innerHTML = (limits.presets || [])
            .filter((w) => w <= effMax)
            .map(
              (w) =>
                `<button type="button" class="hw-preset-btn${cur === w ? " active" : ""}" data-watts="${w}" ${
                  !st.tdp_writable ? "disabled" : ""
                }>${esc(tr("hw_tdp_watts", { w }))}</button>`
            )
            .join("");
          presetsWrap.querySelectorAll(".hw-preset-btn").forEach((btn) => {
            btn.addEventListener("click", () => {
              const w = Number(btn.dataset.watts);
              if (sliderEl && Number.isFinite(w)) {
                sliderEl.value = String(w);
                sliderEl.dispatchEvent(new Event("input"));
              }
            });
          });
        }
        if (pptEl && st.active_ppt) {
          pptEl.textContent = `SPL ${st.active_ppt.spl_watts}W · sPPT ${st.active_ppt.sppt_watts}W · fPPT ${st.active_ppt.fppt_watts}W`;
        }
      } else {
        if (controlsEl) controlsEl.hidden = true;
        if (valEl) valEl.textContent = "—";
      }

      if (hintEl) {
        const notes = [];
        if (st.recovered_after_crash) notes.push(tr("hw_tdp_recovered"));
        if (!limits) notes.push(tr("hw_tdp_desktop_hint"));
        else if (st.external_manager && st.config?.yield_to_external_manager) {
          notes.push(tr("hw_tdp_external_active", { name: st.external_manager }));
        } else if (st.elevation_hint) {
          notes.push(st.elevation_hint);
        }
        hintEl.textContent = notes.join(" ");
      }
    }

    // Update Game Settings TDP bounds
    const gameTdp = document.getElementById("settings-tdp-watts");
    const gameHint = document.getElementById("settings-tdp-hint");
    if (gameTdp && st.tdp_limits) {
      gameTdp.min = String(st.tdp_limits.min_watts);
      gameTdp.max = String(st.tdp_limits.max_watts);
      if (gameHint) {
        gameHint.textContent = tr("hw_tdp_game_hint", {
          min: st.tdp_limits.min_watts,
          max: st.tdp_limits.max_watts,
        });
      }
    }

    // Update Back Paddles & Gyro hardware status in both global and per-game sections
    for (const scope of ["global", "game"]) {
      const bEl = document.getElementById(`hw-input-backend-${scope}`);
      if (bEl) bEl.textContent = inputBackendLabel(st.input_backend);
      const pillsEl = document.getElementById(`hw-input-status-${scope}`);
      if (pillsEl) {
        const [m1, m2] = st.back_paddle_labels || ["M1", "M2"];
        const paddlePill = st.back_paddles_detected
          ? tr("hw_paddles_detected", { m1, m2 })
          : tr("hw_paddles_none");
        const gyroPill = st.gyro_detected
          ? tr("hw_gyro_detected", { name: st.gyro_sensor_name || "IMU" })
          : tr("hw_gyro_none");
        pillsEl.innerHTML = `<span class="hw-badge">${esc(paddlePill)}</span><span class="hw-badge">${esc(gyroPill)}</span>`;
      }
      const hEl = document.getElementById(`hw-input-hint-${scope}`);
      if (hEl) hEl.textContent = st.input_hint || "";
    }
  }

  async function refreshHwStatus() {
    if (!invokeFn) {
      // Browser preview fallback (Ally X sample)
      hwStatus = {
        model: "rog_ally_x",
        display_name: "ASUS ROG Ally X (Preview)",
        is_handheld: true,
        on_battery: false,
        tdp_limits: {
          min_watts: 7,
          max_watts: 30,
          battery_max_watts: 25,
          default_watts: 17,
          presets: [10, 13, 17, 25, 30],
        },
        current_tdp_watts: 17,
        active_ppt: { spl_watts: 17, sppt_watts: 20, fppt_watts: 22 },
        tdp_backend: "asus_atk_acpi",
        tdp_writable: true,
        needs_elevation: false,
        elevation_hint: null,
        external_manager: null,
        back_paddles_detected: true,
        back_paddle_labels: ["M1 (Back Left)", "M2 (Back Right)"],
        gyro_detected: true,
        gyro_sensor_name: "Bosch BMI323 IMU",
        input_backend: "sdl_only",
        input_hint: null,
        config: {
          custom_tdp_enabled: false,
          manual_tdp_watts: null,
          allow_turbo_on_battery: false,
          yield_to_external_manager: true,
          restore_default_on_exit: true,
        },
        recovered_after_crash: false,
      };
      renderHwStatus();
      return hwStatus;
    }
    try {
      hwStatus = await invokeFn("handheld_hw_status");
      renderHwStatus();
    } catch { /* ignore */ }
    return hwStatus;
  }

  function init() {
    mountQuickMenuTdp();
    mountGameSettingsTdp();
    mountGyroSection("global-ctrl-remapping", "global");
    mountGyroSection("settings-ctrl-section", "game");
    refreshHwStatus();
  }

  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", init);
  } else {
    init();
  }

  window.OmniPlayHandheldHw = {
    defaultGyro,
    normalizeGyro,
    refresh: refreshHwStatus,
    syncGameTdpInput(watts) {
      const el = document.getElementById("settings-tdp-watts");
      if (el) el.value = typeof watts === "number" && watts > 0 ? String(watts) : "";
    },
    readGameTdpInput() {
      const raw = Number(document.getElementById("settings-tdp-watts")?.value);
      return Number.isFinite(raw) && raw > 0 ? Math.round(raw) : null;
    },
    syncGyroEditor,
    readGyroEditor,
    onGyroChange(scope, cb) {
      gyroChangeCallbacks[scope] = cb;
    },
  };
})();
