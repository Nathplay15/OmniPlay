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

const DEMO_STORES = [
  { id: "steam", label: "Steam", integration: "full", state: "ready", detail: "Demo data in the browser; the installed app detects your real stores.", games: 1, action: "rescan" },
  { id: "epic", label: "Epic Games", integration: "full", state: "backend-missing", detail: "Needs the free legendary tool.", games: 1, backend_tool: "legendary", backend_url: "https://github.com/legendary-gl/legendary", action: "install-backend" },
  { id: "manual", label: "Manual", integration: "full", state: "manual", detail: "Add any executable yourself.", games: 1, action: "add-manual" },
];

const STORE_COLORS = {
  steam: "#1b78c0", epic: "#2f2f2f", gog: "#86328a", amazon: "#ff9900",
  itch: "#fa5c5c", ea: "#ff4747", ubisoft: "#0070ff", xbox: "#107c10",
  battlenet: "#00aeff", manual: "#7c5cff",
};
const STORE_MONOGRAMS = {
  steam: "S", epic: "E", gog: "G", amazon: "a", itch: "i",
  ea: "EA", ubisoft: "U", xbox: "X", battlenet: "B", manual: "+",
};
const STORE_LABELS = {
  steam: "Steam", epic: "Epic Games", gog: "GOG", amazon: "Amazon",
  itch: "itch.io", ea: "EA app", ubisoft: "Ubisoft", xbox: "Xbox",
  battlenet: "Battle.net", manual: "Manual",
};

// Every feature module in the Rust core, surfaced in Advanced
// mode with its honest state. "working" = usable end to end here;
// "logic" = tested core logic, platform transport still wiring.
// Nothing is a dead label: each entry opens its panel, and entries
// with an action jump to the real screen.
const FEATURE_GROUPS = [
  ["Stores and library", [
    ["Stores & accounts", "stores", "working", "Connect Steam, Epic, GOG, Amazon, itch.io; EA, Ubisoft, Xbox and Battle.net are detect-only (no public API).", "stores"],
    ["Add a game manually", "manual", "working", "Any executable: DRM-free, emulators, recompiled titles, with launch profiles.", "add"],
    ["Steam library", "steam", "working", "Installed games detected locally; Play hands off to Steam via its URI handler."],
    ["Steam owned games", "steam_owned", "logic", "Owned-but-not-installed import needs your Steam Web API key + SteamID (environment variables for now)."],
    ["Backend engine installer", "backend_install", "working", "Downloads official Legendary/gogdl/Nile binaries into OmniPlay, SHA-256 verified. One click in Stores.", "stores"],
    ["Epic / GOG / Amazon backends", "backends", "working", "Legendary, gogdl and Nile engines are downloaded automatically by OmniPlay (official upstream, checksum-verified): Install & connect in Stores, then sign-in, library, install, launch.", "stores"],
    ["itch.io library", "itch", "working", "Installed games read from the official app; owned library with your API key."],
    ["Detect-only stores", "detect", "working", "EA, Ubisoft, Xbox, Battle.net: installed games detected, official client hand-off."],
    ["Cover art search", "metadata", "logic", "SteamGridDB with your key, IGDB parsing; Steam covers are automatic."],
    ["Smart collections & duplicates", "collections", "logic", "Auto collections and multi-store duplicate detection."],
    ["Edition comparison", "editions", "logic", "Compare editions across stores before buying twice."],
    ["Library page export", "export", "logic", "Shareable HTML library page and release reminders (CLI export)."],
    ["Import Playnite / Heroic", "extras", "logic", "Import parsers for Playnite and Heroic libraries."],
  ]],
  ["Playing", [
    ["Play / launch profiles", "launch", "working", "Native, store URI hand-off, Proton/umu, Wine and macOS wrapper profiles."],
    ["Per-game settings & upscaling", "upscale", "working", "FSR via gamescope, vkBasalt, OptiScaler DLSS-to-FSR/XeSS with anti-cheat warning, Lossless Scaling detection. Press S or Y on a game.", "settings"],
    ["Proton builds", "proton", "working", "Steam and custom builds detected, GE-Proton preferred, umu-launcher when present."],
    ["GE-Proton download", "geproton", "logic", "Latest GE-Proton check, download and checksum install (CLI today)."],
    ["Proton health / rollback", "proton_health", "logic", "Repeated crashes on a new Proton build trigger rollback to the working one."],
    ["Anti-cheat status", "anticheat", "logic", "Linux anti-cheat compatibility shown before launch; never circumvention."],
    ["Community fixes", "fixes", "logic", "Reversible FPS unlocks, ultrawide and Proton tweaks."],
    ["FPS overlay", "overlay", "logic", "MangoHud config on Linux, RTSS route on Windows, session average and 1%-low history."],
    ["Game mode & captures", "gamemode", "logic", "Notification silencing while playing, captures and clips gallery."],
    ["Instant resume", "suspend", "logic", "Honest per platform: suspend on Linux handhelds, relaunch-only on Windows/macOS."],
    ["Guides & maps overlay", "guides", "logic", "Your bookmarks and guide files, ordered for the overlay."],
    ["Spectator mode", "spectator", "logic", "Watch-only guests, promotable to co-op input."],
    ["Emulators", "emulators", "logic", "ROM folder scan, system detection, suggested cores. No ROMs or BIOS are ever shipped."],
    ["Controller remapping", "controllers", "logic", "Per-game remapping, deadzone, axis inversion, virtual pads for guests."],
    ["Graphics recommendations", "graphics", "logic", "Recommended settings per game and machine."],
    ["Graphics backup", "extras", "logic", "Back up per-game graphics settings before driver updates."],
  ]],
  ["Saves, sync and streaming", [
    ["Save sync with my NAS", "savesync", "logic", "Snapshot diff, conflicts, history and rollback; SMB/NFS transport is wiring in progress."],
    ["Transfer between Ally and PC", "transfer", "logic", "Resume-aware LAN transfer planning; files move, licenses never do."],
    ["Stream to my handheld", "streaming", "logic", "Sunshine/Moonlight configuration, bitrate advice, Wake-on-LAN, remote co-op rules."],
    ["Dedicated servers on my NAS", "servers", "logic", "Docker Compose generation for Minecraft, Valheim, Terraria, Factorio, Palworld; NAS deploy is wiring."],
    ["LAN party & family library", "lanparty", "logic", "Common games across peers ranked by readiness; mDNS discovery is wiring."],
    ["Downloads & updates queue", "downloads", "logic", "Priorities, bandwidth cap, pause while playing, night window."],
    ["Mods", "mods", "logic", "Workshop/Nexus/manual tracking, load order, file-conflict detection."],
  ]],
  ["Profiles, stats and fun", [
    ["Profiles & kids mode", "profiles", "logic", "Living-room profiles, kids mode (installed, age-appropriate), screen-time limits."],
    ["Playtime & achievements", "stats", "working", "Store playtime merged with local launches; Recent ordering by last played."],
    ["Playtime tracking", "playtime", "working", "Local launch history per game."],
    ["Couch mode: pick together", "extras", "logic", "Two controllers vote on the next game."],
    ["Up next queue", "extras", "logic", "Your next-games queue, Netflix-style."],
    ["Never launched & refund check", "extras", "logic", "Games never launched, with Steam refund-window estimate."],
    ["Wishlist, prices & free games", "wishlist", "logic", "Best price, historical low, alerts, free-game claim deadlines; price fetching is wiring."],
    ["Wishlist release calendar", "extras", "logic", "Upcoming releases from your wishlist."],
    ["Price history alerts", "extras", "logic", "Alert when a price beats its historical low."],
    ["Random pick & backlog plan", "shuffle", "logic", "Pick by time available, weekly friend challenges, pile-of-shame planning."],
    ["Friend challenges", "extras", "logic", "Challenges on games you and friends both own."],
    ["Gaming journal", "journal", "logic", "Sessions, notes, streaks, Markdown export. Local only."],
    ["Annual Wrapped recap", "wrapped", "logic", "Your year in games, plus community translation pack validation."],
    ["Soundtracks & artbooks", "media_extras", "logic", "Extras grouped per game."],
    ["Ambient lighting & phone screen", "ambience", "logic", "Hue/WLED/Nanoleaf color logic and phone second-screen model; transports are wiring."],
    ["Animated covers & retro sounds", "extras", "logic", "Animated cover art and retro UI sounds."],
    ["Controller stats", "extras", "logic", "Playtime per controller used."],
    ["Resume widget", "extras", "logic", "Desktop widget data to jump back into your last game."],
    ["Offline travel mode", "extras", "logic", "Prepare installed games before a trip."],
  ]],
  ["System", [
    ["Handheld battery & performance", "handheld", "logic", "Battery/thermals, per-game Eco/Balanced/Turbo profiles, travel checklist."],
    ["Disk cleanup", "cleanup", "logic", "Safe regenerable data first; saves are never touched."],
    ["Clean orphan Proton prefixes", "extras", "logic", "Find prefixes whose game is gone."],
    ["Themes", "themes", "logic", "Data-only community themes, WCAG contrast checked."],
    ["Automatic updates", "updates", "working", "Signed OTA updates from GitHub Releases, stable/prerelease channels.", "updates"],
    ["Start at sign-in", "updates", "working", "Fullscreen Big Screen at sign-in; the clean Xbox-launcher alternative on Windows.", "updates"],
  ]],
];

let games = [];
let storeStatuses = [];
let scanErrors = [];

let toastTimer = null;
function toast(message) {
  const box = document.getElementById("toast");
  box.textContent = message;
  box.hidden = false;
  box.scrollIntoView({ block: "nearest" });
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, 9000);
}
let section = "recent"; // recent | favorites | all
let filter = "all";
let searchText = "";
let advanced = localStorage.getItem("omniplay-advanced") === "1";
if (localStorage.getItem("omniplay-advanced") === null && settings.advancedDefault) advanced = true;
let focusIndex = 0;
let focusRow = 0;
// Launcher settings (Settings screen): persisted, applied
// immediately on change, read by navigation/render/scan below.
const SETTINGS_DEFAULTS = {
  language: "en", startFullscreen: true, confirmQuit: true,
  advancedDefault: false, theme: "violet", tileSize: "standard",
  backdrop: true, animations: true, showClock: true,
  scanFolders: [], hideNotInstalled: false,
  downloadDir: "", downloadLimit: 0, downloadParallel: 2,
  downloadPausePlay: true, deadzone: 0.5,
  mapping: { a: "play", b: "back", x: "favorite", y: "settings" },
  protonDefault: "", preferUmu: true,
};
const settings = { ...SETTINGS_DEFAULTS,
  ...JSON.parse(localStorage.getItem("omniplay-settings") || "{}") };
settings.mapping = { ...SETTINGS_DEFAULTS.mapping, ...(settings.mapping || {}) };
function saveSettings() {
  localStorage.setItem("omniplay-settings", JSON.stringify(settings));
}
let downloadsInProgress = 0; // backend engines + OTA update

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
      const report = await invoke("scan_report", { extraFolders: settings.scanFolders });
      games = report.games;
      storeStatuses = report.stores;
      scanErrors = report.errors;
      return;
    } catch (e) {
      // In the real app, a failed scan must say so — never silently
      // swap in demo games the user cannot play.
      games = [];
      toast(`Library scan failed: ${e}. Open Stores and press Rescan.`);
      return;
    }
  }
  games = DEMO_GAMES;
  storeStatuses = DEMO_STORES;
}

function searched(list) {
  if (!searchText) return list;
  const needle = searchText.toLowerCase();
  return list.filter((g) => g.title.toLowerCase().includes(needle));
}

// Xbox-style home: horizontal tile rows over a dynamic backdrop.
// Continue / Recent / Favorites / All games / Stores.
function homeRows() {
  if (searchText) {
    return [{ id: "search", label: "Results", items: searched(games).map((game) => ({ game })) }];
  }
  const byId = new Map(games.map((g) => [g.id, g]));
  const continueGames = recent.map((id) => byId.get(id)).filter(Boolean);
  const recentGames = [...(settings.hideNotInstalled ? games.filter((g) => g.installed) : games)].sort((a, b) => {
    const rank = (g) => {
      const i = recent.indexOf(g.id);
      return i === -1 ? Number.MAX_SAFE_INTEGER : i;
    };
    return rank(a) - rank(b);
  });
  const favoriteGames = games.filter((g) => favorites.has(g.id) || g.favorite);
  let allGames = settings.hideNotInstalled ? games.filter((g) => g.installed) : games;
  if (advanced && filter !== "all") allGames = allGames.filter((g) => g.store === filter);
  const rows = [];
  if (continueGames.length) rows.push({ id: "continue", label: "Continue", items: continueGames.map((game) => ({ game })) });
  rows.push({ id: "recent", label: "Recent", items: recentGames.map((game) => ({ game })) });
  if (favoriteGames.length) rows.push({ id: "favorites", label: "Favorites", items: favoriteGames.map((game) => ({ game })) });
  rows.push({ id: "all", label: "All games", items: allGames.map((game) => ({ game })) });
  if (storeStatuses.length) {
    rows.push({ id: "stores", label: "Stores", items: storeStatuses.map((store) => ({ store })) });
  }
  return rows.filter((row) => row.items.length);
}

function focusedItem() {
  const rows = homeRows();
  const row = rows[Math.min(focusRow, Math.max(rows.length - 1, 0))];
  return row ? row.items[Math.min(focusIndex, row.items.length - 1)] : undefined;
}

function visibleGames() {
  const item = focusedItem();
  return item && item.game ? [item.game] : [];
}

function renderSections() {
  const nav = document.getElementById("sections");
  nav.innerHTML = "";
  for (const [id, label] of [["recent", "Recent"], ["favorites", "Favorites"], ["all", "All games"]]) {
    const button = document.createElement("button");
    button.textContent = label;
    button.className = section === id ? "active" : "";
    button.onclick = () => { section = id; focusIndex = 0; focusRow = 0; render(); };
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
    button.onclick = () => { filter = store; focusIndex = 0; focusRow = 0; render(); };
    nav.appendChild(button);
  }
}

function renderAdvanced() {
  document.getElementById("advanced").hidden = !advanced;
  document.getElementById("mode-toggle").textContent = advanced ? "Simple" : "Advanced";
  const list = document.getElementById("advanced-list");
  list.innerHTML = "";
  for (const [group, features] of FEATURE_GROUPS) {
    const section = document.createElement("div");
    section.className = "feature-group";
    const heading = document.createElement("h3");
    heading.textContent = group;
    section.appendChild(heading);
    const grid = document.createElement("div");
    grid.className = "feature-grid";
    for (const [label, module, state, detail, action] of features) {
      const button = document.createElement("button");
      button.type = "button";
      button.dataset.module = module;
      button.innerHTML = `${escapeHtml(label)}<span class="feature-state">${state === "working" ? "Working" : "Logic ready, wiring in progress"}</span>`;
      button.onclick = () => openFeature(label, state, detail, action);
      grid.appendChild(button);
    }
    section.appendChild(grid);
    list.appendChild(section);
  }
}

function openFeature(label, state, detail, action) {
  document.getElementById("feature-title").textContent = label;
  document.getElementById("feature-status").textContent =
    state === "working" ? "Working in this version" : "Tested core logic; platform wiring in progress";
  document.getElementById("feature-detail").textContent = detail;
  const button = document.getElementById("feature-action");
  const actions = {
    stores: ["Open Stores", () => openStores()],
    add: ["Add a game", () => openStores(true)],
    settings: ["Open game settings", () => openGameSettings()],
    updates: ["Open Updates", () => document.getElementById("updates-toggle").click()],
  };
  if (action && actions[action]) {
    button.hidden = false;
    button.textContent = actions[action][0];
    button.onclick = actions[action][1];
  } else {
    button.hidden = true;
    button.onclick = null;
  }
  const panel = document.getElementById("feature-panel");
  panel.hidden = false;
  panel.scrollIntoView({ block: "nearest" });
  document.getElementById("feature-close").focus();
}

function renderHero(game) {
  const hero = document.getElementById("hero");
  if (!game) { hero.hidden = true; return; }
  hero.hidden = false;
  const ambient = document.getElementById("ambient");
  if (ambient) {
    ambient.style.backgroundImage = !settings.backdrop ? "none" : game.cover
      ? `url("${game.cover.replace(/"/g, "%22")}")`
      : "none";
  }
  const bg = document.getElementById("hero-bg");
  bg.style.backgroundImage = game.cover
    ? `url("${game.cover.replace(/"/g, "%22")}")`
    : "linear-gradient(135deg, #2a3358, #141a2e)";
  const chip = document.getElementById("hero-store");
  chip.textContent = STORE_LABELS[game.store] || game.store;
  chip.style.setProperty("--chip", STORE_COLORS[game.store] || "#7c5cff");
  document.getElementById("hero-title").textContent = game.title;
  const bits = [game.installed ? "Installed" : "Not installed"];
  if (game.playtime_minutes) bits.push(`${Math.round(game.playtime_minutes / 60)} h played`);
  if (favorites.has(game.id)) bits.push("★ Favorite");
  document.getElementById("hero-meta").textContent = bits.join("  ·  ");
  document.getElementById("hero-play").textContent = game.installed ? "▶ Play" : "⬇ Install";
  document.getElementById("hero-fav").textContent =
    favorites.has(game.id) ? "★ Favorited" : "☆ Favorite";
}

function render() {
  renderSections();
  renderFilters();
  renderAdvanced();
  const grid = document.getElementById("grid");
  const rows = homeRows();
  focusRow = Math.min(focusRow, Math.max(rows.length - 1, 0));
  const row = rows[focusRow];
  focusIndex = row ? Math.min(focusIndex, row.items.length - 1) : 0;
  document.getElementById("empty").hidden = rows.length > 0;
  const focused = focusedItem();
  renderHero(focused && focused.game ? focused.game : null);
  grid.innerHTML = "";
  rows.forEach((homeRow, rowIndex) => {
    const sectionEl = document.createElement("section");
    sectionEl.className = "tile-row";
    const heading = document.createElement("h3");
    heading.className = "row-title";
    heading.textContent = homeRow.label;
    sectionEl.appendChild(heading);
    const strip = document.createElement("div");
    strip.className = "row-strip";
    homeRow.items.forEach((item, index) => {
      const isFocused = rowIndex === focusRow && index === focusIndex;
      const card = document.createElement("article");
      if (item.store) {
        const store = item.store;
        card.className = "card store-tile" + (isFocused ? " focused" : "");
        card.style.setProperty("--chip", STORE_COLORS[store.id] || "#7c5cff");
        card.innerHTML = `
          <div class="cover store-cover"><span class="store-logo big">${escapeHtml(STORE_MONOGRAMS[store.id] || "?")}</span></div>
          <div class="meta"><div class="title">${escapeHtml(store.label)}</div>
          <div class="store">${store.games} game${store.games === 1 ? "" : "s"} · ${escapeHtml(STATE_LABELS[store.state] || store.state)}</div></div>
          <button class="play-button" type="button">Open</button>`;
        card.onclick = () => { focusRow = rowIndex; focusIndex = index; openStores(); };
      } else {
        const game = item.game;
        card.className = "card" + (isFocused ? " focused" : "") +
          (game.installed ? "" : " not-installed");
        card.title = game.title;
        const cover = game.cover
          ? `<img src="${escapeHtml(game.cover)}" alt="">`
          : `<span>${escapeHtml(game.title.charAt(0))}</span>`;
        card.innerHTML = `
          <div class="cover">${cover}<span class="store-badge" style="--chip:${STORE_COLORS[game.store] || "#7c5cff"}">${escapeHtml(STORE_LABELS[game.store] || game.store)}</span></div>
          <div class="meta">
            <div class="title">${escapeHtml(game.title)} ${favorites.has(game.id) ? '<span class="fav">★</span>' : ""}</div>
            <div class="store">${game.installed ? "Installed" : "Not installed"}</div>
          </div>
          <button class="play-button" type="button">${game.installed ? "▶ Play" : "⬇ Install"}</button>`;
        card.onclick = () => { focusRow = rowIndex; focusIndex = index; render(); playFocused(); };
        card.querySelector(".play-button").onclick = (event) => {
          event.stopPropagation();
          focusRow = rowIndex; focusIndex = index;
          playFocused();
        };
      }
      card.onmouseenter = () => {
        if (focusRow !== rowIndex || focusIndex !== index) {
          focusRow = rowIndex; focusIndex = index; render();
        }
      };
      strip.appendChild(card);
    });
    sectionEl.appendChild(strip);
    grid.appendChild(sectionEl);
  });
  grid.querySelector(".card.focused")?.scrollIntoView({ block: "nearest", inline: "nearest", behavior: "smooth" });
}

function move(dx, dy) {
  const rows = homeRows();
  if (!rows.length) return;
  if (dy) {
    focusRow = Math.min(Math.max(focusRow + dy, 0), rows.length - 1);
    focusIndex = Math.min(focusIndex, rows[focusRow].items.length - 1);
  }
  if (dx) {
    focusIndex = Math.min(Math.max(focusIndex + dx, 0), rows[focusRow].items.length - 1);
  }
  render();
}

async function playFocused() {
  const item = focusedItem();
  if (item && item.store) { openStores(); return; }
  const game = visibleGames()[0];
  if (!game) return;
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    toast(`Browser demo: ${game.title} would launch in the installed OmniPlay app.`);
    return;
  }
  toast(game.installed ? `Launching ${game.title}…` : `Installing ${game.title}…`);
  try {
    const message = await invoke(game.installed ? "launch_game" : "install_game", { id: game.id });
    toast(message);
  } catch (e) {
    toast(game.installed ? `Could not launch ${game.title}: ${e}` : `Could not install ${game.title}: ${e}`);
    return;
  }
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
  render();
}

function toggleFavorite() {
  const game = visibleGames()[0];
  if (!game) return;
  favorites.has(game.id) ? favorites.delete(game.id) : favorites.add(game.id);
  localStorage.setItem("omniplay-favorites", JSON.stringify([...favorites]));
  render();
}

const PANELS = ["quit-dialog", "settings", "stores", "updates", "game-settings", "advanced"];
function openPanel() {
  return PANELS.find((id) => !document.getElementById(id).hidden);
}
function back() {
  const panel = openPanel();
  if (panel === "quit-dialog") { closeQuitDialog(); return; }
  if (panel) { document.getElementById(panel).hidden = true; return; }
  if (!document.getElementById("feature-panel").hidden) {
    document.getElementById("feature-panel").hidden = true; return;
  }
  if (searchText) {
    searchText = "";
    document.getElementById("search").value = "";
    focusIndex = 0; focusRow = 0;
    render();
    return;
  }
  // At home with nothing open: B / Esc asks to quit, like a console.
  requestQuit();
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
document.getElementById("hero-play").addEventListener("click", playFocused);
document.getElementById("hero-fav").addEventListener("click", () => { toggleFavorite(); });
document.getElementById("hero-settings").addEventListener("click", () => openGameSettings());
document.getElementById("guide-home").addEventListener("click", () => {
  document.getElementById("stores").hidden = true;
  focusRow = 0; focusIndex = 0; render();
  window.scrollTo({ top: 0, behavior: "smooth" });
});
document.getElementById("guide-stores").addEventListener("click", () => openStores());
document.getElementById("guide-add").addEventListener("click", () => openStores(true));
document.getElementById("guide-updates").addEventListener("click", () =>
  document.getElementById("updates-toggle").click());
document.getElementById("guide-advanced").addEventListener("click", () =>
  document.getElementById("mode-toggle").click());
function tickClock() {
  const el = document.getElementById("clock");
  if (el) el.textContent = new Date().toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}
tickClock();
setInterval(tickClock, 30000);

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
  document.getElementById("firstrun-connect").addEventListener("click", () => {
    dismiss();
    openStores();
  });
}

document.addEventListener("keydown", (event) => {
  const tag = event.target.tagName;
  const typing = tag === "INPUT" || tag === "SELECT" || tag === "TEXTAREA";
  if (typing && event.key !== "Escape") return;
  if (openPanel() || !document.getElementById("feature-panel").hidden) {
    if (event.key === "Escape") { back(); event.preventDefault(); }
    else if (event.key.startsWith("Arrow")) {
      movePanelFocus(event.key); event.preventDefault();
    }
    return; // native Tab/Enter/Space still work in panels
  }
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
let lastStickMove = 0;
function pollGamepad() {
  const pad = navigator.getGamepads?.().find(Boolean);
  if (pad) {
    const pressed = pad.buttons.map((b) => b.pressed);
    const edge = (i) => pressed[i] && !lastPadState[i];
    const inPanel = Boolean(openPanel());
    if (edge(14)) inPanel ? movePanelFocus("ArrowLeft") : move(-1, 0);
    if (edge(15)) inPanel ? movePanelFocus("ArrowRight") : move(1, 0);
    if (edge(12)) inPanel ? movePanelFocus("ArrowUp") : move(0, -1);
    if (edge(13)) inPanel ? movePanelFocus("ArrowDown") : move(0, 1);
    const actions = { play: playFocused, back, favorite: toggleFavorite,
      settings: openGameSettings, none: () => {} };
    if (inPanel) {
      if (edge(0)) document.activeElement?.click?.();
      if (edge(1)) back();
    } else {
      if (edge(0)) actions[settings.mapping.a]?.();
      if (edge(2)) actions[settings.mapping.x]?.();
      if (edge(3)) actions[settings.mapping.y]?.();
      if (edge(1)) actions[settings.mapping.b]?.();
    }
    const padStatus = document.getElementById("set-pad-status");
    if (padStatus && pad.id) padStatus.textContent = `Controller: ${pad.id.slice(0, 60)}`;
    // Left stick with a repeat delay, as the footer promises.
    const now = performance.now();
    if (now - lastStickMove > 220) {
      const x = pad.axes[0] || 0;
      const y = pad.axes[1] || 0;
      const dz = settings.deadzone;
      if (!openPanel()) {
        if (x < -dz) { move(-1, 0); lastStickMove = now; }
        else if (x > dz) { move(1, 0); lastStickMove = now; }
        else if (y < -dz) { move(0, -1); lastStickMove = now; }
        else if (y > dz) { move(0, 1); lastStickMove = now; }
      }
    }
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
  downloadsInProgress += 1;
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
  } finally {
    downloadsInProgress = Math.max(0, downloadsInProgress - 1);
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
  const game = visibleGames()[0];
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
  toast("Game settings saved.");
});
document.getElementById("settings-close").addEventListener("click", () => {
  document.getElementById("game-settings").hidden = true;
});

document.getElementById("settings-upscaler").addEventListener("change", (event) => {
  document.getElementById("settings-upscale-warning").hidden =
    event.target.value !== "optiscaler";
});


// --- Stores & accounts ------------------------------------------
// Visible from the header in both modes: connect a store, rescan,
// or add a game manually. States come from the core scan report.
const STATE_LABELS = {
  ready: "Ready",
  "backend-missing": "Backend tool missing",
  "not-detected": "Not detected",
  "detect-only": "Detect-only (no public API)",
  manual: "Manual",
};

function openStores(focusManual = false) {
  const section = document.getElementById("stores");
  section.hidden = false;
  renderStores();
  section.scrollIntoView({ block: "start" });
  if (focusManual) document.getElementById("manual-title").focus();
  else document.getElementById("stores-rescan").focus();
}

function renderStores() {
  const list = document.getElementById("stores-list");
  list.innerHTML = "";
  for (const store of storeStatuses) {
    const card = document.createElement("article");
    card.className = "store-card";
    card.style.setProperty("--chip", STORE_COLORS[store.id] || "#7c5cff");
    const count = store.games === 1 ? "1 game" : `${store.games} games`;
    const ready = store.state === "ready" || store.games > 0;
    card.innerHTML = `
      <div class="store-head">
        <span class="store-logo" aria-hidden="true">${escapeHtml(STORE_MONOGRAMS[store.id] || "?")}</span>
        <div>
          <h3>${escapeHtml(store.label)}</h3>
          <p class="store-state">${ready ? '<span class="dot">●</span> ' : ""}${escapeHtml(STATE_LABELS[store.state] || store.state)} · ${count}</p>
        </div>
      </div>
      <details>
        <summary>Details</summary>
        <p>${escapeHtml(store.detail)}</p>
        ${store.error ? `<p>Last scan: ${escapeHtml(store.error)}</p>` : ""}
        ${store.backend_tool ? `<p>Engine: ${escapeHtml(store.backend_tool)} (free, GPL-3.0, installed automatically by OmniPlay)</p>` : ""}
      </details>`;
    if (store.id === "gog" && store.action === "backend-login") {
      const row = document.createElement("div");
      row.className = "store-code";
      row.innerHTML = `<input type="text" placeholder="GOG authorization code" aria-label="GOG authorization code">
        <button type="button">Connect with code</button>`;
      const [input, codeButton] = row.children;
      codeButton.onclick = async () => {
        const invoke = window.__TAURI__?.core?.invoke;
        if (!invoke) { toast("Sign-in runs in the installed OmniPlay app."); return; }
        try {
          toast(await invoke("store_connect_code", { store: "gog", code: input.value }));
          await rescanStores();
        } catch (e) { toast(`GOG sign-in failed: ${e}`); }
      };
      card.appendChild(row);
    }
    const button = document.createElement("button");
    button.type = "button";
    if (store.action === "install-backend") {
      button.textContent = `Install & connect`;
      button.onclick = () => installAndConnect(store, button);
    } else if (store.action === "backend-login") {
      button.textContent = `Connect`;
      button.onclick = () => connectStore(store);
    } else if (store.action === "add-manual") {
      button.textContent = "Add a game below";
      button.onclick = () => document.getElementById("manual-title").focus();
    } else {
      button.textContent = `Rescan`;
      button.onclick = () => rescanStores();
    }
    card.appendChild(button);
    list.appendChild(card);
  }
  document.getElementById("stores-status").textContent = scanErrors.length
    ? `Scan notes: ${scanErrors.join(" · ")}`
    : "All detected stores scanned cleanly.";
}

async function rescanStores() {
  document.getElementById("stores-status").textContent = "Scanning stores…";
  await loadLibrary();
  render();
  renderStores();
  toast(`Scan done: ${games.length} game(s) in your library.`);
}

async function installAndConnect(store, button) {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    toast("Backend engines are downloaded by the installed OmniPlay app, not in the browser demo.");
    return;
  }
  button.disabled = true;
  downloadsInProgress += 1;
  button.textContent = `Downloading ${store.backend_tool || "engine"}…`;
  try {
    toast(await invoke("install_backend", { store: store.id }));
    toast(await invoke("store_connect", { store: store.id }));
    await rescanStores();
  } catch (e) {
    toast(`Could not install the ${store.label} engine: ${e}`);
    button.disabled = false;
    button.textContent = "Install & connect";
  } finally {
    downloadsInProgress = Math.max(0, downloadsInProgress - 1);
  }
}

window.__TAURI__?.event?.listen("backend-progress", (event) => {
  const { store, downloaded, total } = event.payload || {};
  const status = document.getElementById("stores-status");
  if (!status) return;
  const mb = (n) => (n / 1048576).toFixed(1);
  status.textContent = total > 0
    ? `Downloading ${store} engine… ${Math.round((downloaded * 100) / total)}% (${mb(downloaded)} / ${mb(total)} MB)`
    : `Downloading ${store} engine… ${mb(downloaded)} MB`;
});

async function connectStore(store) {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    toast("Store sign-in runs in the installed OmniPlay app, not in the browser demo.");
    return;
  }
  try {
    toast(await invoke("store_connect", { store: store.id }));
  } catch (e) {
    toast(`Could not connect ${store.label}: ${e}`);
  }
}

document.getElementById("stores-toggle").addEventListener("click", () => {
  const section = document.getElementById("stores");
  if (section.hidden) openStores();
  else section.hidden = true;
});
document.getElementById("add-game-toggle").addEventListener("click", () => openStores(true));
document.getElementById("stores-close").addEventListener("click", () => {
  document.getElementById("stores").hidden = true;
});
document.getElementById("stores-rescan").addEventListener("click", rescanStores);
document.getElementById("empty-stores").addEventListener("click", () => openStores());
document.getElementById("feature-close").addEventListener("click", () => {
  document.getElementById("feature-panel").hidden = true;
});

document.getElementById("manual-add").addEventListener("click", async () => {
  const title = document.getElementById("manual-title").value.trim();
  const executable = document.getElementById("manual-executable").value.trim();
  const profile = document.getElementById("manual-profile").value;
  const status = document.getElementById("manual-status");
  if (!title || !executable) {
    status.textContent = "Give the game a title and the path to its executable.";
    return;
  }
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) {
    status.textContent = "Manual games are added in the installed OmniPlay app, not in the browser demo.";
    return;
  }
  try {
    const message = await invoke("add_manual_game", { title, executable, profile });
    status.textContent = message;
    toast(message);
    await loadLibrary();
    render();
    renderStores();
  } catch (e) {
    status.textContent = `Could not add the game: ${e}`;
  }
});


// --- Window controls + quit --------------------------------------
// Fullscreen Big Screen must be closable from inside: guide and
// top bar carry minimize / fullscreen / quit, B/Esc at home asks
// to quit, and a running download always gets a confirmation.
async function windowCommand(command) {
  const invoke = window.__TAURI__?.core?.invoke;
  if (!invoke) { toast("Window controls run in the installed OmniPlay app."); return null; }
  try { return await invoke(command); }
  catch (e) { toast(`Window action failed: ${e}`); return null; }
}
function requestQuit() {
  if (downloadsInProgress > 0) {
    document.getElementById("quit-message").textContent =
      "A download is in progress. Quitting now will interrupt it.";
    openQuitDialog();
  } else if (settings.confirmQuit) {
    document.getElementById("quit-message").textContent =
      "Your library and settings are saved.";
    openQuitDialog();
  } else {
    quitNow();
  }
}
function openQuitDialog() {
  document.getElementById("quit-dialog").hidden = false;
  document.getElementById("quit-cancel").focus();
}
function closeQuitDialog() {
  document.getElementById("quit-dialog").hidden = true;
}
async function quitNow() {
  closeQuitDialog();
  await windowCommand("window_close");
}
document.getElementById("quit-cancel").addEventListener("click", closeQuitDialog);
document.getElementById("quit-confirm").addEventListener("click", quitNow);
for (const id of ["win-close", "guide-quit"]) {
  document.getElementById(id).addEventListener("click", requestQuit);
}
for (const id of ["win-minimize", "guide-minimize"]) {
  document.getElementById(id).addEventListener("click", () => windowCommand("window_minimize"));
}
async function toggleFullscreen() {
  const state = await windowCommand("window_toggle_fullscreen");
  if (state !== null) toast(state ? "Fullscreen." : "Windowed — drag the edges to resize, ⛶ to go back.");
}
for (const id of ["win-fullscreen", "guide-fullscreen"]) {
  document.getElementById(id).addEventListener("click", toggleFullscreen);
}

// Arrow / D-pad focus movement inside panels (Settings, Stores…):
// up/down walk the controls, left/right adjust selects, sliders
// and checkboxes in place.
function panelControls() {
  const panelId = openPanel();
  if (!panelId) return [];
  return [...document.getElementById(panelId).querySelectorAll(
    "button:not([disabled]), input:not([disabled]), select:not([disabled]), summary",
  )].filter((el) => el.offsetParent !== null);
}
function movePanelFocus(key) {
  const controls = panelControls();
  if (!controls.length) return;
  const current = controls.indexOf(document.activeElement);
  const el = controls[current];
  if ((key === "ArrowLeft" || key === "ArrowRight") && el) {
    const dir = key === "ArrowRight" ? 1 : -1;
    if (el.tagName === "SELECT") {
      el.selectedIndex = Math.min(Math.max(el.selectedIndex + dir, 0), el.options.length - 1);
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return;
    }
    if (el.type === "range") {
      el.value = String(Number(el.value) + dir * Number(el.step || 0.05));
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
      return;
    }
    if (el.type === "checkbox") { el.click(); return; }
  }
  const delta = (key === "ArrowDown" || key === "ArrowRight") ? 1 : -1;
  const next = controls[Math.min(Math.max(current + delta, 0), controls.length - 1)];
  next?.focus();
}

// --- Settings screen ---------------------------------------------
const THEMES = {
  violet: ["#7c5cff", "#00c2ff"], cyan: ["#00a8e8", "#00e0c0"],
  green: ["#107c10", "#52b043"], amber: ["#e8930c", "#ffd166"],
  mono: ["#8b949e", "#e6edf3"],
};
const TILE_SIZES = { compact: "150px", standard: "205px", large: "270px" };
const I18N = {
  en: { home: "Home", stores: "Stores", add: "Add", addGame: "Add a game", updates: "Updates",
    advanced: "Advanced", simple: "Simple", settings: "Settings", search: "Search games",
    screen: "Screen", minimize: "Minimize", quit: "Quit" },
  fr: { home: "Accueil", stores: "Boutiques", add: "Ajouter", addGame: "Ajouter un jeu", updates: "Mises à jour",
    advanced: "Avancé", simple: "Simple", settings: "Paramètres", search: "Rechercher un jeu",
    screen: "Écran", minimize: "Réduire", quit: "Quitter" },
  es: { home: "Inicio", stores: "Tiendas", add: "Añadir", addGame: "Añadir un juego", updates: "Actualizaciones",
    advanced: "Avanzado", simple: "Simple", settings: "Ajustes", search: "Buscar juegos",
    screen: "Pantalla", minimize: "Minimizar", quit: "Salir" },
  de: { home: "Start", stores: "Shops", add: "Hinzufügen", addGame: "Spiel hinzufügen", updates: "Updates",
    advanced: "Erweitert", simple: "Einfach", settings: "Einstellungen", search: "Spiele suchen",
    screen: "Bildschirm", minimize: "Minimieren", quit: "Beenden" },
  pt: { home: "Início", stores: "Lojas", add: "Adicionar", addGame: "Adicionar um jogo", updates: "Atualizações",
    advanced: "Avançado", simple: "Simples", settings: "Definições", search: "Pesquisar jogos",
    screen: "Ecrã", minimize: "Minimizar", quit: "Sair" },
  it: { home: "Home", stores: "Negozi", add: "Aggiungi", addGame: "Aggiungi un gioco", updates: "Aggiornamenti",
    advanced: "Avanzate", simple: "Semplice", settings: "Impostazioni", search: "Cerca giochi",
    screen: "Schermo", minimize: "Riduci", quit: "Esci" },
  nl: { home: "Home", stores: "Winkels", add: "Toevoegen", addGame: "Game toevoegen", updates: "Updates",
    advanced: "Geavanceerd", simple: "Eenvoudig", settings: "Instellingen", search: "Games zoeken",
    screen: "Scherm", minimize: "Minimaliseren", quit: "Afsluiten" },
};
function applySettings() {
  const [accent, accent2] = THEMES[settings.theme] || THEMES.violet;
  document.documentElement.style.setProperty("--accent", accent);
  document.documentElement.style.setProperty("--accent-2", accent2);
  document.documentElement.style.setProperty("--tile-min", TILE_SIZES[settings.tileSize] || TILE_SIZES.standard);
  document.body.classList.toggle("no-animations", !settings.animations);
  document.getElementById("clock").style.display = settings.showClock ? "" : "none";
  document.documentElement.lang = settings.language;
  const t = I18N[settings.language] || I18N.en;
  const label = (id, text) => {
    const el = document.getElementById(id);
    if (el) { const span = el.querySelector("span"); if (span) span.textContent = text; else el.textContent = text; }
  };
  label("guide-home", t.home); label("guide-stores", t.stores);
  label("guide-add", t.add); label("guide-updates", t.updates);
  label("guide-advanced", t.advanced); label("guide-settings", t.settings);
  label("guide-fullscreen", t.screen); label("guide-minimize", t.minimize);
  label("guide-quit", t.quit);
  label("stores-toggle", t.stores); label("add-game-toggle", t.addGame);
  label("updates-toggle", t.updates); label("settings-toggle", t.settings);
  document.getElementById("mode-toggle").textContent = advanced ? t.simple : t.advanced;
  document.getElementById("search").placeholder = t.search;
  if (!settings.backdrop) {
    document.getElementById("ambient").style.backgroundImage = "none";
  }
}
function bindSetting(id, key, parse = (el) => el.type === "checkbox" ? el.checked : el.value, after) {
  const el = document.getElementById(id);
  if (!el) return;
  if (el.type === "checkbox") el.checked = Boolean(settings[key]);
  else el.value = settings[key];
  el.addEventListener("change", () => {
    settings[key] = parse(el);
    saveSettings();
    applySettings();
    after?.(settings[key]);
  });
}
function openSettings() {
  const section = document.getElementById("settings");
  section.hidden = false;
  section.scrollIntoView({ block: "start" });
  document.querySelector("#settings-nav button.active")?.focus();
  refreshSettingsDynamic();
}
document.getElementById("settings-toggle").addEventListener("click", () => {
  const section = document.getElementById("settings");
  section.hidden ? openSettings() : (section.hidden = true);
});
document.getElementById("guide-settings").addEventListener("click", openSettings);
document.getElementById("settings-close-panel").addEventListener("click", () => {
  document.getElementById("settings").hidden = true;
});
document.querySelectorAll("#settings-nav button").forEach((button) => {
  button.addEventListener("click", () => {
    document.querySelectorAll("#settings-nav button").forEach((b) =>
      b.classList.toggle("active", b === button));
    document.querySelectorAll(".settings-page").forEach((page) =>
      page.hidden = page.dataset.page !== button.dataset.cat);
  });
});
bindSetting("set-language", "language");
bindSetting("set-start-fullscreen", "startFullscreen", undefined, async (value) => {
  const invoke = window.__TAURI__?.core?.invoke;
  if (invoke) { try { await invoke("window_set_fullscreen", { fullscreen: value }); } catch (e) { toast(String(e)); } }
});
bindSetting("set-confirm-quit", "confirmQuit");
bindSetting("set-advanced-default", "advancedDefault");
bindSetting("set-theme", "theme");
bindSetting("set-tile-size", "tileSize");
bindSetting("set-backdrop", "backdrop", undefined, () => render());
bindSetting("set-animations", "animations");
bindSetting("set-show-clock", "showClock");
bindSetting("set-hide-not-installed", "hideNotInstalled", undefined, () => render());
bindSetting("set-download-dir", "downloadDir");
bindSetting("set-download-limit", "downloadLimit", (el) => Number(el.value) || 0);
bindSetting("set-download-parallel", "downloadParallel", (el) => Number(el.value) || 1);
bindSetting("set-download-pause-play", "downloadPausePlay");
bindSetting("set-proton-default", "protonDefault");
bindSetting("set-umu", "preferUmu");
const deadzoneInput = document.getElementById("set-deadzone");
deadzoneInput.value = settings.deadzone;
document.getElementById("set-deadzone-value").textContent = Number(settings.deadzone).toFixed(2);
deadzoneInput.addEventListener("input", () => {
  settings.deadzone = Number(deadzoneInput.value);
  document.getElementById("set-deadzone-value").textContent = settings.deadzone.toFixed(2);
  saveSettings();
});
for (const btn of ["a", "b", "x", "y"]) {
  const select = document.getElementById(`map-${btn}`);
  select.value = settings.mapping[btn];
  select.addEventListener("change", () => {
    settings.mapping[btn] = select.value;
    saveSettings();
    toast(`Button ${btn.toUpperCase()} now: ${select.selectedOptions[0].textContent}`);
  });
}
const textSizeSelect = document.getElementById("set-text-size");
textSizeSelect.value = String(textScaleIndex);
textSizeSelect.addEventListener("change", () => {
  textScaleIndex = Number(textSizeSelect.value);
  applyTextScale();
});
// Autostart + update channel/auto mirror the Updates panel controls.
const setAutostart = document.getElementById("set-autostart");
setAutostart.addEventListener("change", () => {
  autostartToggle.checked = setAutostart.checked;
  autostartToggle.dispatchEvent(new Event("change"));
});
const setChannel = document.getElementById("set-update-channel");
setChannel.value = updateChannel.value;
setChannel.addEventListener("change", () => {
  updateChannel.value = setChannel.value;
  updateChannel.dispatchEvent(new Event("change"));
});
const setUpdateAuto = document.getElementById("set-update-auto");
setUpdateAuto.checked = updateAuto.checked;
setUpdateAuto.addEventListener("change", () => {
  updateAuto.checked = setUpdateAuto.checked;
  updateAuto.dispatchEvent(new Event("change"));
});
document.getElementById("set-update-check").addEventListener("click", async () => {
  document.getElementById("set-update-status").textContent = "Checking…";
  await checkForUpdates(true);
  document.getElementById("set-update-status").textContent = updateStatus.textContent;
});
document.getElementById("set-open-stores").addEventListener("click", () => {
  document.getElementById("settings").hidden = true;
  openStores();
});
document.getElementById("set-rescan").addEventListener("click", rescanStores);
function renderScanFolders() {
  const list = document.getElementById("set-scan-folders");
  list.innerHTML = "";
  settings.scanFolders.forEach((folder, index) => {
    const item = document.createElement("li");
    item.innerHTML = `<span>${escapeHtml(folder)}</span>`;
    const remove = document.createElement("button");
    remove.type = "button";
    remove.textContent = "Remove";
    remove.onclick = async () => {
      settings.scanFolders.splice(index, 1);
      saveSettings(); renderScanFolders();
      await loadLibrary(); render();
    };
    item.appendChild(remove);
    list.appendChild(item);
  });
}
document.getElementById("set-scan-add").addEventListener("click", async () => {
  const input = document.getElementById("set-scan-folder");
  const folder = input.value.trim();
  if (!folder) return;
  if (!settings.scanFolders.includes(folder)) settings.scanFolders.push(folder);
  saveSettings(); renderScanFolders(); input.value = "";
  await loadLibrary(); render();
  toast(`Scanning ${folder} — ${games.length} game(s) in your library.`);
});
document.getElementById("set-vibrate").addEventListener("click", () => {
  const pad = navigator.getGamepads?.().find(Boolean);
  const actuator = pad?.vibrationActuator;
  if (actuator?.playEffect) {
    actuator.playEffect("dual-rumble", { duration: 350, strongMagnitude: 0.8, weakMagnitude: 0.4 });
    toast("Vibration sent to your controller.");
  } else {
    toast("No controller with vibration detected — press a pad button first.");
  }
});
document.getElementById("set-reset").addEventListener("click", () => {
  localStorage.removeItem("omniplay-settings");
  Object.assign(settings, structuredClone(SETTINGS_DEFAULTS));
  saveSettings(); applySettings(); renderScanFolders(); render();
  toast("Settings reset to defaults. Reopen Settings to see them.");
});
async function refreshSettingsDynamic() {
  setAutostart.checked = autostartToggle.checked;
  const invoke = window.__TAURI__?.core?.invoke;
  const versionEl = document.getElementById("about-version");
  if (invoke) {
    try { versionEl.textContent = `v${await invoke("app_version")}`; } catch { /* demo */ }
    try {
      const builds = await invoke("proton_builds");
      const select = document.getElementById("set-proton-default");
      const current = settings.protonDefault;
      select.innerHTML = '<option value="">Automatic (GE-Proton preferred)</option>';
      for (const build of builds) {
        const option = document.createElement("option");
        option.value = build.name || build;
        option.textContent = build.name || build;
        select.appendChild(option);
      }
      select.value = current;
      document.getElementById("set-proton-status").textContent = builds.length
        ? `${builds.length} Proton build(s) detected.`
        : "No Proton build detected (Linux + Steam required).";
    } catch { /* not Linux / demo */ }
  } else {
    versionEl.textContent = "(browser demo)";
  }
}
renderScanFolders();
applySettings();
// Honor "start in fullscreen" once at boot (window starts
// fullscreen from tauri.conf; windowed preference opts out).
if (!settings.startFullscreen) {
  window.__TAURI__?.core?.invoke?.("window_set_fullscreen", { fullscreen: false })
    .catch(() => {});
}
