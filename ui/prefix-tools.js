// Wine/Proton prefix maintenance: prerequisite status, prefix reset
// with backup, Visual C++ runtime installation and diagnostic launches.
(() => {
  const invokeFn = window.__TAURI__?.core?.invoke;
  const listenFn = window.__TAURI__?.event?.listen;
  if (!invokeFn) return;

  const pt = (key, vars) => {
    let text = typeof t === "function" ? t(key) : key;
    if (text === key && window.PREFIX_TOOLS_EN?.[key]) text = window.PREFIX_TOOLS_EN[key];
    for (const [k, v] of Object.entries(vars || {})) text = text.replaceAll(`{${k}}`, v);
    return text;
  };

  const row = document.getElementById("settings-prefix-tools");
  const statusEl = document.getElementById("prefix-tools-status");
  const prereqEl = document.getElementById("prefix-tools-prereq");
  const titleEl = document.getElementById("prefix-tools-title");
  const resetBtn = document.getElementById("prefix-reset");
  const runtimeBtn = document.getElementById("prefix-runtimes");
  const diagBtn = document.getElementById("prefix-diagnostics");

  function applyLabels() {
    if (titleEl) titleEl.textContent = pt("pt_title");
    if (resetBtn) resetBtn.textContent = pt("pt_reset");
    if (runtimeBtn) runtimeBtn.textContent = pt("pt_runtimes");
    if (diagBtn) diagBtn.textContent = pt("pt_diagnostics");
  }

  async function refresh() {
    if (!row) return;
    applyLabels();
    const game = typeof currentSettingsGame !== "undefined" ? currentSettingsGame : null;
    if (!game) {
      row.hidden = true;
      return;
    }
    try {
      const info = await invokeFn("wine_prefix_status", { id: game.id });
      if (!info.supported) {
        row.hidden = true;
        return;
      }
      row.hidden = false;
      const lines = [pt("pt_prefix_path", { path: info.prefix })];
      if (info.version) lines.push(pt("pt_prefix_version", { version: info.version }));
      if (info.last_runner) lines.push(pt("pt_last_runner", { runner: info.last_runner }));
      if (info.mismatch) lines.push(`${pt("pt_mismatch")} ${info.reason || ""}`.trim());
      if (info.backups?.length) lines.push(pt("pt_backups", { n: info.backups.length }));
      statusEl.textContent = lines.join(" ");
      statusEl.classList.toggle("prefix-warning", !!info.mismatch);
      if (info.prerequisite) {
        prereqEl.textContent = info.prerequisite_done
          ? pt("pt_prereq_done", { name: info.prerequisite })
          : pt("pt_prereq_pending", { name: info.prerequisite });
      } else {
        prereqEl.textContent = "";
      }
      runtimeBtn.hidden = !info.winetricks;
    } catch {
      row.hidden = true;
    }
  }

  async function resetPrefix(gameId) {
    if (!gameId) return;
    if (!window.confirm(pt("pt_reset_confirm"))) return;
    try {
      const backup = await invokeFn("reset_wine_prefix", { id: gameId });
      toast(backup ? pt("pt_reset_done", { path: backup }) : pt("pt_reset_done_empty"));
      refresh();
    } catch (e) {
      toast(pt("pt_reset_failed", { error: String(e) }), true);
    }
  }

  resetBtn?.addEventListener("click", () => resetPrefix(currentSettingsGame?.id));
  runtimeBtn?.addEventListener("click", async () => {
    const id = currentSettingsGame?.id;
    if (!id) return;
    runtimeBtn.disabled = true;
    toast(pt("pt_runtimes_running"));
    try {
      await invokeFn("install_prefix_runtimes", { id });
      toast(pt("pt_runtimes_done"));
    } catch (e) {
      toast(pt("pt_runtimes_failed", { error: String(e) }), true);
    } finally {
      runtimeBtn.disabled = false;
    }
  });
  diagBtn?.addEventListener("click", async () => {
    const game = currentSettingsGame;
    if (!game) return;
    try {
      toast(await invokeFn("launch_game", { id: game.id, diagnostics: true }));
    } catch (e) {
      toastLaunchFailure(`${game.title}: ${e}`, game.id);
    }
  });

  // Refresh when the game settings panel opens.
  const originalOpen = typeof openGameSettings === "function" ? openGameSettings : null;
  if (originalOpen) {
    openGameSettings = async function (...args) {
      const result = await originalOpen.apply(this, args);
      refresh();
      return result;
    };
  }

  function addToastAction(id, label, handler) {
    const box = document.getElementById("toast");
    if (!box || document.getElementById(id)) return;
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "toast-action";
    btn.id = id;
    btn.textContent = label;
    btn.addEventListener("click", () => {
      box.hidden = true;
      handler();
    });
    box.appendChild(btn);
  }

  const originalFailure = typeof toastLaunchFailure === "function" ? toastLaunchFailure : null;
  if (originalFailure) {
    toastLaunchFailure = function (message, gameId) {
      originalFailure(message, gameId);
      const text = String(message ?? "");
      if (!gameId || !/(exit code 53|STATUS_DLL_NOT_FOUND|Missing DLL|DLL manquante)/i.test(text)) return;
      addToastAction("toast-diagnostics", pt("pt_diagnostics"), async () => {
        try {
          toast(await invokeFn("launch_game", { id: gameId, diagnostics: true }));
        } catch (e) {
          originalFailure(`${e}`, gameId);
        }
      });
      addToastAction("toast-reset-prefix", pt("pt_reset"), () => resetPrefix(gameId));
    };
  }

  if (listenFn) {
    listenFn("prefix-notice", (event) => {
      const { kind, message, title } = event.payload || {};
      const keys = {
        mismatch: "pt_notice_mismatch",
        "prereq-start": "pt_notice_prereq_start",
        "prereq-done": "pt_notice_prereq_done",
        "prereq-failed": "pt_notice_prereq_failed",
      };
      const label = keys[kind] ? pt(keys[kind]) : "";
      toast(`${title ? `${title}: ` : ""}${label} ${message || ""}`.trim(), kind === "prereq-failed" || kind === "mismatch");
    });
  }
})();
