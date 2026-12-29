// OmniPlay ROM library UI: system badges and filters, per-system
// emulator defaults, per-game overrides, BIOS status and box art.
// Loaded after app.js and hooks into its global functions.
(() => {
  const esc = (s) => escapeHtml(s);
  let systemFilter = "all";
  let romArtRequested = false;

  const isRom = (g) => g && g.store === "emulation";
  const romSystem = (g) => (g.categories && g.categories[0]) || "";
  const romBadge = (g) => (g.categories && g.categories[1]) || romSystem(g).toUpperCase();

  STORE_LABELS.emulation = "Emulation";
  if (typeof STORE_COLORS === "object") STORE_COLORS.emulation = "#7c3aed";

  // ---- System filter -------------------------------------------------
  const baseSearched = searched;
  searched = function (list) {
    let out = baseSearched(list);
    if (systemFilter !== "all") {
      out = out.filter((g) => isRom(g) && romSystem(g) === systemFilter);
    }
    return out;
  };

  const baseRenderFilters = renderFilters;
  renderFilters = function () {
    baseRenderFilters();
    const nav = document.getElementById("filters");
    let bar = document.getElementById("rom-system-filters");
    if (!bar) {
      bar = document.createElement("nav");
      bar.id = "rom-system-filters";
      bar.className = "rom-system-filters";
      bar.setAttribute("aria-label", "Emulated system filters");
      nav.insertAdjacentElement("afterend", bar);
    }
    const roms = games.filter(isRom);
    const show = !nav.hidden && roms.length > 0 && (filter === "all" || filter === "emulation");
    bar.hidden = !show;
    if (!show) return;
    const counts = new Map();
    for (const g of roms) {
      const id = romSystem(g);
      const entry = counts.get(id) || { badge: romBadge(g), n: 0 };
      entry.n += 1;
      counts.set(id, entry);
    }
    if (systemFilter !== "all" && !counts.has(systemFilter)) systemFilter = "all";
    const entries = [["all", `All systems (${roms.length})`]];
    for (const [id, { badge, n }] of counts) entries.push([id, `${badge} (${n})`]);
    bar.innerHTML = entries
      .map(
        ([id, label]) =>
          `<button type="button" data-rom-system="${esc(id)}" class="${systemFilter === id ? "active" : ""}">${esc(label)}</button>`
      )
      .join("");
    bar.querySelectorAll("button").forEach((btn) => {
      btn.addEventListener("click", () => {
        playUiSound("move");
        systemFilter = btn.dataset.romSystem;
        focusIndex = 0;
        render();
      });
    });
  };

  // ---- System badges on tiles and detail pages -----------------------
  function decorate() {
    document.querySelectorAll("article.card[data-idx]").forEach((card) => {
      const art = card.querySelector(".card-art");
      if (!art || art.querySelector(".rom-system-badge")) return;
      const g = games.find((x) => x.id === card.dataset.gameId && isRom(x));
      if (!g) return;
      const badge = document.createElement("span");
      badge.className = "rom-system-badge";
      badge.textContent = romBadge(g);
      art.appendChild(badge);
    });
  }

  const baseRender = render;
  render = function () {
    baseRender();
    decorate();
    if (invoke && !romArtRequested && games.some((g) => isRom(g) && !g.cover)) {
      romArtRequested = true;
      invoke("fetch_rom_artwork", { maxRoms: 80 }).catch(() => {});
    }
  };

  const baseOpenGameDetail = openGameDetail;
  openGameDetail = function (item = focusedItem()) {
    baseOpenGameDetail(item);
    const game = item || focusedItem();
    let chip = document.getElementById("gd-rom-system");
    if (!chip) {
      chip = document.createElement("span");
      chip.id = "gd-rom-system";
      chip.className = "hero-pill rom-system-pill";
      document.getElementById("gd-store").insertAdjacentElement("afterend", chip);
    }
    chip.hidden = !isRom(game);
    if (isRom(game)) chip.textContent = romBadge(game);
    renderGameEmulatorPicker(game);
  };

  // ---- Per-game emulator override (Game Detail) ----------------------
  async function renderGameEmulatorPicker(game) {
    let box = document.getElementById("gd-rom-emulator");
    if (!box) {
      box = document.createElement("div");
      box.id = "gd-rom-emulator";
      box.className = "panel-card gd-rom-emulator";
      document.querySelector("#game-detail .gd-about")?.insertAdjacentElement("afterend", box);
    }
    if (!invoke || !isRom(game)) {
      box.hidden = true;
      box.innerHTML = "";
      return;
    }
    box.hidden = false;
    let opts;
    try {
      opts = await invoke("emulation_game_options", { id: game.id });
    } catch (e) {
      box.innerHTML = `<h3>Emulator</h3><p class="setting-hint">${esc(String(e))}</p>`;
      return;
    }
    const current = opts.game_override?.emulator || "";
    const currentCore = opts.game_override?.core || "";
    const resolved = opts.resolved && typeof opts.resolved === "object"
      ? (opts.resolved.Ok ? `Will launch with ${opts.resolved.Ok}` : opts.resolved.Err)
      : "";
    box.innerHTML = `
      <h3>Emulator for this game (${esc(opts.badge)})</h3>
      <div class="inline-field">
        <select id="gd-rom-emu-select" aria-label="Emulator override">
          <option value="">Use system default</option>
          ${opts.available.map((e) => `<option value="${esc(e)}" ${e === current ? "selected" : ""}>${esc(e)}</option>`).join("")}
        </select>
        <select id="gd-rom-core-select" aria-label="RetroArch core override" ${opts.cores.length ? "" : "hidden"}>
          <option value="">Automatic core</option>
          ${opts.cores.map((c) => `<option value="${esc(c)}" ${c === currentCore ? "selected" : ""}>${esc(c)}</option>`).join("")}
        </select>
      </div>
      <p class="setting-hint">${esc(resolved || "")}</p>`;
    const save = async () => {
      const emulator = document.getElementById("gd-rom-emu-select").value;
      const coreSel = document.getElementById("gd-rom-core-select");
      const core = emulator === "retroarch" && coreSel ? coreSel.value || null : null;
      try {
        toast(await invoke("set_game_emulator", { id: game.id, emulator, core }));
        renderGameEmulatorPicker(game);
      } catch (e) {
        toast(String(e), true);
      }
    };
    document.getElementById("gd-rom-emu-select").addEventListener("change", save);
    document.getElementById("gd-rom-core-select")?.addEventListener("change", save);
  }

  // ---- Console Hub: per-system defaults and BIOS status --------------
  async function renderHubEmulation() {
    const page = document.querySelector('.hub-page[data-hub-page="emulators"]');
    if (!page || !invoke) return;
    let card = document.getElementById("rom-systems-card");
    if (!card) {
      card = document.createElement("div");
      card.className = "panel-card";
      card.id = "rom-systems-card";
      page.appendChild(card);
    }
    let ov;
    try {
      ov = await invoke("emulation_overview");
    } catch (e) {
      card.innerHTML = `<p class="setting-hint">${esc(String(e))}</p>`;
      return;
    }
    const emuName = (id) => ov.emulators.find((e) => e.id === id)?.name || id;
    const bios = ov.bios
      .map(
        (b) =>
          `<li class="${b.found ? "bios-ok" : "bios-missing"}">${b.found ? "&#10003;" : "&#9888;"} ${esc(b.label)}: ${
            b.found ? "BIOS found" : `missing ${esc(b.requirement)}`
          }</li>`
      )
      .join("");
    card.innerHTML = `
      <h3>ROM library: default emulator per system</h3>
      <p class="setting-hint">${ov.rom_count} ROM(s) found. ROMs appear in your library with a system badge. OmniPlay never downloads ROMs or BIOS files; use dumps of games you own.</p>
      <div class="rom-systems-table">
        ${ov.systems
          .map((s) => {
            const emuOpts = [`<option value="">Automatic</option>`]
              .concat(
                s.available.map(
                  (e) => `<option value="${esc(e)}" ${s.default_emulator === e ? "selected" : ""}>${esc(emuName(e))}</option>`
                )
              )
              .join("");
            const coreOpts = [`<option value="">Automatic core</option>`]
              .concat(
                s.cores.map((c) => `<option value="${esc(c)}" ${s.default_core === c ? "selected" : ""}>${esc(c)}</option>`)
              )
              .join("");
            return `<div class="rom-system-row">
              <span class="rom-system-name"><strong>${esc(s.badge)}</strong> <small>${s.rom_count} ROM(s)</small></span>
              <select data-sys-emu="${esc(s.id)}" aria-label="Default emulator for ${esc(s.label)}" ${s.available.length ? "" : "disabled"}>${
                s.available.length ? emuOpts : `<option>No emulator detected</option>`
              }</select>
              <select data-sys-core="${esc(s.id)}" aria-label="Default RetroArch core for ${esc(s.label)}" ${s.cores.length ? "" : "hidden"}>${coreOpts}</select>
            </div>`;
          })
          .join("")}
      </div>
      ${bios ? `<h4>BIOS status</h4><ul class="rom-bios-list">${bios}</ul>` : ""}`;
    card.querySelectorAll("select[data-sys-emu], select[data-sys-core]").forEach((sel) => {
      sel.addEventListener("change", async () => {
        const id = sel.dataset.sysEmu || sel.dataset.sysCore;
        const emu = card.querySelector(`select[data-sys-emu="${id}"]`)?.value || "";
        const coreSel = card.querySelector(`select[data-sys-core="${id}"]`);
        const core = emu === "retroarch" && coreSel && !coreSel.hidden ? coreSel.value || null : null;
        try {
          toast(await invoke("set_system_emulator", { system: id, emulator: emu, core }));
          renderHubEmulation();
        } catch (e) {
          toast(String(e), true);
        }
      });
    });
  }

  const baseRefreshEmulators = refreshEmulators;
  refreshEmulators = async function () {
    await baseRefreshEmulators();
    await renderHubEmulation();
  };

  // Refresh the library after ROM folders change.
  const addBtn = document.getElementById("rom-folder-add");
  addBtn?.addEventListener("click", () => {
    romArtRequested = false;
    setTimeout(() => loadLibrary(false), 300);
  });
  document.getElementById("rom-folders-list")?.addEventListener("click", (e) => {
    if (e.target.closest("[data-rm-rom]")) setTimeout(() => loadLibrary(false), 300);
  });
})();
