// OmniPlay Big Screen UI — gamepad-first, zero dependencies.
// Talks to the Tauri shell when running inside the app, and falls
// back to a rich demo library when opened in a plain browser.

const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;

const STORE_LABELS = {
  steam: "Steam",
  epic: "Epic Games",
  gog: "GOG",
  amazon: "Amazon Prime Gaming",
  itch: "itch.io",
  ea: "EA app",
  ubisoft: "Ubisoft Connect",
  xbox: "Xbox",
  battlenet: "Battle.net",
  manual: "Manual",
};

const STORE_COLORS = {
  steam: "#1b4965",
  epic: "#2b2d42",
  gog: "#7c3aed",
  amazon: "#0ea5e9",
  itch: "#e11d48",
  ea: "#dc2626",
  ubisoft: "#2563eb",
  xbox: "#15803d",
  battlenet: "#0284c7",
  manual: "#6366f1",
};

const STORE_SVGS = {
  steam: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a10 10 0 0 0-9.9 8.6l5.3 2.2a2.9 2.9 0 0 1 1.6-.5l2.4-3.5v-.1a3.8 3.8 0 1 1 3.8 3.8h-.1l-3.4 2.4a2.9 2.9 0 0 1-5.8.2l-3.7-1.5A10 10 0 1 0 12 2zm3.2 4.9a2.1 2.1 0 1 0 0 4.2 2.1 2.1 0 0 0 0-4.2zM8.8 14.3a1.7 1.7 0 1 0 0 3.4 1.7 1.7 0 0 0 0-3.4z"/></svg>`,
  epic: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 3h16v14.2L12 21l-8-3.8V3zm3.2 3.2v9.6l4.8 2.2 4.8-2.2V6.2H7.2zm2 1.8h5.6v1.5h-4v1.7h3.5v1.4h-3.5v1.8h4.1v1.5H9.2V8z"/></svg>`,
  gog: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 4h14a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zm2.5 5.2A2.8 2.8 0 1 0 10 13.5v-1.8H8.2v1.2h.6a1.4 1.4 0 1 1-.3-2.5l.9-1a2.8 2.8 0 0 0-1.9-.2zm4.5 0a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6zm0 1.4a1.4 1.4 0 1 1 0 2.8 1.4 1.4 0 0 1 0-2.8zm4.8-1.4a2.8 2.8 0 1 0 2.2 4.5v-1.8h-1.8v1.2h.6a1.4 1.4 0 1 1-.3-2.5l.9-1a2.8 2.8 0 0 0-1.6-.4z"/></svg>`,
  amazon: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M5 17.5c4.2 2.4 9.8 2.4 14.2-.2.5-.3.2-1-.4-.8-4 1.7-9 1.7-13.3-.2-.6-.2-1 .8-.5 1.2zm14.8-1.6c-.4-.5-2.6-.3-3.6-.1-.3 0-.4-.2-.1-.4 1.8-1.2 4.7-.9 5-.4.3.4-.1 3.3-1.8 4.7-.3.2-.5.1-.4-.2.4-.9 1.2-3.1.9-3.6zM12 4a4.5 4.5 0 0 0-4.5 4.5c0 2.5 2 4.5 4.5 4.5s4.5-2 4.5-4.5A4.5 4.5 0 0 0 12 4zm0 2a2.5 2.5 0 1 1 0 5 2.5 2.5 0 0 1 0-5z"/></svg>`,
  itch: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4.5 5 3 9.5c0 1.4 1.1 2.4 2.4 2.4 1.1 0 2-.7 2.2-1.7.2 1 1.1 1.7 2.2 1.7s2-.7 2.2-1.7c.2 1 1.1 1.7 2.2 1.7s2-.7 2.2-1.7c.2 1 1.1 1.7 2.2 1.7 1.3 0 2.4-1 2.4-2.4L19.5 5h-15zM5 13v5a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-5h-2v2h-2v-2H9v2H7v-2H5z"/></svg>`,
  ea: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 16.5h7.2l1-2.2H6.1l1.1-2.1h4.6l1-2H8.1l.9-1.8h6.2L12.6 16.5h2.5l1.4-2.9h2.2l.4 2.9h2.4L19.4 7.5h-2.6l-1.5 3.1-1-3.1H6.6L3 16.5zm14.3-4.6 1.1-2.4.4 2.4h-1.5z"/></svg>`,
  ubisoft: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2.5a9.5 9.5 0 1 0 9.5 9.5A9.5 9.5 0 0 0 12 2.5zm0 2.6a6.9 6.9 0 0 1 6.7 5.3c-1.5-2-4-3.1-6.7-2.6-2.9.5-5 3-4.8 5.9a4.7 4.7 0 0 0 9.2 1.1 2.9 2.9 0 1 1-5.5-1.2 1.6 1.6 0 1 1 2.5 1.3 3.2 3.2 0 0 0 1.4-3.6 3.5 3.5 0 0 0-4.3-2.3 5.2 5.2 0 0 1 1.5-3.9z"/></svg>`,
  xbox: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 2a10 10 0 1 0 10 10A10 10 0 0 0 12 2zm4.8 3.6a7.7 7.7 0 0 1 2.5 9.7c-.8-2.3-2.6-4.7-5-6.6 1.1-1.3 2-2.4 2.5-3.1zm-9.6 0c.5.7 1.4 1.8 2.5 3.1-2.4 1.9-4.2 4.3-5 6.6a7.7 7.7 0 0 1 2.5-9.7zM12 10.6c2.6 2 4.6 4.7 5.3 7.3a7.8 7.8 0 0 1-10.6 0c.7-2.6 2.7-5.3 5.3-7.3z"/></svg>`,
  battlenet: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3c-2.6 0-4.8 2.4-5.4 5.8-2.9 1.1-4.6 3-4.6 4.7 0 2.2 2.8 3.9 6.8 4.2 1.5 2.1 3.3 3.3 4.8 3.3 2.1 0 3.7-2.5 4.1-6.1 2.6-1.2 4.3-2.9 4.3-4.6 0-2.2-2.7-3.9-6.6-4.2C14.3 4.1 13.2 3 12 3zm0 5.4a3.6 3.6 0 1 1 0 7.2 3.6 3.6 0 0 1 0-7.2z"/></svg>`,
  manual: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4 6a2 2 0 0 1 2-2h5l2 2h5a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6zm7 4v3H8v2h3v3h2v-3h3v-2h-3v-3h-2z"/></svg>`,
};

function storeLogoSvg(id) {
  return STORE_SVGS[id] || STORE_SVGS.manual;
}

const I18N = {
  en: {
    nav_home: "Home",
    nav_gaming: "Gaming",
    nav_stores: "Stores",
    nav_downloads: "Downloads",
    nav_hub: "Console Hub",
    nav_add: "Add",
    nav_updates: "Updates",
    nav_advanced: "Advanced",
    nav_settings: "Settings",
    nav_screen: "Screen",
    nav_minimize: "Minimize",
    nav_quit: "Quit",
    btn_add_game: "Add a game",
    btn_close: "Close",
    btn_rescan: "Rescan all stores",
    stores_title: "Stores & accounts",
    stores_intro: "Connect once in-app — engines install automatically, games download and launch right from OmniPlay.",
    downloads_title: "Downloads",
    downloads_sub: "Games download and install directly inside OmniPlay — no external client windows.",
    manual_title: "Add a game manually",
    manual_sub: "Browse for any executable — or drag & drop a game right onto OmniPlay.",
    empty_title: "Your library is ready",
    empty_sub: "Connect Steam, Epic Games, GOG, Amazon Prime Gaming or itch.io — or add any game on your drive.",
    empty_cta: "Connect a store or add a game",
    foot_play: "Play",
    foot_back: "Back",
    foot_fav: "Favorite",
    foot_opts: "Game settings",
    foot_nav: "Navigate with D-pad, left stick or arrow keys",
  },
  fr: {
    nav_home: "Accueil",
    nav_gaming: "Mode Gaming",
    nav_stores: "Stores",
    nav_downloads: "Télécharg.",
    nav_hub: "Console Hub",
    nav_add: "Ajouter",
    nav_updates: "Mises à jour",
    nav_advanced: "Avancé",
    nav_settings: "Paramètres",
    nav_screen: "Écran",
    nav_minimize: "Réduire",
    nav_quit: "Quitter",
    btn_add_game: "Ajouter un jeu",
    btn_close: "Fermer",
    btn_rescan: "Actualiser les stores",
    stores_title: "Stores & comptes",
    stores_intro: "Connectez-vous une fois dans l'app — les moteurs s'installent seuls, vos jeux se téléchargent et se lancent ici.",
    downloads_title: "Téléchargements",
    downloads_sub: "Les jeux se téléchargent et s'installent directement dans OmniPlay, sans ouvrir d'autre client.",
    manual_title: "Ajouter un jeu manuellement",
    manual_sub: "Parcourez votre disque pour choisir un exécutable — ou glissez-déposez un jeu sur OmniPlay.",
    empty_title: "Votre bibliothèque est prête",
    empty_sub: "Connectez Steam, Epic Games, GOG, Amazon Prime Gaming ou itch.io — ou ajoutez un jeu sur votre disque.",
    empty_cta: "Connecter un store ou ajouter un jeu",
    foot_play: "Jouer",
    foot_back: "Retour",
    foot_fav: "Favori",
    foot_opts: "Options du jeu",
    foot_nav: "Naviguez au D-pad, stick gauche ou flèches",
  },
};

const DEMO_GAMES = [
  {
    id: "steam:1145360",
    title: "Hades",
    store: "steam",
    store_id: "1145360",
    installed: true,
    playtime_minutes: 2540,
    developer: "Supergiant Games",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/library_hero.jpg",
    cover: "https://cdn.cloudflare.steamstatic.com/steam/apps/1145360/library_600x900.jpg",
  },
  {
    id: "steam:367520",
    title: "Hollow Knight",
    store: "steam",
    store_id: "367520",
    installed: true,
    playtime_minutes: 1860,
    developer: "Team Cherry",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/library_hero.jpg",
    cover: "https://cdn.cloudflare.steamstatic.com/steam/apps/367520/library_600x900.jpg",
  },
  {
    id: "gog:1207664643",
    title: "The Witcher 3: Wild Hunt",
    store: "gog",
    store_id: "1207664643",
    installed: true,
    playtime_minutes: 4920,
    developer: "CD PROJEKT RED",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/292030/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/292030/library_hero.jpg",
  },
  {
    id: "epic:Control",
    title: "Control Ultimate Edition",
    store: "epic",
    store_id: "Control",
    installed: false,
    playtime_minutes: 310,
    developer: "Remedy Entertainment",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/870780/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/870780/library_hero.jpg",
  },
  {
    id: "steam:504230",
    title: "Celeste",
    store: "steam",
    store_id: "504230",
    installed: true,
    playtime_minutes: 980,
    developer: "Maddy Makes Games",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/504230/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/504230/library_hero.jpg",
  },
  {
    id: "amazon:amzn1.adg.product.demo",
    title: "Fallout: New Vegas",
    store: "amazon",
    store_id: "amzn1.adg.product.demo",
    installed: false,
    developer: "Obsidian Entertainment",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/22380/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/22380/library_hero.jpg",
  },
  {
    id: "itch:9901",
    title: "A Short Hike",
    store: "itch",
    store_id: "9901",
    installed: true,
    playtime_minutes: 145,
    developer: "adamgryu",
    banner: "https://cdn.cloudflare.steamstatic.com/steam/apps/1055540/header.jpg",
    hero: "https://cdn.cloudflare.steamstatic.com/steam/apps/1055540/library_hero.jpg",
  },
  {
    id: "manual:openmw",
    title: "Morrowind (OpenMW)",
    store: "manual",
    installed: true,
    playtime_minutes: 620,
    developer: "DRM-free / OpenMW",
  },
];

const DEMO_STORES = [
  { id: "steam", label: "Steam", integration: "full", state: "connected", signed_in: true, engine_installed: true, games: 3, action: "rescan", supports_api_key: true, has_api_key: false, detail: "Installed Steam games are detected automatically. Add a Steam Web API key to also see owned games." },
  { id: "epic", label: "Epic Games", integration: "full", state: "backend-missing", signed_in: false, engine_installed: false, backend_tool: "legendary", games: 1, action: "connect", supports_api_key: false, has_api_key: false, detail: "One click to connect: OmniPlay installs Legendary and opens the Epic Games sign-in window." },
  { id: "gog", label: "GOG", integration: "full", state: "connected", signed_in: true, username: "DemoPlayer", engine_installed: true, backend_tool: "gogdl", games: 1, action: "disconnect", supports_api_key: false, has_api_key: false, detail: "Connected as DemoPlayer. Games install and launch right inside OmniPlay." },
  { id: "amazon", label: "Amazon Prime Gaming", integration: "full", state: "ready", signed_in: false, engine_installed: true, backend_tool: "nile", games: 1, action: "connect", supports_api_key: false, has_api_key: false, detail: "Sign in to Amazon Prime Gaming directly inside OmniPlay to sync, install and launch your games." },
  { id: "itch", label: "itch.io", integration: "full", state: "connected", signed_in: false, engine_installed: true, games: 1, action: "rescan", supports_api_key: true, has_api_key: false, detail: "Installed itch.io games are detected automatically. Add an itch.io API key to also list owned games." },
  { id: "ea", label: "EA app", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "ubisoft", label: "Ubisoft Connect", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "xbox", label: "Xbox", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "battlenet", label: "Battle.net", integration: "detect-only", state: "detect-only", signed_in: false, engine_installed: true, games: 0, action: "rescan", supports_api_key: false, has_api_key: false, detail: "Installed games are detected automatically once the official client is present." },
  { id: "manual", label: "Manual", integration: "full", state: "manual", signed_in: false, engine_installed: true, games: 1, action: "add-manual", supports_api_key: false, has_api_key: false, detail: "Browse for any executable or drag & drop games right onto OmniPlay." },
];

// Full feature catalog — every core module is represented here.
const ADVANCED_FEATURES = [
  ["Stores & library", [
    ["Steam local & owned", "steam", "working", "Scans Steam libraries automatically; optional Web API key adds owned games.", "stores"],
    ["Steam owned games", "steam_owned", "working", "Fetches owned-but-not-installed Steam games with your Steam Web API key.", "stores"],
    ["Backend engine installer", "backend_install", "working", "Downloads official Legendary/gogdl/Nile binaries into OmniPlay, SHA-256 verified.", "stores"],
    ["Epic / GOG / Amazon backends", "backends", "working", "In-app WebView sign-in, JSON libraries with covers, in-app downloads, and Proton/umu launch.", "stores"],
    ["Stores overview", "stores", "working", "Honest connection status, real SVG brand logos, one-click sign-in and account management.", "stores"],
    ["itch.io library", "itch", "working", "Installed games read from the official app; owned library with your API key.", "stores"],
    ["Detect-only stores", "detect", "working", "EA, Ubisoft, Xbox, Battle.net: installed games detected, official client hand-off.", "stores"],
    ["Manual games & OS import", "manual", "working", "Native file picker, drag & drop, and 1-click OS shortcut import.", "stores"],
    ["Artwork search & local cache", "artwork", "working", "Free real cover/hero search (Steam Store + SteamGridDB) and custom image import in Game Settings.", "game-settings"],
    ["Persisted configuration", "config", "working", "App configuration, install folder, API keys, and per-game launch options saved on disk.", "settings"],
    ["Cover art & ProtonDB", "metadata", "working", "Steam/Epic/GOG/Amazon artwork + live ProtonDB compatibility lookup.", "game-settings"],
    ["Smart collections & duplicates", "collections", "working", "Automatic multi-store duplicate merging + Unplayed / Installed / Favorites views.", "settings"],
    ["Edition comparison", "editions", "logic", "Compare editions across stores before buying twice."],
    ["Library page export", "export", "logic", "Shareable HTML library page and release reminders (CLI export)."],
    ["Import Playnite / Heroic", "extras", "logic", "Import parsers for Playnite and Heroic libraries."],
  ]],
  ["Playing", [
    ["Gaming Mode & Quick Console", "gaming_mode", "working", "Reversible High Performance power plan, sleep inhibitor, opt-in background app pausing, and live telemetry.", "quick"],
    ["Play / launch profiles", "launch", "working", "Native, store URI hand-off, Proton/umu, Wine and macOS wrapper profiles."],
    ["Per-game settings & upscaling", "upscale", "working", "GameMode, MangoHud, gamescope FSR, OptiScaler with anti-cheat warning.", "game-settings"],
    ["Proton builds", "proton", "working", "Steam and custom builds detected, GE-Proton preferred, umu-launcher when present.", "settings"],
    ["GE-Proton download", "geproton", "working", "One-click download & install of latest GE-Proton in Settings → Proton.", "settings"],
    ["Proton health / rollback", "proton_health", "logic", "Repeated crashes on a new Proton build trigger rollback to the working one."],
    ["Anti-cheat status", "anticheat", "logic", "Linux anti-cheat compatibility shown before launch; never circumvention."],
    ["Community fixes", "fixes", "logic", "Reversible FPS unlocks, ultrawide and Proton tweaks."],
    ["FPS overlay", "overlay", "working", "MangoHud toggle per game in Game Settings."],
    ["Game mode & captures", "gamemode", "working", "Feral GameMode toggle per game in Game Settings."],
    ["Instant resume", "suspend", "logic", "Honest per platform: suspend on Linux handhelds, relaunch-only on Windows/macOS."],
    ["Guides & maps overlay", "guides", "logic", "Your bookmarks and guide files, ordered for the overlay."],
    ["Spectator mode", "spectator", "logic", "Watch-only guests, promotable to co-op input."],
    ["Emulators & Switch 1", "emulators", "working", "Switch 1 (Ryujinx, Eden, Citron, Sudachi, Suyu, Torzu, Yuzu) + multi-console ROM scanner & direct launch.", "tools"],
    ["Recomp Launcher", "recomp", "working", "Integrated launcher for static recompilations (Zelda64Recomp, UnleashedRecomp, Ship of Harkinian, OpenGOAL, SM64…).", "tools"],
    ["Controller remapping & glyphs", "controllers", "working", "Auto Xbox/PlayStation/Nintendo glyphs, UI sounds, deadzone, remapping & rumble.", "settings"],
    ["Graphics recommendations", "graphics", "logic", "Recommended settings per game and machine."],
  ]],
  ["Saves, sync and streaming", [
    ["Universal Save Sync", "savesync", "working", "Snapshot game save folders to your NAS / Nextcloud / USB folder in Console Hub → Save Sync.", "tools"],
    ["Transfer between Ally and PC", "transfer", "logic", "Resume-aware LAN transfer planning; files move, licenses never do."],
    ["Stream & Wake-on-LAN", "streaming", "working", "Wake your host PC (WoL) and launch Moonlight stream in Console Hub → Streaming.", "tools"],
    ["Dedicated servers on my NAS", "servers", "logic", "Docker Compose generation for Minecraft, Valheim, Terraria, Factorio, Palworld."],
    ["LAN party & family library", "lanparty", "logic", "Common games across peers ranked by readiness."],
    ["Downloads & updates queue", "downloads", "working", "Live in-app downloads with progress bar, speed, ETA and cancel.", "downloads"],
    ["Mods", "mods", "logic", "Workshop/Nexus/manual tracking, load order, file-conflict detection."],
  ]],
  ["Profiles, stats and fun", [
    ["Profiles & kids mode", "profiles", "logic", "Living-room profiles, kids mode, screen-time limits."],
    ["Playtime & achievements", "stats", "working", "Real session playtime tracked automatically when your game exits."],
    ["Playtime tracking", "playtime", "working", "Local session history persisted per game."],
    ["Wishlist, prices & free games", "wishlist", "logic", "Best price, historical low, alerts, free-game claim deadlines."],
    ["Random pick (Surprise Me!)", "shuffle", "working", "Pick a random game in 1 click from the Quick Console panel.", "quick"],
    ["Gaming journal", "journal", "logic", "Sessions, notes, streaks, Markdown export. Local only."],
    ["Annual Wrapped recap", "wrapped", "logic", "Your year in games, plus community translation pack validation."],
    ["Soundtracks & artbooks", "media_extras", "logic", "Extras grouped per game."],
    ["Ambient lighting & phone screen", "ambience", "logic", "Hue/WLED/Nanoleaf color logic and phone second-screen model."],
  ]],
  ["System", [
    ["Handheld battery & performance", "handheld", "working", "Live battery, power profile and free storage telemetry in Quick Console.", "quick"],
    ["Storage & Disk cleanup", "cleanup", "working", "Storage breakdown by game + 1-click orphan Proton prefix cleanup in Console Hub.", "tools"],
    ["Themes", "themes", "working", "Accent themes and accessibility text scaling in Settings → Appearance.", "settings"],
    ["Automatic updates", "updates", "working", "Signed OTA updates from GitHub Releases, stable/prerelease channels.", "updates"],
  ]],
];

const SETTINGS_DEFAULTS = {
  language: "en",
  startFullscreen: true,
  confirmQuit: true,
  advancedDefault: false,
  theme: "violet",
  tileSize: "standard",
  backdrop: true,
  animations: true,
  showClock: true,
  scanFolders: [],
  hideNotInstalled: false,
  mergeDupes: true,
  glyphs: "auto",
  uiSounds: true,
  downloadDir: "",
  downloadLimit: 0,
  downloadParallel: 2,
  downloadPausePlay: true,
  deadzone: 0.5,
  mapping: { a: "play", b: "back", x: "favorite", y: "settings" },
  protonDefault: "",
  umu: true,
};

let settings = {
  ...SETTINGS_DEFAULTS,
  ...JSON.parse(localStorage.getItem("omniplay-settings") || "{}"),
  mapping: {
    ...SETTINGS_DEFAULTS.mapping,
    ...(JSON.parse(localStorage.getItem("omniplay-settings") || "{}").mapping || {}),
  },
};

function saveSettings() {
  localStorage.setItem("omniplay-settings", JSON.stringify(settings));
}

let games = [];
let storeStatuses = [];
let scanErrors = [];
let rustConfig = null;
let detectedProtons = [];
const activeDownloads = new Map(); // id -> { id, title, store, status, percent, eta, speed, message }
const protonDbCache = new Map(); // appid -> { tier, total_reports }

let section = "recent"; // recent | installed | favorites | all
let filter = "all";
let searchText = "";
let advanced = localStorage.getItem("omniplay-advanced") === "1";
if (localStorage.getItem("omniplay-advanced") === null && settings.advancedDefault) {
  advanced = true;
}
let focusIndex = 0;
let focusRow = 0;
let textScaleIndex = Number(localStorage.getItem("omniplay-text-scale") || 0);

const favorites = new Set(JSON.parse(localStorage.getItem("omniplay-favorites") || "[]"));
const recent = JSON.parse(localStorage.getItem("omniplay-recent") || "[]");
const gameSettings = JSON.parse(localStorage.getItem("omniplay-game-settings") || "{}");
const localPlay = JSON.parse(localStorage.getItem("omniplay-local-play") || "{}");

let toastTimer = null;
function toast(message) {
  const box = document.getElementById("toast");
  box.textContent = message;
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, 7000);
}

function escapeHtml(text) {
  return String(text ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function downloadsInProgress() {
  for (const d of activeDownloads.values()) {
    if (d.status === "downloading") return true;
  }
  return false;
}

function formatPlaytime(mins) {
  if (!mins || mins <= 0) return "";
  if (mins < 60) return `${mins}m`;
  const h = (mins / 60).toFixed(mins >= 600 ? 0 : 1);
  return `${h}h played`;
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return "";
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) return `${gb.toFixed(1)} GB`;
  return `${Math.round(bytes / (1024 * 1024))} MB`;
}

function gameArt(game, kind = "card") {
  if (kind === "hero") return game.hero || game.banner || game.cover || "";
  return game.banner || game.cover || game.hero || "";
}

function applyI18n() {
  const dict = I18N[settings.language] || I18N.en;
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    if (dict[key]) el.textContent = dict[key];
  });
}

// ---- Library loading ------------------------------------------------

async function loadLibrary(refresh = false) {
  if (invoke) {
    try {
      const report = await invoke("scan_report", {
        extraFolders: settings.scanFolders,
        refresh,
      });
      games = report.games || [];
      storeStatuses = report.stores || [];
      scanErrors = report.errors || [];
    } catch (e) {
      games = DEMO_GAMES;
      storeStatuses = DEMO_STORES;
      toast(`Library scan failed: ${e}`);
    }
  } else {
    games = DEMO_GAMES;
    storeStatuses = DEMO_STORES;
  }
  render();
  if (!document.getElementById("stores").hidden) renderStores();
}

function searched(list) {
  let out = list;
  if (settings.mergeDupes) {
    const byKey = new Map();
    for (const g of out) {
      const key = g.title.toLowerCase().replace(/[^a-z0-9]/g, "");
      const prev = byKey.get(key);
      if (!prev) {
        byKey.set(key, { ...g, dupStores: [g.store] });
      } else {
        const dupStores = [...new Set([...(prev.dupStores || [prev.store]), g.store])];
        // Prefer installed copy, or copy with artwork.
        const pick = g.installed && !prev.installed ? g : prev;
        byKey.set(key, { ...pick, dupStores });
      }
    }
    out = [...byKey.values()];
  }
  if (settings.hideNotInstalled) {
    out = out.filter((g) => g.installed);
  }
  if (filter !== "all") {
    out = out.filter((g) => g.store === filter || (g.dupStores && g.dupStores.includes(filter)));
  }
  const q = searchText.trim().toLowerCase();
  if (q) {
    out = out.filter(
      (g) =>
        g.title.toLowerCase().includes(q) ||
        (g.developer && g.developer.toLowerCase().includes(q)) ||
        (STORE_LABELS[g.store] || g.store).toLowerCase().includes(q)
    );
  }
  return out;
}

function homeRows() {
  const pool = searched(games);
  const rows = [];
  const recentOrder = (a, b) => {
    const la = a.last_played || (recent.indexOf(a.id) >= 0 ? 1e12 - recent.indexOf(a.id) : 0);
    const lb = b.last_played || (recent.indexOf(b.id) >= 0 ? 1e12 - recent.indexOf(b.id) : 0);
    return lb - la;
  };
  const cont = pool
    .filter((g) => g.installed || recent.includes(g.id) || g.last_played)
    .sort(recentOrder)
    .slice(0, 14);
  if (cont.length) rows.push({ id: "continue", title: "Continue playing", items: cont });

  const favs = pool.filter((g) => favorites.has(g.id) || g.favorite);
  if (favs.length) rows.push({ id: "favorites", title: "Favorites", items: favs });

  const notInstalled = pool.filter((g) => !g.installed);
  if (notInstalled.length) {
    rows.push({ id: "ready", title: "Ready to install", items: notInstalled.slice(0, 20) });
  }

  const allSorted = [...pool].sort((a, b) => a.title.localeCompare(b.title));
  if (allSorted.length && !cont.length) {
    rows.push({ id: "library", title: "Your library", items: allSorted });
  }

  // Stores quick-access row
  const storeCards = (storeStatuses.length ? storeStatuses : DEMO_STORES)
    .filter((s) => s.integration === "full" || s.games > 0)
    .map((s) => ({
      isStoreTile: true,
      id: `store-tile:${s.id}`,
      store: s.id,
      title: s.label,
      subtitle: s.signed_in
        ? `${s.games} game${s.games === 1 ? "" : "s"}`
        : s.games > 0
          ? `${s.games} installed`
          : "Connect",
    }));
  if (storeCards.length && !searchText.trim()) {
    rows.push({ id: "stores", title: "Stores", items: storeCards });
  }
  return rows;
}

function visibleGames() {
  const pool = searched(games);
  if (section === "installed") return pool.filter((g) => g.installed);
  if (section === "favorites") return pool.filter((g) => favorites.has(g.id) || g.favorite);
  if (section === "unplayed") return pool.filter((g) => !g.playtime_minutes && !localPlay[g.id]);
  return pool;
}

function focusedItem() {
  if (section === "recent") {
    const rows = homeRows();
    const row = rows[focusRow] || rows[0];
    if (!row) return null;
    return row.items[focusIndex] || row.items[0] || null;
  }
  const list = visibleGames();
  return list[focusIndex] || list[0] || null;
}

// ---- Rendering ------------------------------------------------------

function renderSections() {
  const nav = document.getElementById("sections");
  const tabs = [
    ["recent", "Home"],
    ["all", `All (${games.length})`],
    ["installed", `Installed (${games.filter((g) => g.installed).length})`],
    ["favorites", "Favorites"],
    ["unplayed", "Unplayed"],
  ];
  nav.innerHTML = tabs
    .map(
      ([id, label]) =>
        `<button type="button" data-section="${id}" class="${section === id ? "active" : ""}">${label}</button>`
    )
    .join("");
  nav.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      playUiSound("move");
      section = btn.dataset.section;
      focusRow = 0;
      focusIndex = 0;
      closeAllPanels();
      render();
    });
  });
}

function renderFilters() {
  const nav = document.getElementById("filters");
  const show = section !== "recent" || advanced;
  nav.hidden = !show || !!openPanel();
  if (nav.hidden) return;
  const counts = {};
  for (const g of games) counts[g.store] = (counts[g.store] || 0) + 1;
  const entries = [["all", `All stores (${games.length})`]];
  for (const [id, count] of Object.entries(counts)) {
    entries.push([id, `${STORE_LABELS[id] || id} (${count})`]);
  }
  nav.innerHTML = entries
    .map(
      ([id, label]) =>
        `<button type="button" data-filter="${id}" class="${filter === id ? "active" : ""}">${escapeHtml(label)}</button>`
    )
    .join("");
  nav.querySelectorAll("button").forEach((btn) => {
    btn.addEventListener("click", () => {
      playUiSound("move");
      filter = btn.dataset.filter;
      focusIndex = 0;
      render();
    });
  });
}

function renderHero(item) {
  const hero = document.getElementById("hero");
  const ambient = document.getElementById("ambient");
  if (!item || item.isStoreTile) {
    hero.hidden = true;
    return;
  }
  hero.hidden = false;
  const art = gameArt(item, "hero");
  const bg = document.getElementById("hero-bg");
  const artEl = document.getElementById("hero-art");
  if (art) {
    const cssUrl = `url("${art.replace(/"/g, '\\"')}")`;
    bg.style.backgroundImage = cssUrl;
    artEl.style.backgroundImage = cssUrl;
    artEl.style.opacity = "0.82";
    if (settings.backdrop) ambient.style.backgroundImage = cssUrl;
  } else {
    const tint = STORE_COLORS[item.store] || "#4f46e5";
    bg.style.backgroundImage = `linear-gradient(135deg, ${tint}, #0b1020)`;
    artEl.style.backgroundImage = "none";
    artEl.style.opacity = "0";
  }

  const chip = document.getElementById("hero-store");
  const storeName = STORE_LABELS[item.store] || item.store;
  const multi = item.dupStores && item.dupStores.length > 1 ? ` +${item.dupStores.length - 1}` : "";
  chip.innerHTML = `${storeLogoSvg(item.store)}${escapeHtml(storeName + multi)}`;
  chip.style.background = STORE_COLORS[item.store] || "var(--accent)";

  const statePill = document.getElementById("hero-state-pill");
  const dl = activeDownloads.get(item.id);
  if (dl && dl.status === "downloading") {
    statePill.hidden = false;
    statePill.textContent = `Downloading ${Math.round(dl.percent || 0)}%`;
  } else {
    statePill.hidden = false;
    statePill.textContent = item.installed ? "Installed" : "Not installed";
  }

  const pdbPill = document.getElementById("hero-protondb-pill");
  if (item.store === "steam" && item.store_id && protonDbCache.has(item.store_id)) {
    const r = protonDbCache.get(item.store_id);
    pdbPill.hidden = false;
    pdbPill.textContent = `ProtonDB: ${r.tier}`;
  } else {
    pdbPill.hidden = true;
  }

  document.getElementById("hero-title").textContent = item.title;
  const metaParts = [];
  if (item.developer) metaParts.push(item.developer);
  const pt = formatPlaytime(item.playtime_minutes);
  if (pt) metaParts.push(pt);
  const sz = formatBytes(item.install_size);
  if (sz) metaParts.push(sz);
  document.getElementById("hero-meta").textContent =
    metaParts.join("  •  ") || (item.installed ? "Ready to play" : "Ready to install");

  const noteEl = document.getElementById("hero-note");
  if (item.note) {
    noteEl.textContent = item.note;
    noteEl.hidden = false;
  } else {
    noteEl.hidden = true;
  }

  const dlBar = document.getElementById("hero-dl-bar");
  const playBtn = document.getElementById("hero-play");
  if (dl && dl.status === "downloading") {
    dlBar.hidden = false;
    const pct = Math.min(100, Math.max(0, dl.percent || 0));
    document.getElementById("hero-dl-fill").style.width = `${pct}%`;
    const parts = [`${pct.toFixed(1)}%`];
    if (dl.speed) parts.push(dl.speed);
    if (dl.eta) parts.push(`ETA ${dl.eta}`);
    document.getElementById("hero-dl-text").textContent = parts.join(" • ");
    playBtn.textContent = "✕ Cancel download";
  } else {
    dlBar.hidden = true;
    playBtn.textContent = item.installed ? "▶ Play" : "⬇ Install";
  }

  const isFav = favorites.has(item.id) || item.favorite;
  document.getElementById("hero-fav").textContent = isFav ? "★ Favorited" : "☆ Favorite";
}

function cardHtml(item, focused, rowIdx, idx) {
  const tint = STORE_COLORS[item.store] || "#4f46e5";
  if (item.isStoreTile) {
    return `
      <article class="card store-tile ${focused ? "focused" : ""}" data-row="${rowIdx}" data-idx="${idx}" style="--card-tint:${tint}">
        <div class="card-art">
          <span class="store-monogram">${storeLogoSvg(item.store)}</span>
        </div>
        <div class="card-body">
          <h4 class="title">${escapeHtml(item.title)}</h4>
          <div class="card-foot">
            <span class="card-meta">${escapeHtml(item.subtitle)}</span>
            <button type="button" class="play-button">Open</button>
          </div>
        </div>
      </article>`;
  }
  const art = gameArt(item, "card");
  const dl = activeDownloads.get(item.id);
  const isDl = dl && dl.status === "downloading";
  const stateLabel = isDl
    ? `${Math.round(dl.percent || 0)}%`
    : item.dupStores && item.dupStores.length > 1
      ? `${item.dupStores.length} stores`
      : item.installed
        ? "Installed"
        : "Cloud";
  const stateClass = isDl ? "downloading" : item.installed ? "installed" : "";
  const meta = formatPlaytime(item.playtime_minutes) || (item.developer || "");
  const btnLabel = isDl ? "Downloading" : item.installed ? "▶ Play" : "⬇ Install";
  return `
    <article class="card ${focused ? "focused" : ""}" data-row="${rowIdx}" data-idx="${idx}" style="--card-tint:${tint}">
      <div class="card-art">
        ${
          art
            ? `<img src="${escapeHtml(art)}" alt="" loading="lazy">`
            : `<div class="card-fallback">${escapeHtml(item.title)}</div>`
        }
        <span class="store-badge" style="background:${tint}">${storeLogoSvg(item.store)}${escapeHtml(STORE_LABELS[item.store] || item.store)}</span>
        <span class="card-state ${stateClass}">${escapeHtml(stateLabel)}</span>
        ${isDl ? `<div class="card-dl-strip"><span style="width:${Math.min(100, dl.percent || 0)}%"></span></div>` : ""}
      </div>
      <div class="card-body">
        <h4 class="title">${escapeHtml(item.title)}</h4>
        <div class="card-foot">
          <span class="card-meta">${escapeHtml(meta)}</span>
          <button type="button" class="play-button">${btnLabel}</button>
        </div>
      </div>
    </article>`;
}

function render() {
  renderSections();
  renderFilters();
  const grid = document.getElementById("grid");
  const empty = document.getElementById("empty");
  const main = document.querySelector("main");
  const panelOpen = !!openPanel();
  main.hidden = panelOpen;
  if (panelOpen) return;

  if (section === "recent") {
    const rows = homeRows();
    grid.classList.remove("grid-mode");
    if (!rows.length) {
      grid.innerHTML = "";
      empty.hidden = false;
      renderHero(null);
      return;
    }
    empty.hidden = true;
    focusRow = Math.max(0, Math.min(focusRow, rows.length - 1));
    focusIndex = Math.max(0, Math.min(focusIndex, rows[focusRow].items.length - 1));
    grid.innerHTML = rows
      .map(
        (row, rIdx) => `
      <div class="tile-row">
        <div class="row-head">
          <h3>${escapeHtml(row.title)}</h3>
          <span class="row-count">${row.items.length}</span>
        </div>
        <div class="row-strip">
          ${row.items.map((item, i) => cardHtml(item, rIdx === focusRow && i === focusIndex, rIdx, i)).join("")}
        </div>
      </div>`
      )
      .join("");
    renderHero(focusedItem());
  } else {
    const list = visibleGames();
    grid.classList.add("grid-mode");
    if (!list.length) {
      grid.innerHTML = "";
      empty.hidden = false;
      renderHero(null);
      return;
    }
    empty.hidden = true;
    focusRow = 0;
    focusIndex = Math.max(0, Math.min(focusIndex, list.length - 1));
    grid.innerHTML = list.map((item, i) => cardHtml(item, i === focusIndex, 0, i)).join("");
    renderHero(list[focusIndex]);
  }

  grid.querySelectorAll(".card").forEach((card) => {
    const r = Number(card.dataset.row);
    const i = Number(card.dataset.idx);
    card.addEventListener("click", (e) => {
      const clickedPlay = e.target.closest(".play-button");
      const alreadyFocused = focusRow === r && focusIndex === i;
      focusRow = r;
      focusIndex = i;
      render();
      if (clickedPlay || alreadyFocused) playFocused();
    });
  });

  const focusedEl = grid.querySelector(".card.focused");
  if (focusedEl) focusedEl.scrollIntoView({ block: "nearest", inline: "nearest" });
}

// ---- Actions: Play, Install, Cancel, Favorite -----------------------

function move(dx, dy) {
  if (section === "recent") {
    const rows = homeRows();
    if (!rows.length) return;
    if (dy !== 0) {
      focusRow = Math.max(0, Math.min(rows.length - 1, focusRow + dy));
      focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex));
    }
    if (dx !== 0) {
      focusIndex = Math.max(0, Math.min(rows[focusRow].items.length - 1, focusIndex + dx));
    }
    render();
    return;
  }
  const list = visibleGames();
  if (!list.length) return;
  const grid = document.getElementById("grid");
  const cols = Math.max(1, getComputedStyle(grid).gridTemplateColumns.split(" ").length);
  focusIndex = Math.max(0, Math.min(list.length - 1, focusIndex + dx + dy * cols));
  render();
}

async function playFocused() {
  const item = focusedItem();
  if (!item) return;
  if (item.isStoreTile) {
    openStores(false);
    return;
  }
  const dl = activeDownloads.get(item.id);
  if (dl && dl.status === "downloading") {
    if (invoke) {
      try {
        toast(await invoke("cancel_download", { id: item.id }));
      } catch (e) {
        toast(`Could not cancel: ${e}`);
      }
    }
    return;
  }
  if (invoke) {
    try {
      const cmd = item.installed ? "launch_game" : "install_game";
      const message = await invoke(cmd, { id: item.id });
      toast(message);
    } catch (e) {
      toast(`Could not launch ${item.title}: ${e}`);
      return;
    }
  } else {
    toast(item.installed ? `Demo mode: launching ${item.title}…` : `Demo mode: installing ${item.title}…`);
  }
  if (item.installed) {
    const idx = recent.indexOf(item.id);
    if (idx >= 0) recent.splice(idx, 1);
    recent.unshift(item.id);
    localStorage.setItem("omniplay-recent", JSON.stringify(recent.slice(0, 40)));
    localPlay[item.id] = (localPlay[item.id] || 0) + 1;
    localStorage.setItem("omniplay-local-play", JSON.stringify(localPlay));
  }
}

function toggleFavorite() {
  const item = focusedItem();
  if (!item || item.isStoreTile) return;
  if (favorites.has(item.id)) favorites.delete(item.id);
  else favorites.add(item.id);
  localStorage.setItem("omniplay-favorites", JSON.stringify([...favorites]));
  render();
}

// ---- Panels ---------------------------------------------------------

const PANEL_IDS = ["stores", "downloads-panel", "quick-panel", "tools-panel", "settings", "updates", "advanced", "game-settings"];

function openPanel() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el && !el.hidden) return el;
  }
  return null;
}

function closeAllPanels() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el) el.hidden = true;
  }
  document.getElementById("feature-panel").hidden = true;
  updateRailActive("guide-home");
}

function showOnlyPanel(panelId, railId) {
  closeAllPanels();
  document.getElementById(panelId).hidden = false;
  if (railId) updateRailActive(railId);
  render();
  window.scrollTo({ top: 0, behavior: "instant" });
}

function updateRailActive(activeId) {
  document.querySelectorAll("#guide button").forEach((b) => {
    b.classList.toggle("active", b.id === activeId);
  });
}

function back() {
  if (!document.getElementById("quit-dialog").hidden) {
    closeQuitDialog();
    return;
  }
  if (!document.getElementById("firstrun").hidden) {
    dismissFirstRun();
    return;
  }
  if (openPanel()) {
    closeAllPanels();
    render();
    return;
  }
  if (searchText) {
    searchText = "";
    document.getElementById("search").value = "";
    render();
    return;
  }
  requestQuit();
}

// ---- Stores & Accounts (in-app sign-in!) ----------------------------

function openStores(focusManual = false) {
  showOnlyPanel("stores", focusManual ? "guide-add" : "guide-stores");
  renderStores();
  if (focusManual) {
    document.getElementById("manual-title").focus();
  }
}

function renderStores() {
  const list = document.getElementById("stores-list");
  const items = storeStatuses.length ? storeStatuses : DEMO_STORES;
  list.innerHTML = items
    .map((s) => {
      const color = STORE_COLORS[s.id] || "#4f46e5";
      const logo = storeLogoSvg(s.id);
      const pillClass = s.state === "connected" ? "ok" : s.state === "ready" || s.state === "backend-missing" ? "ready" : "";
      const pillText =
        s.state === "connected"
          ? s.username
            ? `Connected · ${s.username}`
            : "Connected"
          : s.state === "backend-missing"
            ? "One-click setup"
            : s.state === "ready"
              ? "Ready to sign in"
              : s.state === "detect-only"
                ? "Local detect"
                : s.state === "manual"
                  ? "Manual"
                  : "Not detected";

      let primaryBtn = "";
      if (s.action === "connect") {
        const label = s.state === "backend-missing" ? "Install & connect" : "Connect";
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="${s.state === "backend-missing" ? "install-backend" : "connect"}">${label}</button>`;
      } else if (s.action === "disconnect") {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="disconnect">Disconnect</button>`;
      } else if (s.action === "add-manual") {
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="add-manual">Add a game</button>`;
      } else {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="rescan">Rescan</button>`;
      }

      const apiKeySection = s.supports_api_key
        ? `<details>
            <summary>${s.has_api_key ? "API key saved — edit" : "Sync owned games (API key)"}</summary>
            <p>${
              s.id === "steam"
                ? "Optional: paste your Steam Web API key (steamcommunity.com/dev/apikey) to also list games you own but haven't installed."
                : "Optional: paste your itch.io API key (itch.io/user/settings/api-keys) to sync your owned library."
            }</p>
            <div class="inline-code-form">
              <input type="password" class="api-key-input" data-store="${s.id}" placeholder="Paste API key…">
              ${s.id === "steam" ? `<input type="text" class="steam-id-input" placeholder="SteamID64 (auto-detected if blank)">` : ""}
              <button type="button" class="btn-primary api-key-save" data-store="${s.id}">Save</button>
            </div>
          </details>`
        : "";

      const fallbackCode =
        (s.id === "gog" || s.id === "epic") && !s.signed_in
          ? `<details>
              <summary>Details &amp; manual code fallback</summary>
              <p>${escapeHtml(s.detail)}</p>
              <div class="inline-code-form">
                <input type="text" class="code-input" data-store="${s.id}" placeholder="Paste authorization code…">
                <button type="button" class="btn-ghost code-submit" data-store="${s.id}">Sign in with code</button>
              </div>
            </details>`
          : !s.supports_api_key
            ? `<details><summary>Details</summary><p>${escapeHtml(s.detail)}</p></details>`
            : "";

      return `
        <article class="store-card ${s.state === "connected" ? "connected" : ""}" data-store-card="${s.id}">
          <div class="store-card-head">
            <div class="store-logo" style="background:${color}">${logo}</div>
            <div class="store-card-meta">
              <h3>${escapeHtml(s.label)} <span class="store-pill ${pillClass}">${escapeHtml(pillText)}</span></h3>
              <p class="store-count">${s.games} game${s.games === 1 ? "" : "s"} in library</p>
            </div>
          </div>
          <progress class="store-progress" data-store-progress="${s.id}" max="100" value="0" hidden></progress>
          ${s.error ? `<p class="store-error">${escapeHtml(s.error)}</p>` : ""}
          <div class="store-actions">${primaryBtn}</div>
          ${apiKeySection}
          ${fallbackCode}
        </article>`;
    })
    .join("");

  list.querySelectorAll(".store-primary").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.store;
      const action = btn.dataset.action;
      const store = items.find((x) => x.id === id);
      if (action === "install-backend") installAndConnect(store, btn);
      else if (action === "connect") connectStore(store, btn);
      else if (action === "disconnect") disconnectStore(store);
      else if (action === "add-manual") document.getElementById("manual-title").focus();
      else rescanStores(true);
    });
  });

  list.querySelectorAll(".code-submit").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const store = btn.dataset.store;
      const input = btn.parentElement.querySelector(".code-input");
      if (!invoke) {
        toast("Demo mode: sign-in works in the installed app.");
        return;
      }
      try {
        toast(await invoke("store_connect_code", { store, code: input.value }));
        input.value = "";
        await loadLibrary(true);
      } catch (e) {
        toast(`Sign-in failed: ${e}`);
      }
    });
  });

  list.querySelectorAll(".api-key-save").forEach((btn) => {
    btn.addEventListener("click", async () => {
      const store = btn.dataset.store;
      const key = btn.parentElement.querySelector(".api-key-input")?.value || "";
      const steamId = btn.parentElement.querySelector(".steam-id-input")?.value || null;
      if (!invoke) {
        toast("Demo mode: API keys are saved in the installed app.");
        return;
      }
      try {
        toast(await invoke("save_store_key", { store, key, steamId }));
        await loadLibrary(true);
      } catch (e) {
        toast(`Could not save key: ${e}`);
      }
    });
  });
}

async function rescanStores(refresh = true) {
  const status = document.getElementById("stores-status");
  status.hidden = false;
  status.textContent = "Scanning all connected stores…";
  await loadLibrary(refresh);
  status.textContent = `Found ${games.length} game${games.length === 1 ? "" : "s"}.`;
}

async function installAndConnect(store, button) {
  if (!invoke) {
    toast(`Demo mode: ${store.label} installs its engine and signs in inside the app.`);
    return;
  }
  button.disabled = true;
  button.textContent = "Installing engine…";
  try {
    toast(await invoke("install_backend", { store: store.id }));
    button.textContent = "Opening sign-in…";
    toast(await invoke("store_connect", { store: store.id }));
  } catch (e) {
    toast(`Could not connect ${store.label}: ${e}`);
  } finally {
    button.disabled = false;
    renderStores();
  }
}

async function connectStore(store, button) {
  if (!invoke) {
    toast(`Demo mode: ${store.label} opens an in-app sign-in window.`);
    return;
  }
  if (button) {
    button.disabled = true;
    button.textContent = "Opening sign-in…";
  }
  try {
    toast(await invoke("store_connect", { store: store.id }));
  } catch (e) {
    toast(`Could not open ${store.label} sign-in: ${e}`);
  } finally {
    if (button) button.disabled = false;
    renderStores();
  }
}

async function disconnectStore(store) {
  if (!invoke) {
    toast(`Demo mode: disconnected ${store.label}.`);
    return;
  }
  try {
    toast(await invoke("store_disconnect", { store: store.id }));
    await loadLibrary(true);
  } catch (e) {
    toast(`Could not disconnect ${store.label}: ${e}`);
  }
}

// ---- Live Downloads panel -------------------------------------------

function openDownloads() {
  showOnlyPanel("downloads-panel", "guide-downloads");
  renderDownloads();
}

function updateDownloadIndicators() {
  const active = [...activeDownloads.values()].filter((d) => d.status === "downloading");
  const pill = document.getElementById("downloads-pill");
  const badge = document.getElementById("guide-dl-badge");
  if (active.length) {
    pill.hidden = false;
    badge.hidden = false;
    badge.textContent = String(active.length);
    const first = active[0];
    const pct = Math.round(first.percent || 0);
    document.getElementById("downloads-pill-text").textContent =
      active.length === 1 ? `${first.title} · ${pct}%` : `${active.length} downloads · ${pct}%`;
  } else {
    pill.hidden = true;
    badge.hidden = true;
  }
  if (!document.getElementById("downloads-panel").hidden) renderDownloads();
  renderHero(focusedItem());
}

function renderDownloads() {
  const box = document.getElementById("downloads-list");
  const items = [...activeDownloads.values()];
  if (!items.length) {
    box.innerHTML = `<p class="setting-hint">No downloads yet. Pick any un-installed Epic, GOG, or Amazon game and press Install.</p>`;
    return;
  }
  box.innerHTML = items
    .map((d) => {
      const pct = Math.min(100, Math.max(0, d.percent || 0));
      const info =
        d.status === "downloading"
          ? [`${pct.toFixed(1)}%`, d.speed, d.eta ? `ETA ${d.eta}` : ""].filter(Boolean).join(" • ")
          : d.message || d.status;
      return `
        <div class="dl-item">
          <div class="dl-item-head">
            <div>
              <div class="dl-item-title">${escapeHtml(d.title)}</div>
              <div class="dl-item-sub">${escapeHtml(STORE_LABELS[d.store] || d.store)} · ${escapeHtml(info)}</div>
            </div>
            ${
              d.status === "downloading"
                ? `<button type="button" class="btn-danger dl-cancel" data-id="${escapeHtml(d.id)}">Cancel</button>`
                : ""
            }
          </div>
          ${d.status === "downloading" ? `<div class="dl-track"><div class="dl-fill" style="width:${pct}%"></div></div>` : ""}
        </div>`;
    })
    .join("");
  box.querySelectorAll(".dl-cancel").forEach((btn) => {
    btn.addEventListener("click", async () => {
      if (!invoke) return;
      try {
        toast(await invoke("cancel_download", { id: btn.dataset.id }));
      } catch (e) {
        toast(String(e));
      }
    });
  });
}

// ---- Game settings modal --------------------------------------------

let currentSettingsGame = null;

async function openGameSettings() {
  const item = focusedItem();
  if (!item || item.isStoreTile) return;
  currentSettingsGame = item;
  showOnlyPanel("game-settings", null);
  document.getElementById("settings-title").textContent = item.title;
  document.getElementById("settings-subtitle").textContent =
    `${STORE_LABELS[item.store] || item.store} · ${item.installed ? "Installed" : "Not installed"}`;

  // Populate Proton dropdown
  const pSel = document.getElementById("settings-proton");
  pSel.innerHTML = `<option value="">Default (GE-Proton preferred)</option>` +
    detectedProtons.map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`).join("");

  // Load persisted Rust options + local upscale preferences
  let rustOpts = { proton: "", args: "", env: "", gamemode: false, mangohud: false, gamescope: false, gamescope_resolution: "", offline: false };
  if (invoke) {
    try {
      rustOpts = await invoke("get_game_options", { id: item.id });
    } catch { /* ignore */ }
  }
  const local = gameSettings[item.id] || {};
  pSel.value = rustOpts.proton || local.proton || "";
  document.getElementById("settings-options").value = rustOpts.args || local.options || "";
  document.getElementById("settings-env").value = rustOpts.env || "";
  document.getElementById("settings-prefix").value = local.prefix || "";
  document.getElementById("settings-gamemode").checked = !!rustOpts.gamemode;
  document.getElementById("settings-mangohud").checked = !!rustOpts.mangohud;
  document.getElementById("settings-gamescope").checked = !!rustOpts.gamescope;
  document.getElementById("settings-offline").checked = !!rustOpts.offline;
  document.getElementById("settings-upscaler").value = local.upscaler || "none";
  document.getElementById("settings-quality").value = String(local.quality ?? 2);
  document.getElementById("settings-render").value = local.render || "";
  document.getElementById("settings-output").value = rustOpts.gamescope_resolution || local.output || "";
  document.getElementById("settings-optiscaler-ack").checked = !!local.optiscalerAck;
  updateOptiscalerWarning();

  const ptEl = document.getElementById("settings-playtime");
  const ptText = formatPlaytime(item.playtime_minutes);
  const launches = localPlay[item.id] || 0;
  ptEl.textContent = ptText
    ? `Playtime: ${ptText}${launches ? ` (${launches} launch${launches === 1 ? "" : "es"} from OmniPlay)` : ""}`
    : launches
      ? `Launched ${launches} time${launches === 1 ? "" : "s"} from OmniPlay`
      : "No playtime recorded yet.";

  const pdbEl = document.getElementById("settings-protondb");
  if (item.store === "steam" && item.store_id && invoke) {
    pdbEl.textContent = "Checking ProtonDB…";
    try {
      const rating = await invoke("fetch_protondb", { appid: Number(item.store_id) });
      protonDbCache.set(item.store_id, rating);
      pdbEl.textContent = `ProtonDB rating: ${rating.tier.toUpperCase()} (${rating.total_reports} reports)`;
    } catch {
      pdbEl.textContent = "ProtonDB rating unavailable.";
    }
  } else {
    pdbEl.textContent = "";
  }

  const uninstallBtn = document.getElementById("settings-uninstall");
  uninstallBtn.hidden = !(
    item.installed &&
    ["steam", "epic", "gog", "amazon", "manual"].includes(item.store)
  );
}

function updateOptiscalerWarning() {
  const show = document.getElementById("settings-upscaler").value === "optiscaler";
  document.getElementById("settings-upscale-warning").hidden = !show;
}

// ---- Advanced catalog -----------------------------------------------

function renderAdvanced() {
  const list = document.getElementById("advanced-list");
  list.innerHTML = ADVANCED_FEATURES.map(
    ([group, items]) => `
    <div class="adv-group">
      <h3>${escapeHtml(group)}</h3>
      <div class="adv-cards">
        ${items
          .map(
            ([label, mod, state, detail, action]) => `
          <button type="button" class="adv-card ${state}" data-label="${escapeHtml(label)}" data-state="${state}" data-detail="${escapeHtml(detail)}" data-action="${action || ""}">
            <strong>${escapeHtml(label)}</strong>
            <span>${state === "working" ? "Ready" : "Core logic"} · ${escapeHtml(mod)}</span>
          </button>`
          )
          .join("")}
      </div>
    </div>`
  ).join("");
  list.querySelectorAll(".adv-card").forEach((btn) => {
    btn.addEventListener("click", () =>
      openFeature(btn.dataset.label, btn.dataset.state, btn.dataset.detail, btn.dataset.action)
    );
  });
}

function openFeature(label, state, detail, action) {
  const panel = document.getElementById("feature-panel");
  panel.hidden = false;
  document.getElementById("feature-title").textContent = label;
  document.getElementById("feature-status").textContent =
    state === "working" ? "Status: Ready to use" : "Status: Core logic implemented";
  document.getElementById("feature-detail").textContent = detail;
  const actBtn = document.getElementById("feature-action");
  if (action) {
    actBtn.hidden = false;
    actBtn.textContent =
      action === "stores"
        ? "Open Stores"
        : action === "downloads"
          ? "Open Downloads"
          : action === "quick"
            ? "Open Gaming Mode"
            : action === "tools"
              ? "Open Console Hub"
              : action === "updates"
                ? "Open Updates"
                : action === "game-settings"
                  ? "Open Game Settings"
                  : "Open Settings";
    actBtn.onclick = () => {
      if (action === "stores") openStores(false);
      else if (action === "downloads") openDownloads();
      else if (action === "quick") openQuickPanel();
      else if (action === "tools") openToolsPanel("emulators");
      else if (action === "updates") showOnlyPanel("updates", "guide-updates");
      else if (action === "game-settings") openGameSettings();
      else openSettings();
    };
  } else {
    actBtn.hidden = true;
  }
  panel.scrollIntoView({ block: "nearest" });
}

// ---- Settings screen ------------------------------------------------

function applySettings() {
  document.body.dataset.theme = settings.theme;
  document.body.dataset.tiles = settings.tileSize;
  document.body.classList.toggle("no-backdrop", !settings.backdrop);
  document.body.classList.toggle("no-anim", !settings.animations);
  document.getElementById("clock").hidden = !settings.showClock;
  applyI18n();
}

function applyTextScale() {
  const scales = [1, 1.25, 1.5];
  const scale = scales[textScaleIndex] || 1;
  document.documentElement.style.setProperty("--text-scale", String(scale));
  localStorage.setItem("omniplay-text-scale", String(textScaleIndex));
}

function openSettings() {
  showOnlyPanel("settings", "guide-settings");
  refreshSettingsDynamic();
}

function renderScanFolders() {
  const ul = document.getElementById("set-scan-folders");
  ul.innerHTML = settings.scanFolders
    .map(
      (f, idx) =>
        `<li><span>${escapeHtml(f)}</span><button type="button" class="btn-ghost" data-rm-folder="${idx}">Remove</button></li>`
    )
    .join("");
  ul.querySelectorAll("[data-rm-folder]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      settings.scanFolders.splice(Number(btn.dataset.rmFolder), 1);
      saveSettings();
      await syncRustConfig();
      renderScanFolders();
      loadLibrary(false);
    });
  });
}

async function syncRustConfig() {
  if (!invoke || !rustConfig) return;
  rustConfig.install_dir = settings.downloadDir || null;
  rustConfig.default_proton = settings.protonDefault || null;
  rustConfig.extra_folders = [...settings.scanFolders];
  try {
    rustConfig = await invoke("save_config", { config: rustConfig });
  } catch (e) {
    toast(`Could not save config: ${e}`);
  }
}

async function refreshSettingsDynamic() {
  const versionEl = document.getElementById("about-version");
  if (invoke) {
    try {
      versionEl.textContent = `v${await invoke("app_version")}`;
    } catch { /* demo */ }
    try {
      rustConfig = await invoke("get_config");
      if (rustConfig.install_dir) {
        settings.downloadDir = rustConfig.install_dir;
        document.getElementById("set-download-dir").value = rustConfig.install_dir;
      }
      if (rustConfig.default_proton) {
        settings.protonDefault = rustConfig.default_proton;
      }
      if (Array.isArray(rustConfig.extra_folders) && rustConfig.extra_folders.length) {
        for (const f of rustConfig.extra_folders) {
          if (!settings.scanFolders.includes(f)) settings.scanFolders.push(f);
        }
        renderScanFolders();
      }
    } catch { /* demo */ }
    try {
      detectedProtons = await invoke("proton_builds");
      const sel = document.getElementById("set-proton-default");
      sel.innerHTML =
        `<option value="">Automatic (GE-Proton preferred)</option>` +
        detectedProtons
          .map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`)
          .join("");
      sel.value = settings.protonDefault || "";
      document.getElementById("set-proton-status").textContent = detectedProtons.length
        ? `${detectedProtons.length} Proton build${detectedProtons.length === 1 ? "" : "s"} detected.`
        : "No Proton builds detected yet. Click Install latest GE-Proton below.";
    } catch { /* demo */ }
  }
}

// ---- Window controls & Quit -----------------------------------------

async function windowCommand(command) {
  if (!invoke) return null;
  try {
    return await invoke(command);
  } catch (e) {
    toast(String(e));
    return null;
  }
}

function requestQuit() {
  if (downloadsInProgress() || settings.confirmQuit) {
    openQuitDialog();
  } else {
    quitNow();
  }
}

function openQuitDialog() {
  const msg = document.getElementById("quit-message");
  msg.textContent = downloadsInProgress()
    ? "A download is in progress. Quitting now will stop active downloads."
    : "Your library and settings are saved.";
  document.getElementById("quit-dialog").hidden = false;
  document.getElementById("quit-cancel").focus();
}

function closeQuitDialog() {
  document.getElementById("quit-dialog").hidden = true;
}

async function quitNow() {
  closeQuitDialog();
  if (invoke) await windowCommand("window_close");
  else toast("Demo mode: quitting works in the installed app.");
}

async function toggleFullscreen() {
  await windowCommand("window_toggle_fullscreen");
}

// ---- Updates & Autostart --------------------------------------------

const updateChannel = document.getElementById("update-channel");
const updateAuto = document.getElementById("update-auto");
const autostartToggle = document.getElementById("autostart-toggle");

updateChannel.value = localStorage.getItem("omniplay-update-channel") || "stable";
updateAuto.checked = localStorage.getItem("omniplay-update-auto") !== "0";

function showUpdateBanner(text) {
  document.getElementById("update-banner-text").textContent = text;
  document.getElementById("update-banner").hidden = false;
}

async function checkForUpdates(announce) {
  const statusEl = document.getElementById("update-status");
  const setStatus = document.getElementById("set-update-status");
  if (!invoke) {
    if (announce) toast("Demo mode: updates run in the installed app.");
    return;
  }
  try {
    const version = await invoke("app_version");
    document.getElementById("update-current").textContent = `Current version: v${version}`;
    const decision = await invoke("check_update", { channel: updateChannel.value });
    if (decision.kind === "update-available") {
      const text = `OmniPlay ${decision.version} is available.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      document.getElementById("update-install").hidden = false;
      showUpdateBanner(text);
    } else if (decision.kind === "up-to-date") {
      const text = `OmniPlay v${version} is up to date.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      if (announce) toast(text);
    } else {
      const text = `New release ${decision.version} available on GitHub Releases.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      if (announce) toast(text);
    }
  } catch (e) {
    if (announce) toast(`Update check failed: ${e}`);
  }
}

async function refreshAutostart() {
  if (!invoke) return;
  try {
    const enabled = await invoke("autostart_status");
    autostartToggle.checked = enabled;
    document.getElementById("set-autostart").checked = enabled;
  } catch { /* ignore */ }
}

// ---- Panel gamepad navigation ---------------------------------------

function panelControls() {
  const panel = openPanel();
  if (!panel) return [];
  return [...panel.querySelectorAll("button, input, select, textarea, summary")].filter(
    (el) => !el.hidden && !el.disabled && el.offsetParent !== null
  );
}

function movePanelFocus(key) {
  const controls = panelControls();
  if (!controls.length) return;
  const i = controls.indexOf(document.activeElement);
  const delta = key === "ArrowDown" || key === "ArrowRight" ? 1 : -1;
  const next = i < 0 ? 0 : (i + delta + controls.length) % controls.length;
  controls[next].focus();
}

// ---- Wire up DOM events ---------------------------------------------

document.getElementById("hero-play").addEventListener("click", playFocused);
document.getElementById("hero-fav").addEventListener("click", toggleFavorite);
document.getElementById("hero-settings").addEventListener("click", openGameSettings);

document.getElementById("guide-home").addEventListener("click", () => {
  closeAllPanels();
  section = "recent";
  render();
});
document.getElementById("guide-stores").addEventListener("click", () => openStores(false));
document.getElementById("guide-downloads").addEventListener("click", openDownloads);
document.getElementById("guide-add").addEventListener("click", () => openStores(true));
document.getElementById("guide-updates").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("guide-advanced").addEventListener("click", () => {
  advanced = !advanced;
  localStorage.setItem("omniplay-advanced", advanced ? "1" : "0");
  if (advanced) {
    renderAdvanced();
    showOnlyPanel("advanced", "guide-advanced");
  } else {
    closeAllPanels();
    render();
  }
});
document.getElementById("guide-settings").addEventListener("click", openSettings);
document.getElementById("guide-fullscreen").addEventListener("click", toggleFullscreen);
document.getElementById("guide-minimize").addEventListener("click", () => windowCommand("window_minimize"));
document.getElementById("guide-quit").addEventListener("click", requestQuit);

document.getElementById("stores-toggle").addEventListener("click", () => openStores(false));
document.getElementById("add-game-toggle").addEventListener("click", () => openStores(true));
document.getElementById("downloads-pill").addEventListener("click", openDownloads);
document.getElementById("updates-toggle").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("mode-toggle").addEventListener("click", () => {
  advanced = !advanced;
  localStorage.setItem("omniplay-advanced", advanced ? "1" : "0");
  document.getElementById("mode-toggle").classList.toggle("active", advanced);
  if (advanced) {
    renderAdvanced();
    showOnlyPanel("advanced", "guide-advanced");
  } else {
    closeAllPanels();
    render();
  }
});
document.getElementById("settings-toggle").addEventListener("click", openSettings);
document.getElementById("empty-stores").addEventListener("click", () => openStores(false));

document.getElementById("win-minimize").addEventListener("click", () => windowCommand("window_minimize"));
document.getElementById("win-fullscreen").addEventListener("click", toggleFullscreen);
document.getElementById("win-close").addEventListener("click", requestQuit);
document.getElementById("quit-cancel").addEventListener("click", closeQuitDialog);
document.getElementById("quit-confirm").addEventListener("click", quitNow);

document.getElementById("stores-rescan").addEventListener("click", () => rescanStores(true));
document.getElementById("stores-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("downloads-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("updates-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("advanced-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("feature-close").addEventListener("click", () => {
  document.getElementById("feature-panel").hidden = true;
});
document.getElementById("settings-close-panel").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("settings-close").addEventListener("click", () => { closeAllPanels(); render(); });

document.getElementById("search").addEventListener("input", (e) => {
  searchText = e.target.value;
  focusRow = 0;
  focusIndex = 0;
  render();
});

document.getElementById("manual-add").addEventListener("click", async () => {
  const title = document.getElementById("manual-title").value.trim();
  const executable = document.getElementById("manual-executable").value.trim();
  const profile = document.getElementById("manual-profile").value;
  const status = document.getElementById("manual-status");
  if (!invoke) {
    status.textContent = "Demo mode: manual games save in the installed app.";
    return;
  }
  try {
    const message = await invoke("add_manual_game", { title, executable, profile });
    status.textContent = message;
    toast(message);
    document.getElementById("manual-title").value = "";
    document.getElementById("manual-executable").value = "";
    await loadLibrary(false);
  } catch (e) {
    status.textContent = String(e);
    toast(String(e));
  }
});

document.getElementById("settings-upscaler").addEventListener("change", updateOptiscalerWarning);

document.getElementById("settings-save").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  const upscaler = document.getElementById("settings-upscaler").value;
  const ack = document.getElementById("settings-optiscaler-ack").checked;
  if (upscaler === "optiscaler" && !ack) {
    toast("Please confirm the anti-cheat warning before enabling OptiScaler.");
    return;
  }
  const options = {
    proton: document.getElementById("settings-proton").value || null,
    args: document.getElementById("settings-options").value.trim(),
    env: document.getElementById("settings-env").value,
    gamemode: document.getElementById("settings-gamemode").checked,
    mangohud: document.getElementById("settings-mangohud").checked,
    gamescope: document.getElementById("settings-gamescope").checked || upscaler === "gamescope-fsr",
    gamescope_resolution: document.getElementById("settings-output").value.trim(),
    offline: document.getElementById("settings-offline").checked,
  };
  gameSettings[currentSettingsGame.id] = {
    proton: options.proton || "",
    options: options.args,
    prefix: document.getElementById("settings-prefix").value.trim(),
    upscaler,
    quality: Number(document.getElementById("settings-quality").value),
    render: document.getElementById("settings-render").value.trim(),
    output: options.gamescope_resolution,
    optiscalerAck: ack,
  };
  localStorage.setItem("omniplay-game-settings", JSON.stringify(gameSettings));
  if (invoke) {
    try {
      toast(await invoke("save_game_options", { id: currentSettingsGame.id, options }));
    } catch (e) {
      toast(String(e));
      return;
    }
  } else {
    toast("Game settings saved.");
  }
  closeAllPanels();
  render();
});

document.getElementById("settings-uninstall").addEventListener("click", async () => {
  if (!currentSettingsGame || !invoke) return;
  try {
    toast(await invoke("uninstall_game", { id: currentSettingsGame.id }));
    closeAllPanels();
    await loadLibrary(true);
  } catch (e) {
    toast(`Uninstall failed: ${e}`);
  }
});

// Settings categories & bindings
document.querySelectorAll("#settings-nav button").forEach((btn) => {
  btn.addEventListener("click", () => {
    const cat = btn.dataset.cat;
    document.querySelectorAll("#settings-nav button").forEach((b) => b.classList.toggle("active", b === btn));
    document.querySelectorAll(".settings-page").forEach((p) => { p.hidden = p.dataset.page !== cat; });
  });
});

function bindSetting(id, key, parse = (el) => (el.type === "checkbox" ? el.checked : el.value), after) {
  const el = document.getElementById(id);
  if (!el) return;
  if (el.type === "checkbox") el.checked = !!settings[key];
  else el.value = settings[key] ?? "";
  el.addEventListener("change", () => {
    settings[key] = parse(el);
    saveSettings();
    applySettings();
    if (after) after(settings[key]);
  });
}

bindSetting("set-language", "language");
bindSetting("set-start-fullscreen", "startFullscreen", undefined, async (value) => {
  if (invoke) {
    try { await invoke("window_set_fullscreen", { fullscreen: value }); } catch (e) { toast(String(e)); }
  }
});
bindSetting("set-confirm-quit", "confirmQuit");
bindSetting("set-advanced-default", "advancedDefault");
bindSetting("set-theme", "theme");
bindSetting("set-tile-size", "tileSize");
bindSetting("set-backdrop", "backdrop");
bindSetting("set-animations", "animations");
bindSetting("set-show-clock", "showClock");
bindSetting("set-hide-not-installed", "hideNotInstalled", undefined, () => render());
bindSetting("set-download-limit", "downloadLimit", (el) => Number(el.value) || 0);
bindSetting("set-download-parallel", "downloadParallel", (el) => Number(el.value) || 2);
bindSetting("set-download-pause-play", "downloadPausePlay");
bindSetting("set-proton-default", "protonDefault", undefined, () => syncRustConfig());
bindSetting("set-umu", "umu");

document.getElementById("set-download-save").addEventListener("click", async () => {
  settings.downloadDir = document.getElementById("set-download-dir").value.trim();
  saveSettings();
  await syncRustConfig();
  toast("Install folder saved.");
});

document.getElementById("set-text-size").value = String(textScaleIndex);
document.getElementById("set-text-size").addEventListener("change", (e) => {
  textScaleIndex = Number(e.target.value) || 0;
  applyTextScale();
});

const dzEl = document.getElementById("set-deadzone");
dzEl.value = String(settings.deadzone);
document.getElementById("set-deadzone-value").textContent = Number(settings.deadzone).toFixed(2);
dzEl.addEventListener("input", () => {
  settings.deadzone = Number(dzEl.value);
  document.getElementById("set-deadzone-value").textContent = settings.deadzone.toFixed(2);
  saveSettings();
});

for (const btn of ["a", "b", "x", "y"]) {
  const sel = document.getElementById(`map-${btn}`);
  sel.value = settings.mapping[btn] || SETTINGS_DEFAULTS.mapping[btn];
  sel.addEventListener("change", () => {
    settings.mapping[btn] = sel.value;
    saveSettings();
  });
}

document.getElementById("set-vibrate").addEventListener("click", () => {
  const pad = [...(navigator.getGamepads?.() || [])].find(Boolean);
  if (pad?.vibrationActuator) {
    pad.vibrationActuator.playEffect("dual-rumble", { duration: 240, strongMagnitude: 0.5, weakMagnitude: 0.4 });
    toast("Controller vibrated.");
  } else {
    toast("No controller with rumble detected.");
  }
});

document.getElementById("set-open-stores").addEventListener("click", () => openStores(false));
document.getElementById("set-rescan").addEventListener("click", () => rescanStores(true));
document.getElementById("set-scan-add").addEventListener("click", async () => {
  const input = document.getElementById("set-scan-folder");
  const folder = input.value.trim();
  if (!folder) return;
  if (!settings.scanFolders.includes(folder)) {
    settings.scanFolders.push(folder);
    saveSettings();
    await syncRustConfig();
    renderScanFolders();
    loadLibrary(false);
  }
  input.value = "";
});

document.getElementById("set-install-ge").addEventListener("click", async () => {
  const btn = document.getElementById("set-install-ge");
  const status = document.getElementById("set-ge-status");
  if (!invoke) {
    toast("Demo mode: GE-Proton downloads in the installed Linux app.");
    return;
  }
  btn.disabled = true;
  status.textContent = "Downloading & verifying latest GE-Proton…";
  try {
    const msg = await invoke("install_ge_proton");
    status.textContent = msg;
    toast(msg);
    await refreshSettingsDynamic();
  } catch (e) {
    status.textContent = String(e);
    toast(`GE-Proton install failed: ${e}`);
  } finally {
    btn.disabled = false;
  }
});

document.getElementById("set-autostart").addEventListener("change", async (e) => {
  if (!invoke) return;
  try {
    const val = await invoke("autostart_set", { enabled: e.target.checked });
    e.target.checked = val;
    autostartToggle.checked = val;
  } catch (err) {
    toast(String(err));
  }
});

autostartToggle.addEventListener("change", async () => {
  if (!invoke) return;
  try {
    const val = await invoke("autostart_set", { enabled: autostartToggle.checked });
    autostartToggle.checked = val;
    document.getElementById("set-autostart").checked = val;
  } catch (err) {
    toast(String(err));
  }
});

updateChannel.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-channel", updateChannel.value);
  document.getElementById("set-update-channel").value = updateChannel.value;
});
document.getElementById("set-update-channel").value = updateChannel.value;
document.getElementById("set-update-channel").addEventListener("change", (e) => {
  updateChannel.value = e.target.value;
  localStorage.setItem("omniplay-update-channel", updateChannel.value);
});

updateAuto.addEventListener("change", () => {
  localStorage.setItem("omniplay-update-auto", updateAuto.checked ? "1" : "0");
  document.getElementById("set-update-auto").checked = updateAuto.checked;
});
document.getElementById("set-update-auto").checked = updateAuto.checked;
document.getElementById("set-update-auto").addEventListener("change", (e) => {
  updateAuto.checked = e.target.checked;
  localStorage.setItem("omniplay-update-auto", updateAuto.checked ? "1" : "0");
});

document.getElementById("update-check").addEventListener("click", () => checkForUpdates(true));
document.getElementById("set-update-check").addEventListener("click", () => checkForUpdates(true));
document.getElementById("update-install").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    document.getElementById("update-progress").hidden = false;
    await invoke("install_update", { channel: updateChannel.value });
  } catch (e) {
    toast(`Update install failed: ${e}`);
  }
});
document.getElementById("update-banner-open").addEventListener("click", () => showOnlyPanel("updates", "guide-updates"));
document.getElementById("update-banner-dismiss").addEventListener("click", () => {
  document.getElementById("update-banner").hidden = true;
});

document.getElementById("set-reset").addEventListener("click", () => {
  localStorage.removeItem("omniplay-settings");
  settings = { ...SETTINGS_DEFAULTS, mapping: { ...SETTINGS_DEFAULTS.mapping } };
  applySettings();
  renderScanFolders();
  toast("All UI settings reset.");
});

// ---- Tauri events ---------------------------------------------------

if (listen) {
  listen("backend-progress", (event) => {
    const { store, downloaded, total } = event.payload || {};
    const bar = document.querySelector(`[data-store-progress="${store}"]`);
    if (bar && total > 0) {
      bar.hidden = false;
      bar.value = Math.round((downloaded * 100) / total);
    }
  });

  listen("store-auth", async (event) => {
    const { store, status, message } = event.payload || {};
    if (message) toast(message);
    const st = document.getElementById("stores-status");
    if (st && message) {
      st.hidden = false;
      st.textContent = message;
    }
    if (status === "connected") {
      await loadLibrary(true);
      renderStores();
    } else if (status === "error") {
      renderStores();
    }
  });

  listen("download-progress", async (event) => {
    const payload = event.payload || {};
    if (!payload.id) return;
    activeDownloads.set(payload.id, payload);
    updateDownloadIndicators();
    if (payload.status === "done") {
      toast(payload.message || `${payload.title} installed!`);
      await loadLibrary(true);
    } else if (payload.status === "error") {
      toast(`Download failed (${payload.title}): ${payload.message || "error"}`);
    } else if (payload.status === "cancelled") {
      toast(payload.message || `Cancelled ${payload.title}.`);
    }
  });

  listen("update-progress", (event) => {
    const { downloaded, total, finished } = event.payload || {};
    const bar = document.getElementById("update-progress");
    bar.hidden = false;
    if (finished) bar.value = 100;
    else if (total) bar.value = Math.round((downloaded * 100) / total);
  });
}

// ---- Keyboard & Gamepad navigation ----------------------------------

document.addEventListener("keydown", (e) => {
  const tag = document.activeElement?.tagName;
  if (tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT") {
    if (e.key === "Escape") {
      document.activeElement.blur();
      back();
    }
    return;
  }
  if (e.key === "/") {
    e.preventDefault();
    document.getElementById("search").focus();
    return;
  }
  if (e.key === "Escape" || e.key === "Backspace") {
    e.preventDefault();
    back();
    return;
  }
  if (openPanel()) {
    if (["ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight"].includes(e.key)) {
      e.preventDefault();
      movePanelFocus(e.key);
    }
    return;
  }
  if (e.key === "ArrowRight") { e.preventDefault(); move(1, 0); }
  else if (e.key === "ArrowLeft") { e.preventDefault(); move(-1, 0); }
  else if (e.key === "ArrowDown") { e.preventDefault(); move(0, 1); }
  else if (e.key === "ArrowUp") { e.preventDefault(); move(0, -1); }
  else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); playUiSound("select"); playFocused(); }
  else if (e.key === "f" || e.key === "F") { playUiSound("move"); toggleFavorite(); }
  else if (e.key === "s" || e.key === "S") { playUiSound("select"); openGameSettings(); }
  else if (e.key === "g" || e.key === "G") { playUiSound("select"); openQuickPanel(); }
});

// ---- Subtle Console UI Sounds (Web Audio API) -----------------------

let audioCtx = null;
function playUiSound(kind) {
  if (!settings.uiSounds) return;
  try {
    const Ctx = window.AudioContext || window.webkitAudioContext;
    if (!Ctx) return;
    if (!audioCtx) audioCtx = new Ctx();
    const osc = audioCtx.createOscillator();
    const gain = audioCtx.createGain();
    osc.type = "sine";
    const now = audioCtx.currentTime;
    const freq = kind === "select" ? 560 : kind === "back" ? 310 : 430;
    osc.frequency.setValueAtTime(freq, now);
    osc.frequency.exponentialRampToValueAtTime(freq * (kind === "back" ? 0.78 : 1.15), now + 0.055);
    gain.gain.setValueAtTime(0.035, now);
    gain.gain.exponentialRampToValueAtTime(0.0001, now + 0.065);
    osc.connect(gain);
    gain.connect(audioCtx.destination);
    osc.start(now);
    osc.stop(now + 0.07);
  } catch { /* ignore autoplay restrictions */ }
}

// ---- Dynamic Controller Glyphs (Xbox / PlayStation / Nintendo) ------

let detectedPadKind = "xbox";
function applyControllerGlyphs() {
  const mode = settings.glyphs === "auto" ? detectedPadKind : settings.glyphs;
  const labels =
    mode === "playstation"
      ? { a: "✕", b: "○", x: "□", y: "△" }
      : mode === "nintendo"
        ? { a: "B", b: "A", x: "Y", y: "X" }
        : { a: "A", b: "B", x: "X", y: "Y" };
  const map = [
    [".xb-a", labels.a],
    [".xb-b", labels.b],
    [".xb-x", labels.x],
    [".xb-y", labels.y],
  ];
  for (const [sel, text] of map) {
    const el = document.querySelector(sel);
    if (el) el.textContent = text;
  }
}

bindSetting("set-merge-dupes", "mergeDupes", undefined, () => render());
bindSetting("set-glyphs", "glyphs", undefined, () => applyControllerGlyphs());
bindSetting("set-ui-sounds", "uiSounds");

// ---- Native File / Folder / Image Pickers & Drag-and-Drop -----------

document.getElementById("manual-browse").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: native file picker opens in the installed app.");
    return;
  }
  try {
    const picked = await invoke("pick_executable");
    if (!picked) return;
    document.getElementById("manual-executable").value = picked.path;
    const titleInput = document.getElementById("manual-title");
    if (!titleInput.value.trim()) titleInput.value = picked.suggested_title;
    document.getElementById("manual-profile").value = picked.suggested_profile;
    toast(`Selected ${picked.suggested_title}`);
  } catch (e) {
    toast(`Could not open file picker: ${e}`);
  }
});

document.getElementById("manual-import-shortcuts").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: shortcut import runs in the installed app.");
    return;
  }
  try {
    toast(await invoke("import_os_shortcuts"));
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

async function browseFolderInto(inputId, title) {
  if (!invoke) {
    toast("Demo mode: native folder picker opens in the installed app.");
    return;
  }
  try {
    const folder = await invoke("pick_folder", { title });
    if (folder) document.getElementById(inputId).value = folder;
  } catch (e) {
    toast(`Could not pick folder: ${e}`);
  }
}

document.getElementById("set-scan-browse").addEventListener("click", () =>
  browseFolderInto("set-scan-folder", "Choose extra games folder")
);
document.getElementById("set-download-browse").addEventListener("click", () =>
  browseFolderInto("set-download-dir", "Choose game install folder")
);
document.getElementById("rom-folder-browse").addEventListener("click", () =>
  browseFolderInto("rom-folder-input", "Choose ROMs folder")
);
document.getElementById("savesync-dest-browse").addEventListener("click", () =>
  browseFolderInto("savesync-dest", "Choose Save Sync destination folder")
);
document.getElementById("savesync-src-browse").addEventListener("click", () =>
  browseFolderInto("savesync-src", "Choose game save folder to back up")
);

// Drag & Drop an executable onto OmniPlay to pre-fill Add Game
window.addEventListener("dragover", (e) => e.preventDefault());
window.addEventListener("drop", (e) => {
  e.preventDefault();
  const file = e.dataTransfer?.files?.[0];
  if (!file) return;
  openStores(true);
  const name = file.name.replace(/\.[^.]+$/, "").replace(/[_-]+/g, " ");
  document.getElementById("manual-title").value = name;
  if (file.path) document.getElementById("manual-executable").value = file.path;
  toast(`Dropped "${name}" — check the path and click Add game.`);
});

// ---- Real Artwork Search & Custom Image Import ----------------------

document.getElementById("art-search-btn").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  const box = document.getElementById("art-candidates");
  if (!invoke) {
    toast("Demo mode: artwork search fetches real covers in the installed app.");
    return;
  }
  box.hidden = false;
  box.innerHTML = `<span class="setting-hint">Searching real covers for "${escapeHtml(currentSettingsGame.title)}"…</span>`;
  try {
    const items = await invoke("search_artwork", { title: currentSettingsGame.title });
    if (!items.length) {
      box.innerHTML = `<span class="setting-hint">No artwork found — try Import image…</span>`;
      return;
    }
    box.innerHTML = items
      .map(
        (c, i) => `
      <button type="button" class="art-cand" data-art-idx="${i}">
        <img src="${escapeHtml(c.banner || c.cover || c.hero || "")}" alt="">
        <span>${escapeHtml(c.label)}</span>
      </button>`
      )
      .join("");
    box.querySelectorAll(".art-cand").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const picked = items[Number(btn.dataset.artIdx)];
        try {
          toast(
            await invoke("set_game_artwork", {
              id: currentSettingsGame.id,
              cover: picked.cover,
              banner: picked.banner,
              hero: picked.hero,
            })
          );
          box.hidden = true;
          await loadLibrary(false);
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch (e) {
    box.innerHTML = `<span class="setting-hint">${escapeHtml(String(e))}</span>`;
  }
});

document.getElementById("art-browse-btn").addEventListener("click", async () => {
  if (!currentSettingsGame) return;
  if (!invoke) {
    toast("Demo mode: local image import works in the installed app.");
    return;
  }
  try {
    const path = await invoke("pick_image");
    if (!path) return;
    toast(await invoke("import_local_artwork", { id: currentSettingsGame.id, path }));
    await loadLibrary(false);
  } catch (e) {
    toast(`Could not import image: ${e}`);
  }
});

// ---- Quick Console & Gaming Mode ------------------------------------

let gamingModeActive = false;

function updateGamingPill(active) {
  gamingModeActive = !!active;
  const pill = document.getElementById("gaming-pill");
  if (pill) {
    pill.classList.toggle("on", gamingModeActive);
    pill.textContent = gamingModeActive ? "⚡ Gaming ON" : "⚡ Gaming";
  }
  const st = document.getElementById("tele-gm-state");
  const btn = document.getElementById("quick-gm-toggle");
  if (st) st.textContent = gamingModeActive ? "ACTIVE" : "OFF";
  if (btn) btn.textContent = gamingModeActive ? "Disable Gaming Mode" : "Enable Gaming Mode";
}

async function openQuickPanel() {
  showOnlyPanel("quick-panel", "guide-quick");
  await refreshQuickTelemetry();
}

async function refreshQuickTelemetry() {
  if (!invoke) {
    document.getElementById("tele-battery").textContent = "86% (Charging)";
    document.getElementById("tele-power").textContent = "Power profile: balanced";
    document.getElementById("tele-disk").textContent = "240 GB free";
    return;
  }
  try {
    const status = await invoke("gaming_mode_status");
    updateGamingPill(status.gaming_mode_active);
    document.getElementById("tele-battery").textContent =
      status.battery_percent != null
        ? `${status.battery_percent}%${status.battery_charging ? " ⚡" : ""}`
        : "AC / Desktop";
    document.getElementById("tele-power").textContent = `Power profile: ${status.power_profile || status.os}`;
    document.getElementById("tele-disk").textContent =
      status.free_disk_gb != null ? `${status.free_disk_gb.toFixed(0)} GB free` : "—";
    document.getElementById("tele-running").textContent = status.running_game
      ? `Playing: ${status.running_game}`
      : "No game running";
  } catch { /* ignore */ }
  if (rustConfig?.gaming_mode) {
    document.getElementById("gm-auto").checked = !!rustConfig.gaming_mode.auto_on_launch;
    document.getElementById("gm-power").checked = !!rustConfig.gaming_mode.high_performance_power;
    document.getElementById("gm-sleep").checked = !!rustConfig.gaming_mode.inhibit_sleep;
    document.getElementById("gm-apps").value = (rustConfig.gaming_mode.background_apps_to_close || []).join(", ");
  }
}

document.getElementById("guide-quick").addEventListener("click", openQuickPanel);
document.getElementById("gaming-pill").addEventListener("click", openQuickPanel);
document.getElementById("quick-close").addEventListener("click", () => { closeAllPanels(); render(); });

document.getElementById("quick-gm-toggle").addEventListener("click", async () => {
  const next = !gamingModeActive;
  if (!invoke) {
    updateGamingPill(next);
    toast(next ? "Demo mode: Gaming Mode ON." : "Demo mode: Gaming Mode OFF.");
    return;
  }
  try {
    toast(await invoke("gaming_mode_toggle", { enabled: next }));
    await refreshQuickTelemetry();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("gm-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) {
    toast("Gaming Mode rules saved.");
    return;
  }
  rustConfig.gaming_mode = {
    auto_on_launch: document.getElementById("gm-auto").checked,
    high_performance_power: document.getElementById("gm-power").checked,
    inhibit_sleep: document.getElementById("gm-sleep").checked,
    background_apps_to_close: document
      .getElementById("gm-apps")
      .value.split(",")
      .map((s) => s.trim())
      .filter(Boolean),
  };
  try {
    rustConfig = await invoke("save_config", { config: rustConfig });
    toast("Gaming Mode rules saved.");
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("quick-surprise").addEventListener("click", () => {
  const pool = games.filter((g) => g.installed).length ? games.filter((g) => g.installed) : games;
  if (!pool.length) {
    toast("Connect a store or add a game first!");
    return;
  }
  const pick = pool[Math.floor(Math.random() * pool.length)];
  closeAllPanels();
  section = "all";
  filter = "all";
  searchText = "";
  const list = visibleGames();
  const idx = list.findIndex((g) => g.id === pick.id);
  focusIndex = idx >= 0 ? idx : 0;
  render();
  toast(`🎲 Surprise pick: ${pick.title}!`);
});

// ---- Console Hub (Emulators, Storage, Save Sync, Streaming) ---------

async function openToolsPanel(tab = "emulators") {
  showOnlyPanel("tools-panel", "guide-tools");
  switchHubTab(tab);
  if (rustConfig) {
    document.getElementById("savesync-dest").value = rustConfig.save_sync_dir || "";
    document.getElementById("stream-host").value = rustConfig.moonlight_host || "";
    document.getElementById("stream-mac").value = rustConfig.moonlight_mac || "";
    renderRomFolders();
  }
  await refreshStorageReport();
  await refreshEmulators();
}

function switchHubTab(tab) {
  document.querySelectorAll(".hub-tabs button").forEach((b) => b.classList.toggle("active", b.dataset.hub === tab));
  document.querySelectorAll(".hub-page").forEach((p) => { p.hidden = p.dataset.hubPage !== tab; });
}

document.getElementById("guide-tools").addEventListener("click", () => openToolsPanel("emulators"));
document.getElementById("tools-close").addEventListener("click", () => { closeAllPanels(); render(); });
document.querySelectorAll(".hub-tabs button").forEach((btn) => {
  btn.addEventListener("click", () => {
    switchHubTab(btn.dataset.hub);
    if (btn.dataset.hub === "storage") refreshStorageReport();
    if (btn.dataset.hub === "emulators") refreshEmulators();
    if (btn.dataset.hub === "recomp") refreshRecomp();
  });
});

function renderRomFolders() {
  const ul = document.getElementById("rom-folders-list");
  const folders = rustConfig?.rom_folders || [];
  ul.innerHTML = folders
    .map(
      (f, i) =>
        `<li><span>${escapeHtml(f)}</span><button type="button" class="btn-ghost" data-rm-rom="${i}">Remove</button></li>`
    )
    .join("");
  ul.querySelectorAll("[data-rm-rom]").forEach((btn) => {
    btn.addEventListener("click", async () => {
      rustConfig.rom_folders.splice(Number(btn.dataset.rmRom), 1);
      await syncRustConfig();
      renderRomFolders();
      await refreshEmulators();
    });
  });
}

async function refreshEmulators() {
  const emuBox = document.getElementById("emu-detected");
  const box = document.getElementById("roms-results");
  if (!invoke) {
    emuBox.innerHTML = [
      ["Ryujinx (Switch 1)", "Switch"],
      ["Eden (Switch 1)", "Switch"],
      ["Dolphin (GameCube / Wii)", "GC / Wii"],
      ["PCSX2 (PS2)", "PS2"],
      ["RPCS3 (PS3)", "PS3"],
      ["RetroArch", "Multi"],
    ]
      .map(
        ([name, sys]) => `<div class="rom-card"><strong>${escapeHtml(name)}</strong><span>${escapeHtml(sys)}</span></div>`
      )
      .join("");
    box.innerHTML = `<span class="setting-hint">Add a ROM folder in the installed app to scan Switch (.nsp/.xci), SNES, PS1, PS2, GBA, GameCube &amp; more.</span>`;
    return;
  }
  try {
    const emus = await invoke("detect_emulators");
    const installed = emus.filter((e) => e.installed);
    const shown = installed.length ? installed : emus.slice(0, 12);
    emuBox.innerHTML = shown
      .map(
        (e) => `
      <div class="rom-card">
        <strong>${escapeHtml(e.name)}</strong>
        <span>${e.installed ? "✅ Detected" : "Not installed"}</span>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
  try {
    const roms = await invoke("scan_emulators");
    if (!roms.length) {
      box.innerHTML = `<span class="setting-hint">No ROMs found yet. Add one of your ROM folders above (supports Switch .nsp/.xci &amp; per-console subfolders).</span>`;
      return;
    }
    box.innerHTML = roms
      .slice(0, 60)
      .map(
        (r, i) => `
      <div class="rom-card">
        <strong>${escapeHtml(r.title)}</strong>
        <span>${escapeHtml(String(r.system).toUpperCase())}</span>
        <button type="button" class="play-button rom-play" data-rom-idx="${i}">▶ Play</button>
      </div>`
      )
      .join("");
    box.querySelectorAll(".rom-play").forEach((btn) => {
      btn.addEventListener("click", async () => {
        const rom = roms[Number(btn.dataset.romIdx)];
        try {
          toast(await invoke("launch_rom", { path: rom.path, system: rom.system }));
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch (e) {
    box.innerHTML = `<span class="setting-hint">${escapeHtml(String(e))}</span>`;
  }
}

async function refreshRecomp() {
  const installedBox = document.getElementById("recomp-installed");
  const catBox = document.getElementById("recomp-catalog");
  if (!invoke) {
    installedBox.innerHTML = `<span class="setting-hint">Add or scan your static recompilations in the installed app.</span>`;
    catBox.innerHTML = [
      ["Majora's Mask: Recompiled", "N64 Recomp"],
      ["Star Fox 64: Recompiled", "N64 Recomp"],
      ["Mario Kart 64: Recompiled", "N64 Recomp"],
      ["Sonic Unleashed: Recompiled", "Xbox 360 Recomp"],
      ["Ship of Harkinian", "N64 Native"],
      ["OpenGOAL (Jak & Daxter)", "PS2 Recomp"],
    ]
      .map(([n, p]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(p)}</span></div>`)
      .join("");
    return;
  }
  try {
    const items = await invoke("list_recomp");
    installedBox.innerHTML = items.length
      ? items
          .map(
            (r) => `
        <div class="dl-item">
          <div class="dl-item-head">
            <div>
              <div class="dl-item-title">${escapeHtml(r.title)}</div>
              <div class="dl-item-sub">${escapeHtml(r.platform)} · ${escapeHtml(r.executable)}</div>
            </div>
            <div class="inline-actions">
              <button type="button" class="btn-primary recomp-play" data-recomp-id="${escapeHtml(r.id)}">▶ Play</button>
              <button type="button" class="btn-ghost recomp-rm" data-recomp-id="${escapeHtml(r.id)}">Remove</button>
            </div>
          </div>
        </div>`
          )
          .join("")
      : `<span class="setting-hint">No recompilations added yet. Click "Scan a folder for recomps…" or Browse for an executable above.</span>`;
    installedBox.querySelectorAll(".recomp-play").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("launch_game", { id: `manual:recomp:${btn.dataset.recompId}` }));
        } catch (e) {
          toast(String(e));
        }
      });
    });
    installedBox.querySelectorAll(".recomp-rm").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("remove_recomp", { id: btn.dataset.recompId }));
          await refreshRecomp();
          await loadLibrary(false);
        } catch (e) {
          toast(String(e));
        }
      });
    });
  } catch { /* ignore */ }
  try {
    const catalog = await invoke("recomp_catalog");
    catBox.innerHTML = catalog
      .map(
        (p) => `
      <div class="rom-card">
        <strong>${escapeHtml(p.name)}</strong>
        <span>${escapeHtml(p.platform)}</span>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("recomp-browse").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const picked = await invoke("pick_executable");
    if (!picked) return;
    document.getElementById("recomp-exec").value = picked.path;
    const t = document.getElementById("recomp-title");
    if (!t.value.trim()) t.value = picked.suggested_title;
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("recomp-add").addEventListener("click", async () => {
  if (!invoke) return;
  const title = document.getElementById("recomp-title").value.trim();
  const platform = document.getElementById("recomp-platform").value;
  const executable = document.getElementById("recomp-exec").value.trim();
  try {
    toast(await invoke("add_recomp", { title, platform, executable }));
    document.getElementById("recomp-title").value = "";
    document.getElementById("recomp-exec").value = "";
    await refreshRecomp();
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("recomp-scan-btn").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const folder = await invoke("pick_folder", { title: "Choose folder containing Recomp builds" });
    if (!folder) return;
    toast(await invoke("scan_recomp_folder", { folder }));
    await refreshRecomp();
    await loadLibrary(false);
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("rom-folder-add").addEventListener("click", async () => {
  const input = document.getElementById("rom-folder-input");
  const folder = input.value.trim();
  if (!folder) return;
  if (rustConfig) {
    if (!rustConfig.rom_folders) rustConfig.rom_folders = [];
    if (!rustConfig.rom_folders.includes(folder)) rustConfig.rom_folders.push(folder);
    await syncRustConfig();
    renderRomFolders();
    await refreshEmulators();
  }
  input.value = "";
});

async function refreshStorageReport() {
  const list = document.getElementById("storage-list");
  if (!invoke) {
    document.getElementById("storage-summary").textContent = "Installed storage breakdown (demo)";
    document.getElementById("storage-orphans").textContent = "0 orphan Proton prefixes";
    list.innerHTML = "";
    return;
  }
  try {
    const rep = await invoke("storage_report");
    const free = rep.free_disk_gb != null ? ` · ${rep.free_disk_gb.toFixed(0)} GB free` : "";
    document.getElementById("storage-summary").textContent =
      `Installed games: ${formatBytes(rep.total_game_bytes) || "0 MB"}${free}`;
    document.getElementById("storage-orphans").textContent =
      `${rep.orphan_prefixes} orphan Proton prefix(es) (${formatBytes(rep.orphan_prefix_bytes) || "0 MB"})`;
    list.innerHTML = rep.games
      .slice(0, 25)
      .map(
        (g) => `
      <div class="dl-item">
        <div class="dl-item-head">
          <div>
            <div class="dl-item-title">${escapeHtml(g.title)}</div>
            <div class="dl-item-sub">${escapeHtml(STORE_LABELS[g.store] || g.store)} · ${formatBytes(g.bytes) || "Size unknown"}</div>
          </div>
        </div>
      </div>`
      )
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("storage-clean-btn").addEventListener("click", async () => {
  if (!invoke) return;
  try {
    toast(await invoke("clean_orphan_prefixes"));
    await refreshStorageReport();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("savesync-dest-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) return;
  rustConfig.save_sync_dir = document.getElementById("savesync-dest").value.trim() || null;
  await syncRustConfig();
  toast("Save Sync destination saved.");
});

document.getElementById("savesync-backup-btn").addEventListener("click", async () => {
  if (!invoke) {
    toast("Demo mode: Save Sync runs in the installed app.");
    return;
  }
  const sourceDir = document.getElementById("savesync-src").value.trim();
  const label = document.getElementById("savesync-label").value.trim() || "game";
  try {
    toast(await invoke("backup_saves", { sourceDir, label }));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("stream-save").addEventListener("click", async () => {
  if (!invoke || !rustConfig) return;
  rustConfig.moonlight_host = document.getElementById("stream-host").value.trim() || null;
  rustConfig.moonlight_mac = document.getElementById("stream-mac").value.trim() || null;
  await syncRustConfig();
  toast("Streaming host saved.");
});

document.getElementById("stream-wol").addEventListener("click", async () => {
  if (!invoke) return;
  const mac = document.getElementById("stream-mac").value.trim();
  try {
    toast(await invoke("wol_wake", { mac }));
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("stream-launch").addEventListener("click", async () => {
  if (!invoke) return;
  const host = document.getElementById("stream-host").value.trim();
  try {
    toast(await invoke("launch_moonlight", { host }));
  } catch (e) {
    toast(String(e));
  }
});

if (listen) {
  listen("gaming-mode", (event) => {
    updateGamingPill(!!event.payload);
  });
  listen("game-exited", async (event) => {
    const { title, minutes } = event.payload || {};
    if (title) {
      toast(minutes > 0 ? `${title} closed (+${minutes}m recorded).` : `${title} closed.`);
    }
    await loadLibrary(false);
  });
}

const prevButtons = new Map();
let lastStickMove = 0;

function runMappedAction(action) {
  if (action === "play") { playUiSound("select"); playFocused(); }
  else if (action === "back") { playUiSound("back"); back(); }
  else if (action === "favorite") { playUiSound("move"); toggleFavorite(); }
  else if (action === "settings") { playUiSound("select"); openGameSettings(); }
}

function pollGamepad() {
  const pads = navigator.getGamepads ? navigator.getGamepads() : [];
  const pad = [...pads].find(Boolean);
  const padStatus = document.getElementById("set-pad-status");
  if (pad) {
    if (padStatus) padStatus.textContent = `Connected: ${pad.id}`;
    const lower = (pad.id || "").toLowerCase();
    const nextKind =
      lower.includes("dualsense") || lower.includes("dualshock") || lower.includes("playstation") || lower.includes("054c")
        ? "playstation"
        : lower.includes("nintendo") || lower.includes("pro controller") || lower.includes("joy-con") || lower.includes("057e")
          ? "nintendo"
          : "xbox";
    if (nextKind !== detectedPadKind) {
      detectedPadKind = nextKind;
      applyControllerGlyphs();
    }
    const edge = (i) => {
      const pressed = !!pad.buttons[i]?.pressed;
      const was = prevButtons.get(i);
      prevButtons.set(i, pressed);
      return pressed && !was;
    };
    const inPanel = !!openPanel();
    if (edge(12)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowUp") : move(0, -1); }
    if (edge(13)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowDown") : move(0, 1); }
    if (edge(14)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowLeft") : move(-1, 0); }
    if (edge(15)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowRight") : move(1, 0); }
    if (edge(0)) inPanel ? document.activeElement?.click() : runMappedAction(settings.mapping.a);
    if (edge(1)) runMappedAction(settings.mapping.b);
    if (edge(2)) runMappedAction(settings.mapping.x);
    if (edge(3)) runMappedAction(settings.mapping.y);
    if (edge(16)) openQuickPanel(); // Guide / Xbox / PS button

    const now = performance.now();
    const dz = settings.deadzone || 0.5;
    if (now - lastStickMove > 180) {
      const ax = pad.axes[0] || 0;
      const ay = pad.axes[1] || 0;
      if (Math.abs(ax) > dz) {
        playUiSound("move");
        inPanel ? movePanelFocus(ax > 0 ? "ArrowRight" : "ArrowLeft") : move(ax > 0 ? 1 : -1, 0);
        lastStickMove = now;
      } else if (Math.abs(ay) > dz) {
        playUiSound("move");
        inPanel ? movePanelFocus(ay > 0 ? "ArrowDown" : "ArrowUp") : move(0, ay > 0 ? 1 : -1);
        lastStickMove = now;
      }
    }
  }
  requestAnimationFrame(pollGamepad);
}

// ---- Clock & Boot ---------------------------------------------------

function tickClock() {
  const now = new Date();
  document.getElementById("clock").textContent = now.toLocaleTimeString([], {
    hour: "2-digit",
    minute: "2-digit",
  });
}

function dismissFirstRun() {
  document.getElementById("firstrun").hidden = true;
  localStorage.setItem("omniplay-welcomed", "1");
}

document.getElementById("firstrun-skip").addEventListener("click", dismissFirstRun);
document.getElementById("firstrun-connect").addEventListener("click", () => {
  dismissFirstRun();
  openStores(false);
});

applySettings();
applyControllerGlyphs();
applyTextScale();

// First launch welcome
if (!localStorage.getItem("omniplay-welcomed")) {
  document.getElementById("firstrun").hidden = false;
}

renderScanFolders();
tickClock();
setInterval(tickClock, 15000);
refreshSettingsDynamic();
refreshAutostart();
loadLibrary(false);
if (updateAuto.checked) checkForUpdates(false);
requestAnimationFrame(pollGamepad);
