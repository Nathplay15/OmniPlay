// OmniPlay Big Screen interface.
//
// UX principle (docs/ux.md): Simple mode by default — recent games,
// favorites, search, one click to play, no jargon. Advanced features
// live behind an explicit Advanced toggle, grouped in clear
// sections, never imposed. First launch shows a skippable welcome.
//
// Navigation: single focus index moved with arrow keys, D-pad or
// left stick (Gamepad API), A/Enter play, B/Esc back, X favorite.
// In the Tauri shell the library comes from the Rust core
// (`scan_library` command); in a plain browser it falls back to demo
// data so the interface can be tried anywhere.

const DEMO_GAMES = [
  { id: "steam:570", title: "Dota 2", store: "steam", installed: true },
  { id: "epic:demo", title: "Epic demo game", store: "epic", installed: true },
  { id: "gog:demo", title: "GOG classic", store: "gog", installed: true },
  { id: "itch:demo", title: "itch.io indie gem with a very long title that must truncate cleanly", store: "itch", installed: true },
  { id: "manual:demo", title: "My DRM-free game", store: "manual", installed: true },
];

const STORE_LABELS = {
  steam: "Steam", epic: "Epic Games", gog: "GOG", amazon: "Amazon",
  itch: "itch.io", ea: "EA app", ubisoft: "Ubisoft", xbox: "Xbox",
  battlenet: "Battle.net", manual: "Manual",
};

// Advanced sections, plain labels, grouped. Logic lives in the Rust
// core (docs/features.md); this list is where it will surface.
const ADVANCED_SECTIONS = [
  "Couch mode: pick together with two controllers",
  "Up next queue",
  "Never launched and refund check",
  "Wishlist release calendar",
  "Price history and lowest-price alerts",
  "Graphics backup before driver updates",
  "Kids mode (installed, age-appropriate)",
  "Transfer saves between Ally and PC",
  "Animated covers and retro UI sounds",
  "Controller stats",
  "Friend challenges on shared games",
  "Clean orphan Proton prefixes",
  "Import from Playnite or Heroic",
  "Resume widget",
  "Offline travel mode",
  "Store backends: Epic, GOG, Amazon sign-in",
  "GE-Proton download and updates",
  "Cover art search",
  "Save sync with my NAS",
  "Graphics recommendations",
  "Playtime and achievements",
  "Profiles and kids mode",
  "Downloads and updates",
  "Mods",
  "Stream to my handheld",
  "Wishlist prices and free games",
  "Handheld battery and performance",
  "Emulators",
  "Controller remapping",
  "FPS overlay",
  "LAN party and family library",
  "Dedicated servers on my NAS",
  "Disk cleanup",
  "Themes",
];

let games = [];
let section = "recent"; // recent | favorites | all
let filter = "all";
let searchText = "";
let advanced = localStorage.getItem("omniplay-advanced") === "1";
let focusIndex = 0;
const favorites = new Set(JSON.parse(localStorage.getItem("omniplay-favorites") || "[]"));
const recent = JSON.parse(localStorage.getItem("omniplay-recent") || "[]");

function escapeHtml(text) {
  return text.replace(/[&<>"']/g, (c) => ({
    "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;",
  }[c]));
}

async function loadLibrary() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (invoke) {
    try {
      const library = await invoke("scan_library");
      games = library.games;
      return;
    } catch (e) {
      console.warn("scan_library failed, using demo data", e);
    }
  }
  games = DEMO_GAMES;
}

function visibleGames() {
  let list = games;
  if (section === "favorites") list = list.filter((g) => favorites.has(g.id) || g.favorite);
  if (section === "recent") {
    const rank = (g) => {
      const i = recent.indexOf(g.id);
      return i === -1 ? Number.MAX_SAFE_INTEGER : i;
    };
    list = [...list].sort((a, b) => rank(a) - rank(b));
  }
  if (advanced && filter !== "all") list = list.filter((g) => g.store === filter);
  if (searchText) {
    const needle = searchText.toLowerCase();
    list = list.filter((g) => g.title.toLowerCase().includes(needle));
  }
  return list;
}

function renderSections() {
  const nav = document.getElementById("sections");
  nav.innerHTML = "";
  for (const [id, label] of [["recent", "Recent"], ["favorites", "Favorites"], ["all", "All games"]]) {
    const button = document.createElement("button");
    button.textContent = label;
    button.className = section === id ? "active" : "";
    button.onclick = () => { section = id; focusIndex = 0; render(); };
    nav.appendChild(button);
  }
}

function renderFilters() {
  const nav = document.getElementById("filters");
  nav.hidden = !advanced;
  nav.innerHTML = "";
  if (!advanced) return;
  const stores = ["all", ...new Set(games.map((g) => g.store))];
  for (const store of stores) {
    const button = document.createElement("button");
    button.textContent = store === "all" ? "All stores" : STORE_LABELS[store] || store;
    button.className = store === filter ? "active" : "";
    button.onclick = () => { filter = store; focusIndex = 0; render(); };
    nav.appendChild(button);
  }
}

function renderAdvanced() {
  document.getElementById("advanced").hidden = !advanced;
  document.getElementById("mode-toggle").textContent = advanced ? "Simple" : "Advanced";
  const list = document.getElementById("advanced-list");
  list.innerHTML = "";
  for (const label of ADVANCED_SECTIONS) {
    const item = document.createElement("li");
    item.textContent = label;
    list.appendChild(item);
  }
}

function render() {
  renderSections();
  renderFilters();
  renderAdvanced();
  const grid = document.getElementById("grid");
  const list = visibleGames();
  focusIndex = Math.min(focusIndex, Math.max(list.length - 1, 0));
  document.getElementById("empty").hidden = list.length > 0;
  grid.innerHTML = "";
  list.forEach((game, index) => {
    const card = document.createElement("article");
    card.className = "card" + (index === focusIndex ? " focused" : "");
    card.title = game.title;
    const cover = game.cover
      ? `<img src="${escapeHtml(game.cover)}" alt="">`
      : `<span>${escapeHtml(game.title.charAt(0))}</span>`;
    card.innerHTML = `
      <div class="cover">${cover}</div>
      <div class="meta">
        <div class="title">${escapeHtml(game.title)} ${favorites.has(game.id) ? '<span class="fav">★</span>' : ""}</div>
        <div class="store">${escapeHtml(STORE_LABELS[game.store] || game.store)}${game.installed ? "" : " · not installed"}</div>
      </div>`;
    card.onclick = () => { focusIndex = index; render(); playFocused(); };
    grid.appendChild(card);
  });
  grid.children[focusIndex]?.scrollIntoView({ block: "nearest", behavior: "smooth" });
}

function columns() {
  const grid = document.getElementById("grid");
  if (!grid.children.length) return 1;
  const firstTop = grid.children[0].offsetTop;
  let count = 0;
  for (const child of grid.children) {
    if (child.offsetTop !== firstTop) break;
    count++;
  }
  return Math.max(count, 1);
}

function move(dx, dy) {
  const list = visibleGames();
  if (!list.length) return;
  const next = focusIndex + dx + dy * columns();
  focusIndex = Math.min(Math.max(next, 0), list.length - 1);
  render();
}

async function playFocused() {
  const game = visibleGames()[focusIndex];
  if (!game) return;
  const updated = [game.id, ...recent.filter((id) => id !== game.id)].slice(0, 50);
  recent.length = 0;
  recent.push(...updated);
  localStorage.setItem("omniplay-recent", JSON.stringify(recent));
  const play = JSON.parse(localStorage.getItem("omniplay-local-play") || "{}");
  const record = play[game.id] || { launches: 0, lastPlayed: 0 };
  record.launches += 1;
  record.lastPlayed = Date.now();
  play[game.id] = record;
  localStorage.setItem("omniplay-local-play", JSON.stringify(play));
  const invoke = window.__TAURI__?.core?.invoke;
  if (invoke) {
    await invoke("launch_game", { id: game.id });
  } else {
    console.log("Would launch", game.id);
  }
}

function toggleFavorite() {
  const game = visibleGames()[focusIndex];
  if (!game) return;
  favorites.has(game.id) ? favorites.delete(game.id) : favorites.add(game.id);
  localStorage.setItem("omniplay-favorites", JSON.stringify([...favorites]));
  render();
}

function back() {
  if (searchText) {
    searchText = "";
    document.getElementById("search").value = "";
  } else {
    section = "recent";
    filter = "all";
  }
  focusIndex = 0;
  render();
}

document.getElementById("search").addEventListener("input", (event) => {
  searchText = event.target.value.trim();
  focusIndex = 0;
  render();
});

document.getElementById("mode-toggle").addEventListener("click", () => {
  advanced = !advanced;
  localStorage.setItem("omniplay-advanced", advanced ? "1" : "0");
  focusIndex = 0;
  render();
});

// Accessibility text size: 100% -> 125% -> 150% -> 100%.
const TEXT_SCALES = [1, 1.25, 1.5];
let textScaleIndex = Number(localStorage.getItem("omniplay-text-scale") || 0);
function applyTextScale() {
  document.documentElement.style.setProperty("--text-scale", TEXT_SCALES[textScaleIndex]);
  localStorage.setItem("omniplay-text-scale", String(textScaleIndex));
}
document.getElementById("text-size").addEventListener("click", () => {
  textScaleIndex = (textScaleIndex + 1) % TEXT_SCALES.length;
  applyTextScale();
});
applyTextScale();

// First launch: welcome card, always skippable, shown once.
if (!localStorage.getItem("omniplay-welcomed")) {
  const overlay = document.getElementById("firstrun");
  overlay.hidden = false;
  const dismiss = () => {
    overlay.hidden = true;
    localStorage.setItem("omniplay-welcomed", "1");
  };
  document.getElementById("firstrun-skip").addEventListener("click", dismiss);
  document.getElementById("firstrun-connect").addEventListener("click", dismiss);
}

document.addEventListener("keydown", (event) => {
  if (event.target.id === "search" && event.key !== "Escape") return;
  switch (event.key) {
    case "ArrowLeft": move(-1, 0); break;
    case "ArrowRight": move(1, 0); break;
    case "ArrowUp": move(0, -1); break;
    case "ArrowDown": move(0, 1); break;
    case "Enter": playFocused(); break;
    case "x": case "X": toggleFavorite(); break;
    case "s": case "S": openGameSettings(); break;
    case "Escape": back(); break;
    default: return;
  }
  event.preventDefault();
});

// Gamepad polling: D-pad + left stick to move, A play, B back, X favorite.
let lastPadState = [];
function pollGamepad() {
  const pad = navigator.getGamepads?.().find(Boolean);
  if (pad) {
    const pressed = pad.buttons.map((b) => b.pressed);
    const edge = (i) => pressed[i] && !lastPadState[i];
    if (edge(14)) move(-1, 0);       // D-pad left
    if (edge(15)) move(1, 0);        // D-pad right
    if (edge(12)) move(0, -1);       // D-pad up
    if (edge(13)) move(0, 1);        // D-pad down
    if (edge(0)) playFocused();      // A
    if (edge(2)) toggleFavorite();   // X
    if (edge(1)) back();             // B
    lastPadState = pressed;
  }
  requestAnimationFrame(pollGamepad);
}

loadLibrary().then(render);
requestAnimationFrame(pollGamepad);


// --- Automatic updates (OTA) -------------------------------------
// Signed updates from GitHub Releases via tauri-plugin-updater in
// the shell; the channel decision (stable/prerelease, no
// downgrades) is made by the Rust core (`check_update`). In a
// plain browser there is nothing to update, so the section says
// so instead of pretending.
const updateChannel = document.getElementById("update-channel");
const updateAuto = document.getElementById("update-auto");
const updateStatus = document.getElementById("update-status");
const updateInstall = document.getElementById("update-install");
const updateProgress = document.getElementById("update-progress");
const updateNotes = document.getElementById("update-notes");
updateChannel.value = localStorage.getItem("omniplay-update-channel") || "stable";
updateAuto.checked = localStorage.getItem("omniplay-update-auto") !== "0";
updateChannel.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-channel", updateChannel.value);
  updateInstall.hidden = true;
});
updateAuto.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-auto", updateAuto.checked ? "1" : "0");
});
document.getElementById("updates-toggle").addEventListener("click", () => {
  const section = document.getElementById("updates");
  section.hidden = !section.hidden;
  if (!section.hidden) section.scrollIntoView({ block: "nearest" });
});

function showUpdateBanner(text) {
  document.getElementById("update-banner-text").textContent = text;
  document.getElementById("update-banner").hidden = false;
}
document.getElementById("update-banner-dismiss").addEventListener("click", () => {
  document.getElementById("update-banner").hidden = true;
});
document.getElementById("update-banner-open").addEventListener("click", () => {
  document.getElementById("update-banner").hidden = true;
  const section = document.getElementById("updates");
  section.hidden = false;
  section.scrollIntoView({ block: "nearest" });
});

async function checkForUpdates(announce) {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    if (announce) updateStatus.textContent = "Updates run in the installed OmniPlay app, not in the browser demo.";
    return;
  }
  if (announce) updateStatus.textContent = "Checking for updates…";
  try {
    const version = await invoke("app_version");
    document.getElementById("update-current").textContent =
      `Current version: ${version} (${updateChannel.value} channel)`;
    const decision = await invoke("check_update", { channel: updateChannel.value });
    if (decision.status === "update_available") {
      updateStatus.textContent = `OmniPlay ${decision.version} is available${decision.prerelease ? " (prerelease)" : ""}.`;
      updateNotes.hidden = !decision.notes;
      updateNotes.textContent = decision.notes || "";
      updateInstall.hidden = false;
      updateInstall.textContent = `Install ${decision.version} and restart`;
      showUpdateBanner(`OmniPlay ${decision.version} is available.`);
    } else if (decision.status === "manual_only") {
      updateStatus.textContent = `OmniPlay ${decision.version} is out, but it has no signed updater package. Download it from the release page: ${decision.release_url}`;
      updateInstall.hidden = true;
      if (announce) showUpdateBanner(`OmniPlay ${decision.version} is available (manual download).`);
    } else {
      updateStatus.textContent = "OmniPlay is up to date.";
      updateInstall.hidden = true;
    }
  } catch (e) {
    if (announce) updateStatus.textContent = `Update check failed: ${e}`;
    console.warn("update check failed", e);
  }
}
document.getElementById("update-check").addEventListener("click", () => checkForUpdates(true));

updateInstall.addEventListener("click", async () => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) return;
  updateInstall.disabled = true;
  updateProgress.hidden = false;
  updateProgress.value = 0;
  updateStatus.textContent = "Downloading and verifying the update…";
  try {
    // Resolves only if installation fails; on success the shell
    // restarts OmniPlay into the new version.
    await invoke("install_update", { channel: updateChannel.value });
  } catch (e) {
    updateStatus.textContent = `Update failed: ${e}`;
    updateInstall.disabled = false;
    updateProgress.hidden = true;
  }
});

// Download progress events emitted by the shell during install.
window.__TAURI__?.event?.listen("update-progress", (event) => {
  const { downloaded, total, finished } = event.payload;
  if (finished) {
    updateProgress.value = 100;
    updateStatus.textContent = "Update installed. Restarting OmniPlay…";
  } else if (total) {
    updateProgress.value = Math.min(100, Math.round((downloaded / total) * 100));
    updateStatus.textContent = `Downloading update… ${updateProgress.value}%`;
  }
});

// Quiet startup check (banner only when something is available),
// unless the user turned it off in Settings → Updates.
if (updateAuto.checked) checkForUpdates(false);


// --- Start at sign-in (autostart) --------------------------------
// Windows: per-user Run registry entry via tauri-plugin-autostart;
// the window opens fullscreen Big Screen either way. This is the
// clean alternative to the Xbox launcher at boot — the Xbox/Guide
// button itself stays reserved by Windows (docs/windows-xbox.md).
const autostartToggle = document.getElementById("autostart-toggle");
const autostartStatus = document.getElementById("autostart-status");
async function refreshAutostart() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    autostartToggle.disabled = true;
    autostartStatus.textContent = "Startup options run in the installed OmniPlay app, not in the browser demo.";
    return;
  }
  try {
    autostartToggle.checked = await invoke("autostart_status");
  } catch (e) {
    autostartStatus.textContent = `Could not read the startup setting: ${e}`;
  }
}
autostartToggle.addEventListener("change", async () => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) return;
  try {
    autostartToggle.checked = await invoke("autostart_set", { enabled: autostartToggle.checked });
    autostartStatus.textContent = autostartToggle.checked
      ? "OmniPlay will start fullscreen when you sign in."
      : "OmniPlay will no longer start at sign-in.";
  } catch (e) {
    autostartStatus.textContent = `Could not change the startup setting: ${e}`;
    refreshAutostart();
  }
});
refreshAutostart();


// --- Per-game settings, playtime, ProtonDB ----------------------
// Settings persist locally per game id (Proton build, launch
// options, prefix). Playtime shows store-reported minutes plus
// local launches; last-played order drives the Recent section.
const gameSettings = JSON.parse(localStorage.getItem("omniplay-game-settings") || "{}");
const localPlay = JSON.parse(localStorage.getItem("omniplay-local-play") || "{}");
let settingsGameId = null;

function openGameSettings() {
  const game = visibleGames()[focusIndex];
  if (!game) return;
  settingsGameId = game.id;
  const settings = gameSettings[game.id] || {};
  document.getElementById("settings-title").textContent = `Settings — ${game.title}`;
  document.getElementById("settings-proton").value = settings.proton || "";
  document.getElementById("settings-options").value = settings.launchOptions || "";
  document.getElementById("settings-prefix").value = settings.prefix || "";
  document.getElementById("settings-upscaler").value = settings.upscaler || "none";
  document.getElementById("settings-quality").value = String(settings.quality ?? 2);
  document.getElementById("settings-render").value = settings.render || "";
  document.getElementById("settings-output").value = settings.output || "";
  document.getElementById("settings-upscale-warning").hidden =
    (settings.upscaler || "none") !== "optiscaler";
  document.getElementById("settings-optiscaler-ack").checked =
    settings.optiscalerAcknowledged === true;
  const local = localPlay[game.id] || { launches: 0 };
  const storeMinutes = game.playtime_minutes;
  document.getElementById("settings-playtime").textContent =
    `Played ${local.launches} time(s) from OmniPlay` +
    (storeMinutes ? ` · ${Math.round(storeMinutes / 60)} h reported by the store` : "");
  const protondb = document.getElementById("settings-protondb");
  protondb.textContent = "";
  if (game.store === "steam" && game.store_id) {
    protondb.textContent = "ProtonDB: checking…";
    fetch(`https://www.protondb.com/api/v1/reports/summaries/${game.store_id}.json`)
      .then((r) => r.json())
      .then((data) => {
        protondb.textContent = `ProtonDB: ${data.tier || "pending"} (${data.total || 0} reports)`;
      })
      .catch(() => { protondb.textContent = "ProtonDB: unavailable"; });
  }
  const panel = document.getElementById("game-settings");
  panel.hidden = false;
  panel.scrollIntoView({ block: "nearest" });
}

document.getElementById("settings-save").addEventListener("click", () => {
  if (!settingsGameId) return;
  const upscaler = document.getElementById("settings-upscaler").value;
  const acknowledged = document.getElementById("settings-optiscaler-ack").checked;
  if (upscaler === "optiscaler" && !acknowledged) {
    // Explicit confirmation is required before OptiScaler (DLL
    // injection) can be enabled for a game.
    document.getElementById("settings-upscale-warning").hidden = false;
    document.getElementById("settings-optiscaler-ack").focus();
    return;
  }
  gameSettings[settingsGameId] = {
    proton: document.getElementById("settings-proton").value.trim(),
    launchOptions: document.getElementById("settings-options").value.trim(),
    prefix: document.getElementById("settings-prefix").value.trim(),
    upscaler: document.getElementById("settings-upscaler").value,
    quality: Number(document.getElementById("settings-quality").value),
    render: document.getElementById("settings-render").value.trim(),
    output: document.getElementById("settings-output").value.trim(),
    optiscalerAcknowledged: acknowledged,
  };
  localStorage.setItem("omniplay-game-settings", JSON.stringify(gameSettings));
  document.getElementById("game-settings").hidden = true;
});
document.getElementById("settings-close").addEventListener("click", () => {
  document.getElementById("game-settings").hidden = true;
});

document.getElementById("settings-upscaler").addEventListener("change", (event) => {
  document.getElementById("settings-upscale-warning").hidden =
    event.target.value !== "optiscaler";
});
