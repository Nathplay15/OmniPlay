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
  steam: "#1b2838",
  epic: "#202020",
  gog: "#7b2cbf",
  amazon: "#00a8e1",
  itch: "#fa5c5c",
  ea: "#ff4747",
  ubisoft: "#0070ff",
  xbox: "#107c10",
  battlenet: "#00aeff",
  manual: "#6366f1",
};

const STORE_SVGS = {
  steam: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M11.98 0C5.66 0 .48 4.91.03 11.12l6.43 2.66a3.4 3.4 0 0 1 1.93-.6l2.86-4.14v-.06a4.54 4.54 0 1 1 4.54 4.54h-.11l-4.07 2.91a3.42 3.42 0 0 1-6.8.3L.16 14.8A12 12 0 1 0 11.98 0zm3.81 5.95a3.03 3.03 0 1 0 0 6.06 3.03 3.03 0 0 0 0-6.06zm0 1.07a1.96 1.96 0 1 1 0 3.92 1.96 1.96 0 0 1 0-3.92zM8.1 14.37a2.55 2.55 0 0 0-1.1.25l1.46.6a1.88 1.88 0 1 1-1.44 3.47l-1.4-.58a2.55 2.55 0 1 0 2.48-3.74z"/></svg>`,
  epic: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.54 1.5h16.92c.86 0 1.54.68 1.54 1.54v14.8c0 .62-.36 1.18-.92 1.43l-8.46 3.58a1.6 1.6 0 0 1-1.24 0L2.92 19.27A1.55 1.55 0 0 1 2 17.84V3.04C2 2.18 2.68 1.5 3.54 1.5zm1.96 2v13.86l6.5 2.75 6.5-2.75V3.5H5.5zm2.2 2h8.6v1.9h-6.3v2.3h5.4v1.8h-5.4v2.5h6.5v1.9H7.7V5.5z"/></svg>`,
  gog: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M4.2 2h15.6A2.2 2.2 0 0 1 22 4.2v15.6a2.2 2.2 0 0 1-2.2 2.2H4.2A2.2 2.2 0 0 1 2 19.8V4.2A2.2 2.2 0 0 1 4.2 2zm1.8 6.8a3.2 3.2 0 1 0 2.8 4.7V11.2H6.7v1.4h.9a1.8 1.8 0 1 1-.4-3l1.1-1.1a3.2 3.2 0 0 0-2.3.3zm6 0a3.2 3.2 0 1 0 0 6.4 3.2 3.2 0 0 0 0-6.4zm0 1.6a1.6 1.6 0 1 1 0 3.2 1.6 1.6 0 0 1 0-3.2zm5.6-1.6a3.2 3.2 0 1 0 2.6 5.1V11.2h-2.1v1.4h.9a1.8 1.8 0 1 1-.4-3l1.1-1.1a3.2 3.2 0 0 0-2.1-.3z"/></svg>`,
  amazon: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M13.96 13.72c0 .93.02 1.7-.45 2.52-.38.67-.98 1.08-1.65 1.08-.92 0-1.45-.7-1.45-1.73 0-2.03 1.82-2.4 3.55-2.4v.53zm2.4 5.83c-.16.14-.39.15-.57.06-.8-.67-.94-.98-1.38-1.61-1.32 1.35-2.26 1.75-3.97 1.75-2.03 0-3.61-1.25-3.61-3.76 0-1.96 1.06-3.29 2.57-3.94 1.31-.58 3.14-.68 4.54-.84v-.31c0-.58.04-1.26-.3-1.76-.3-.45-.86-.63-1.36-.63-.92 0-1.74.47-1.94 1.45-.04.22-.2.43-.42.44l-2.35-.25c-.2-.04-.42-.2-.36-.5C8.08 7.5 10.3 6.5 12.26 6.5c1.1 0 2.54.29 3.41 1.13 1.1 1.03 1 2.4 1 3.9v3.53c0 1.06.44 1.53.85 2.1.15.2.18.45-.01.6-.46.39-1.29 1.11-1.74 1.51l.59.28zM20.2 19.6c-2.33 1.72-5.7 2.63-8.6 2.63-4.07 0-7.74-1.5-10.51-4-.22-.2-.02-.47.24-.32 3 1.75 6.72 2.8 10.55 2.8 2.58 0 5.42-.54 8.03-1.64.39-.17.72.26.29.53zm.98-1.12c-.3-.38-1.97-.18-2.72-.09-.23.03-.26-.17-.06-.32 1.33-.93 3.51-.66 3.76-.35.25.31-.07 2.5-1.31 3.54-.19.16-.37.07-.29-.14.28-.7.91-2.26.62-2.64z"/></svg>`,
  itch: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3.13 1.34C2.08 1.96.02 4.32 0 4.95v1.03c0 1.3 1.22 2.45 2.33 2.45 1.33 0 2.44-1.1 2.44-2.41 0 1.31 1.07 2.41 2.4 2.41 1.33 0 2.35-1.1 2.35-2.41 0 1.31 1.12 2.41 2.45 2.41h.06c1.33 0 2.45-1.1 2.45-2.41 0 1.31 1.02 2.41 2.35 2.41 1.33 0 2.4-1.1 2.4-2.41 0 1.31 1.11 2.41 2.44 2.41 1.11 0 2.33-1.15 2.33-2.45V4.95c-.02-.63-2.08-2.99-3.13-3.61C17.18 1.19 14.59 1.17 12 1.17s-5.18.02-8.87.17zM2.16 10.6c-.12 2.68-.18 7.5.14 9.57.27 1.72 1.85 2.66 4.7 2.66h10c2.85 0 4.43-.94 4.7-2.66.32-2.07.26-6.89.14-9.57-.6.38-1.26.58-1.94.58-1.08 0-2.06-.49-2.74-1.29-.68.8-1.66 1.29-2.74 1.29-1.09 0-2.07-.49-2.75-1.3-.68.81-1.66 1.3-2.75 1.3-1.08 0-2.06-.49-2.74-1.29-.68.8-1.66 1.29-2.74 1.29-.68 0-1.34-.2-1.94-.58zm5.34 2.4 2.2 2.2H14.3l2.2-2.2 2.2 2.2-1.2 1.2v3.6h-2.5v-2.4h-6v2.4H6.5v-3.6l-1.2-1.2 2.2-2.2z"/></svg>`,
  ea: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M1.5 16.5h9.6l1.2-2.2H5.8l1.2-2.1h5.6l1.2-2.1H8.2l1.1-2h7.4L13.1 16.5h2.9l1.8-3.3h2.8l.5 3.3H23L20.7 6.8h-3.1l-1.9 3.6-1.2-3.6H6.9L1.5 16.5zm17.1-5.2 1.3-2.7.5 2.7h-1.8z"/></svg>`,
  ubisoft: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 1.5C6.2 1.5 1.5 6.2 1.5 12S6.2 22.5 12 22.5 22.5 17.8 22.5 12 17.8 1.5 12 1.5zm1.1 2.7c3.9.4 6.9 3.6 7.1 7.5-1.8-2.9-5.1-4.6-8.6-4-3.7.6-6.4 3.9-6.2 7.6.2 3.3 2.9 5.9 6.2 6 3.5.1 6.3-2.5 6.5-5.9.2-2.8-1.8-5.3-4.6-5.7-2.6-.4-5 1.3-5.5 3.9-.4 2.1.9 4.1 3 4.6 1.8.4 3.6-.7 4-2.5.4-1.5-.6-3-2.1-3.3-1.2-.2-2.3.5-2.6 1.7-.2.9.4 1.8 1.3 2 .7.2 1.4-.3 1.6-1 .1-.5-.2-1-.7-1.1-.4-.1-.8.2-.9.6-.1-.8.4-1.6 1.2-1.8 1.1-.3 2.2.4 2.5 1.5.4 1.4-.5 2.9-1.9 3.3-1.8.5-3.7-.6-4.2-2.4-.6-2.2.7-4.5 2.9-5.1 2.7-.7 5.5.9 6.2 3.6.8 3.2-1.1 6.5-4.3 7.3-3.7 1-7.5-1.2-8.5-4.9C3.2 9.4 5.7 5.1 10 4.2c1-.2 2.1-.2 3.1 0z"/></svg>`,
  xbox: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 1.5A10.5 10.5 0 1 0 22.5 12 10.51 10.51 0 0 0 12 1.5zm5.82 3.84a8.9 8.9 0 0 1 2.48 11.4c-.98-2.68-3.04-5.44-5.75-7.68 1.36-1.52 2.6-2.88 3.27-3.72zM6.18 5.34c.67.84 1.91 2.2 3.27 3.72-2.71 2.24-4.77 5-5.75 7.68a8.9 8.9 0 0 1 2.48-11.4zM12 3.22c1.48 0 2.88.36 4.12 1-.94.74-2.34 1.96-4.12 3.64-1.78-1.68-3.18-2.9-4.12-3.64a8.7 8.7 0 0 1 4.12-1zm0 7.7c3.1 2.44 5.52 5.66 6.22 8.6a8.88 8.88 0 0 1-12.44 0c.7-2.94 3.12-6.16 6.22-8.6z"/></svg>`,
  battlenet: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12.2 2c-3 0-5.4 2.5-6.1 6.2-3.3 1.2-5.1 3.3-5.1 5.3 0 2.5 3.1 4.4 7.5 4.8 1.7 2.4 3.7 3.7 5.4 3.7 2.4 0 4.3-2.7 4.7-6.8 2.9-1.3 4.4-3.2 4.4-5.1 0-2.4-3-4.3-7.3-4.7C14.7 3.1 13.5 2 12.2 2zm-.2 6.2a3.8 3.8 0 1 1 0 7.6 3.8 3.8 0 0 1 0-7.6z"/></svg>`,
  manual: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6.5 6h11A4.5 4.5 0 0 1 22 10.5v2.2a4.8 4.8 0 0 1-4.8 4.8c-1.5 0-2.8-.7-3.7-1.8h-3c-.9 1.1-2.2 1.8-3.7 1.8A4.8 4.8 0 0 1 2 12.7v-2.2A4.5 4.5 0 0 1 6.5 6zm.5 3.5v2H5v1.5h2v2h1.5v-2h2V11.5h-2v-2H7zm9.5.8a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2zm2.2 2.2a1.1 1.1 0 1 0 0 2.2 1.1 1.1 0 0 0 0-2.2z"/></svg>`,
};

function storeLogoSvg(id) {
  return STORE_SVGS[id] || STORE_SVGS.manual;
}

const I18N = {
  en: {
    nav_home: "Home", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Add", nav_updates: "Updates",
    nav_advanced: "Advanced", nav_settings: "Settings", nav_screen: "Screen", nav_minimize: "Minimize", nav_quit: "Quit",
    btn_add_game: "Add a game", btn_close: "Close", btn_save: "Save", btn_rescan: "Rescan all stores",
    tab_home: "Home", tab_all: "All", tab_installed: "Installed", tab_favorites: "Favorites", tab_unplayed: "Unplayed",
    all_stores: "All stores", search_ph: "Search games…",
    row_continue: "Continue playing", row_favorites: "Favorites", row_ready: "Ready to install", row_library: "Your library", row_stores: "Stores",
    state_installed: "Installed", state_not_installed: "Not installed", state_cloud: "Cloud",
    state_ready_play: "Ready to play", state_ready_install: "Ready to install",
    btn_play: "▶ Play", btn_install: "⬇ Install", btn_cancel_dl: "✕ Cancel download", btn_downloading: "Downloading",
    btn_fav: "☆ Favorite", btn_favorited: "★ Favorited", btn_game_settings: "Game settings", btn_open: "Open",
    stores_title: "Stores & accounts", stores_intro: "Connect once in-app — engines install automatically, games download and launch right from OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Games download and install directly inside OmniPlay — no external client windows.",
    manual_title: "Add a game manually", manual_sub: "Browse for any executable — or drag & drop a game right onto OmniPlay.",
    empty_title: "Your library is ready", empty_sub: "Connect Steam, Epic Games, GOG, Amazon Prime Gaming or itch.io — or add any game on your drive.",
    empty_cta: "Connect a store or add a game",
    foot_play: "Play", foot_back: "Back", foot_fav: "Favorite", foot_opts: "Game settings", foot_nav: "Navigate with D-pad, left stick or arrow keys",
    gm_title: "⚡ Gaming Mode", gm_sub: "Boost performance & pause background bloat while playing.", gm_status_label: "Status",
    gm_enable: "Enable", gm_disable: "Disable", gm_ram: "RAM", gm_battery: "Battery", gm_disk: "Disk",
    gm_detected_apps: "Running background apps", gm_detected_hint: "Check apps you want OmniPlay to pause automatically while Gaming Mode is active.",
    gm_no_apps: "No heavy background apps detected right now.", gm_rules: "Performance rules",
    gm_auto: "Auto-enable when launching a game", gm_power: "High Performance power plan", gm_sleep: "Prevent sleep & screen lock",
    gm_surprise: "Surprise Me!", gm_no_game: "No game running", gm_playing: "Playing:",
    launch_failed: "Failed to launch", game_closed: "closed.", played_suffix: "played", stores_word: "stores",
    set_general: "General", set_appearance: "Appearance", set_library: "Library", set_controller: "Controller", set_about: "About",
    set_language: "Language", set_language_hint: "Interface language. Game titles stay as the stores name them.",
    hub_sub: "Emulators, Recomp Launcher, Storage cleanup, Universal Save Sync, and Moonlight / Wake-on-LAN.",
    hub_emulators: "Emulators & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Storage & Cleanup",
    hub_savesync: "Save Sync", hub_streaming: "Streaming & WoL",
  },
  fr: {
    nav_home: "Accueil", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Télécharg.", nav_hub: "Console Hub", nav_add: "Ajouter", nav_updates: "Mises à jour",
    nav_advanced: "Avancé", nav_settings: "Paramètres", nav_screen: "Écran", nav_minimize: "Réduire", nav_quit: "Quitter",
    btn_add_game: "Ajouter un jeu", btn_close: "Fermer", btn_save: "Enregistrer", btn_rescan: "Actualiser les stores",
    tab_home: "Accueil", tab_all: "Tous", tab_installed: "Installés", tab_favorites: "Favoris", tab_unplayed: "Non joués",
    all_stores: "Tous les stores", search_ph: "Rechercher un jeu…",
    row_continue: "Reprendre", row_favorites: "Favoris", row_ready: "Prêts à installer", row_library: "Votre bibliothèque", row_stores: "Stores",
    state_installed: "Installé", state_not_installed: "Non installé", state_cloud: "Cloud",
    state_ready_play: "Prêt à jouer", state_ready_install: "Prêt à installer",
    btn_play: "▶ Jouer", btn_install: "⬇ Installer", btn_cancel_dl: "✕ Annuler", btn_downloading: "Téléchargement",
    btn_fav: "☆ Favori", btn_favorited: "★ Favori", btn_game_settings: "Options du jeu", btn_open: "Ouvrir",
    stores_title: "Stores & comptes", stores_intro: "Connectez-vous une fois dans l'app — les moteurs s'installent seuls, vos jeux se téléchargent et se lancent ici.",
    downloads_title: "Téléchargements", downloads_sub: "Les jeux se téléchargent et s'installent directement dans OmniPlay, sans ouvrir d'autre client.",
    manual_title: "Ajouter un jeu manuellement", manual_sub: "Parcourez votre disque pour choisir un exécutable — ou glissez-déposez un jeu sur OmniPlay.",
    empty_title: "Votre bibliothèque est prête", empty_sub: "Connectez Steam, Epic Games, GOG, Amazon Prime Gaming ou itch.io — ou ajoutez un jeu sur votre disque.",
    empty_cta: "Connecter un store ou ajouter un jeu",
    foot_play: "Jouer", foot_back: "Retour", foot_fav: "Favori", foot_opts: "Options du jeu", foot_nav: "Naviguez au D-pad, stick gauche ou flèches",
    gm_title: "⚡ Mode Gaming", gm_sub: "Booste les performances et met en pause les applis lourdes en arrière-plan.", gm_status_label: "État",
    gm_enable: "Activer", gm_disable: "Désactiver", gm_ram: "RAM", gm_battery: "Batterie", gm_disk: "Disque",
    gm_detected_apps: "Applis actives en arrière-plan", gm_detected_hint: "Coche les applis à mettre en pause automatiquement quand le Mode Gaming s'active.",
    gm_no_apps: "Aucune appli lourde détectée en arrière-plan.", gm_rules: "Règles de performance",
    gm_auto: "Activer automatiquement au lancement d'un jeu", gm_power: "Profil d'alimentation Haute Performance", gm_sleep: "Empêcher la mise en veille et le verrouillage",
    gm_surprise: "Surprise-moi !", gm_no_game: "Aucun jeu en cours", gm_playing: "En jeu :",
    launch_failed: "Échec du lancement de", game_closed: "fermé.", played_suffix: "de jeu", stores_word: "stores",
    set_general: "Général", set_appearance: "Apparence", set_library: "Bibliothèque", set_controller: "Manette", set_about: "À propos",
    set_language: "Langue", set_language_hint: "Langue de l'interface. Les titres des jeux restent ceux des stores.",
    hub_sub: "Émulateurs, Recomp Launcher, Stockage, Sauvegardes universelles et Moonlight / Wake-on-LAN.",
    hub_emulators: "Émulateurs & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Stockage & Nettoyage",
    hub_savesync: "Sauvegardes", hub_streaming: "Streaming & WoL",
  },
  es: {
    nav_home: "Inicio", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Tiendas",
    nav_downloads: "Descargas", nav_hub: "Centro Consola", nav_add: "Añadir", nav_updates: "Actualiz.",
    nav_advanced: "Avanzado", nav_settings: "Ajustes", nav_screen: "Pantalla", nav_minimize: "Minimizar", nav_quit: "Salir",
    btn_add_game: "Añadir juego", btn_close: "Cerrar", btn_save: "Guardar", btn_rescan: "Actualizar tiendas",
    tab_home: "Inicio", tab_all: "Todos", tab_installed: "Instalados", tab_favorites: "Favoritos", tab_unplayed: "Sin jugar",
    all_stores: "Todas las tiendas", search_ph: "Buscar juegos…",
    row_continue: "Seguir jugando", row_favorites: "Favoritos", row_ready: "Listos para instalar", row_library: "Tu biblioteca", row_stores: "Tiendas",
    state_installed: "Instalado", state_not_installed: "No instalado", state_cloud: "Nube",
    state_ready_play: "Listo para jugar", state_ready_install: "Listo para instalar",
    btn_play: "▶ Jugar", btn_install: "⬇ Instalar", btn_cancel_dl: "✕ Cancelar", btn_downloading: "Descargando",
    btn_fav: "☆ Favorito", btn_favorited: "★ Favorito", btn_game_settings: "Opciones", btn_open: "Abrir",
    stores_title: "Tiendas y cuentas", stores_intro: "Conéctate una vez en la app — descarga y juega directamente desde OmniPlay.",
    downloads_title: "Descargas", downloads_sub: "Los juegos se descargan e instalan dentro de OmniPlay.",
    manual_title: "Añadir juego manualmente", manual_sub: "Busca cualquier ejecutable o arrastra un juego sobre OmniPlay.",
    empty_title: "Tu biblioteca está lista", empty_sub: "Conecta Steam, Epic Games, GOG, Amazon o itch.io, o añade un juego local.",
    empty_cta: "Conectar tienda o añadir juego",
    foot_play: "Jugar", foot_back: "Atrás", foot_fav: "Favorito", foot_opts: "Opciones", foot_nav: "Navega con D-pad, stick o flechas",
    gm_title: "⚡ Modo Gaming", gm_sub: "Mejora el rendimiento y pausa apps pesadas en segundo plano.", gm_status_label: "Estado",
    gm_enable: "Activar", gm_disable: "Desactivar", gm_ram: "RAM", gm_battery: "Batería", gm_disk: "Disco",
    gm_detected_apps: "Apps en segundo plano", gm_detected_hint: "Marca las apps a pausar cuando el Modo Gaming esté activo.",
    gm_no_apps: "No se detectaron apps pesadas.", gm_rules: "Reglas de rendimiento",
    gm_auto: "Activar automáticamente al iniciar un juego", gm_power: "Plan de Alto Rendimiento", gm_sleep: "Evitar suspensión y bloqueo",
    gm_surprise: "¡Sorpréndeme!", gm_no_game: "Ningún juego activo", gm_playing: "Jugando:",
    launch_failed: "Error al iniciar", game_closed: "cerrado.", played_suffix: "jugados", stores_word: "tiendas",
    set_general: "General", set_appearance: "Apariencia", set_library: "Biblioteca", set_controller: "Mando", set_about: "Acerca de",
    set_language: "Idioma", set_language_hint: "Idioma de la interfaz.",
    hub_sub: "Emuladores, Recomp Launcher, Almacenamiento, Guardados y Moonlight / WoL.",
    hub_emulators: "Emuladores y Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Almacenamiento",
    hub_savesync: "Sinc. Guardados", hub_streaming: "Streaming y WoL",
  },
  de: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Stores",
    nav_downloads: "Downloads", nav_hub: "Konsolen-Hub", nav_add: "Hinzufügen", nav_updates: "Updates",
    nav_advanced: "Erweitert", nav_settings: "Einstellungen", nav_screen: "Vollbild", nav_minimize: "Minimieren", nav_quit: "Beenden",
    btn_add_game: "Spiel hinzufügen", btn_close: "Schließen", btn_save: "Speichern", btn_rescan: "Stores aktualisieren",
    tab_home: "Start", tab_all: "Alle", tab_installed: "Installiert", tab_favorites: "Favoriten", tab_unplayed: "Ungespielt",
    all_stores: "Alle Stores", search_ph: "Spiele suchen…",
    row_continue: "Weiterspielen", row_favorites: "Favoriten", row_ready: "Bereit zum Installieren", row_library: "Deine Bibliothek", row_stores: "Stores",
    state_installed: "Installiert", state_not_installed: "Nicht installiert", state_cloud: "Cloud",
    state_ready_play: "Spielbereit", state_ready_install: "Installierbar",
    btn_play: "▶ Spielen", btn_install: "⬇ Installieren", btn_cancel_dl: "✕ Abbrechen", btn_downloading: "Lädt",
    btn_fav: "☆ Favorit", btn_favorited: "★ Favorit", btn_game_settings: "Spieloptionen", btn_open: "Öffnen",
    stores_title: "Stores & Konten", stores_intro: "Einmal anmelden — Spiele direkt in OmniPlay herunterladen und starten.",
    downloads_title: "Downloads", downloads_sub: "Spiele werden direkt in OmniPlay heruntergeladen und installiert.",
    manual_title: "Spiel manuell hinzufügen", manual_sub: "Wähle eine ausführbare Datei oder ziehe sie direkt hierher.",
    empty_title: "Deine Bibliothek ist bereit", empty_sub: "Verbinde Steam, Epic, GOG, Amazon oder itch.io — oder füge ein lokales Spiel hinzu.",
    empty_cta: "Store verbinden oder Spiel hinzufügen",
    foot_play: "Spielen", foot_back: "Zurück", foot_fav: "Favorit", foot_opts: "Optionen", foot_nav: "Steuerung mit D-Pad, Stick oder Pfeiltasten",
    gm_title: "⚡ Gaming-Modus", gm_sub: "Mehr Leistung und Hintergrund-Apps beim Spielen pausieren.", gm_status_label: "Status",
    gm_enable: "Aktivieren", gm_disable: "Deaktivieren", gm_ram: "RAM", gm_battery: "Akku", gm_disk: "Speicher",
    gm_detected_apps: "Aktive Hintergrund-Apps", gm_detected_hint: "Wähle Apps, die im Gaming-Modus pausiert werden sollen.",
    gm_no_apps: "Keine schweren Hintergrund-Apps erkannt.", gm_rules: "Leistungsregeln",
    gm_auto: "Automatisch beim Spielstart aktivieren", gm_power: "Höchstleistung-Energieplan", gm_sleep: "Standby & Bildschirmsperre verhindern",
    gm_surprise: "Überrasch mich!", gm_no_game: "Kein Spiel aktiv", gm_playing: "Spielt:",
    launch_failed: "Start fehlgeschlagen:", game_closed: "beendet.", played_suffix: "gespielt", stores_word: "Stores",
    set_general: "Allgemein", set_appearance: "Design", set_library: "Bibliothek", set_controller: "Controller", set_about: "Über",
    set_language: "Sprache", set_language_hint: "Sprache der Benutzeroberfläche.",
    hub_sub: "Emulatoren, Recomp Launcher, Speicher, Save-Sync & Moonlight / WoL.",
    hub_emulators: "Emulatoren & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Speicher & Bereinigung",
    hub_savesync: "Save-Sync", hub_streaming: "Streaming & WoL",
  },
  it: {
    nav_home: "Home", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Store",
    nav_downloads: "Download", nav_hub: "Console Hub", nav_add: "Aggiungi", nav_updates: "Aggiorn.",
    nav_advanced: "Avanzate", nav_settings: "Impostazioni", nav_screen: "Schermo", nav_minimize: "Riduci", nav_quit: "Esci",
    btn_add_game: "Aggiungi gioco", btn_close: "Chiudi", btn_save: "Salva", btn_rescan: "Aggiorna store",
    tab_home: "Home", tab_all: "Tutti", tab_installed: "Installati", tab_favorites: "Preferiti", tab_unplayed: "Non giocati",
    all_stores: "Tutti gli store", search_ph: "Cerca giochi…",
    row_continue: "Continua a giocare", row_favorites: "Preferiti", row_ready: "Pronti da installare", row_library: "La tua libreria", row_stores: "Store",
    state_installed: "Installato", state_not_installed: "Non installato", state_cloud: "Cloud",
    state_ready_play: "Pronto per giocare", state_ready_install: "Pronto da installare",
    btn_play: "▶ Gioca", btn_install: "⬇ Installa", btn_cancel_dl: "✕ Annulla", btn_downloading: "Download",
    btn_fav: "☆ Preferito", btn_favorited: "★ Preferito", btn_game_settings: "Opzioni gioco", btn_open: "Apri",
    stores_title: "Store e account", stores_intro: "Accedi una volta nell'app: scarica e avvia i giochi direttamente da OmniPlay.",
    downloads_title: "Download", downloads_sub: "I giochi si scaricano e si installano dentro OmniPlay.",
    manual_title: "Aggiungi gioco manualmente", manual_sub: "Seleziona un eseguibile o trascina un gioco su OmniPlay.",
    empty_title: "La tua libreria è pronta", empty_sub: "Collega Steam, Epic, GOG, Amazon o itch.io, oppure aggiungi un gioco locale.",
    empty_cta: "Collega uno store o aggiungi un gioco",
    foot_play: "Gioca", foot_back: "Indietro", foot_fav: "Preferito", foot_opts: "Opzioni", foot_nav: "Naviga con D-pad, stick o frecce",
    gm_title: "⚡ Modalità Gaming", gm_sub: "Massimizza le prestazioni e sospendi le app in background.", gm_status_label: "Stato",
    gm_enable: "Attiva", gm_disable: "Disattiva", gm_ram: "RAM", gm_battery: "Batteria", gm_disk: "Disco",
    gm_detected_apps: "App attive in background", gm_detected_hint: "Seleziona le app da mettere in pausa in Modalità Gaming.",
    gm_no_apps: "Nessuna app pesante rilevata.", gm_rules: "Regole prestazioni",
    gm_auto: "Attiva automaticamente all'avvio di un gioco", gm_power: "Profilo Alte Prestazioni", gm_sleep: "Impedisci sospensione",
    gm_surprise: "Sorprendimi!", gm_no_game: "Nessun gioco in corso", gm_playing: "In gioco:",
    launch_failed: "Avvio fallito per", game_closed: "chiuso.", played_suffix: "giocate", stores_word: "store",
    set_general: "Generale", set_appearance: "Aspetto", set_library: "Libreria", set_controller: "Controller", set_about: "Info",
    set_language: "Lingua", set_language_hint: "Lingua dell'interfaccia.",
    hub_sub: "Emulatori, Recomp Launcher, Spazio, Salvataggi e Moonlight / WoL.",
    hub_emulators: "Emulatori & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Spazio & Pulizia",
    hub_savesync: "Salvataggi", hub_streaming: "Streaming & WoL",
  },
  pt: {
    nav_home: "Início", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Lojas",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Adicionar", nav_updates: "Atualiz.",
    nav_advanced: "Avançado", nav_settings: "Definições", nav_screen: "Tela", nav_minimize: "Minimizar", nav_quit: "Sair",
    btn_add_game: "Adicionar jogo", btn_close: "Fechar", btn_save: "Salvar", btn_rescan: "Atualizar lojas",
    tab_home: "Início", tab_all: "Todos", tab_installed: "Instalados", tab_favorites: "Favoritos", tab_unplayed: "Não jogados",
    all_stores: "Todas as lojas", search_ph: "Procurar jogos…",
    row_continue: "Continuar jogando", row_favorites: "Favoritos", row_ready: "Prontos para instalar", row_library: "Sua biblioteca", row_stores: "Lojas",
    state_installed: "Instalado", state_not_installed: "Não instalado", state_cloud: "Nuvem",
    state_ready_play: "Pronto para jogar", state_ready_install: "Pronto para instalar",
    btn_play: "▶ Jogar", btn_install: "⬇ Instalar", btn_cancel_dl: "✕ Cancelar", btn_downloading: "Baixando",
    btn_fav: "☆ Favorito", btn_favorited: "★ Favorito", btn_game_settings: "Opções do jogo", btn_open: "Abrir",
    stores_title: "Lojas e contas", stores_intro: "Conecte uma vez no app — baixe e jogue diretamente no OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Os jogos são baixados e instalados diretamente no OmniPlay.",
    manual_title: "Adicionar jogo manualmente", manual_sub: "Escolha um executável ou arraste um jogo para o OmniPlay.",
    empty_title: "Sua biblioteca está pronta", empty_sub: "Conecte Steam, Epic, GOG, Amazon ou itch.io — ou adicione um jogo local.",
    empty_cta: "Conectar loja ou adicionar jogo",
    foot_play: "Jogar", foot_back: "Voltar", foot_fav: "Favorito", foot_opts: "Opções", foot_nav: "Navegue com D-pad, analógico ou setas",
    gm_title: "⚡ Modo Gaming", gm_sub: "Otimiza o desempenho e pausa apps pesados em segundo plano.", gm_status_label: "Estado",
    gm_enable: "Ativar", gm_disable: "Desativar", gm_ram: "RAM", gm_battery: "Bateria", gm_disk: "Disco",
    gm_detected_apps: "Apps em segundo plano", gm_detected_hint: "Marque os apps para pausar no Modo Gaming.",
    gm_no_apps: "Nenhum app pesado detectado.", gm_rules: "Regras de desempenho",
    gm_auto: "Ativar automaticamente ao abrir um jogo", gm_power: "Plano de Alto Desempenho", gm_sleep: "Impedir suspensão",
    gm_surprise: "Surpreenda-me!", gm_no_game: "Nenhum jogo em execução", gm_playing: "Jogando:",
    launch_failed: "Falha ao iniciar", game_closed: "fechado.", played_suffix: "jogadas", stores_word: "lojas",
    set_general: "Geral", set_appearance: "Aparência", set_library: "Biblioteca", set_controller: "Controle", set_about: "Sobre",
    set_language: "Idioma", set_language_hint: "Idioma da interface.",
    hub_sub: "Emuladores, Recomp Launcher, Armazenamento, Saves e Moonlight / WoL.",
    hub_emulators: "Emuladores & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Armazenamento",
    hub_savesync: "Sinc. Saves", hub_streaming: "Streaming & WoL",
  },
  nl: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Winkels",
    nav_downloads: "Downloads", nav_hub: "Console Hub", nav_add: "Toevoegen", nav_updates: "Updates",
    nav_advanced: "Geavanceerd", nav_settings: "Instellingen", nav_screen: "Scherm", nav_minimize: "Minimaliseren", nav_quit: "Sluiten",
    btn_add_game: "Game toevoegen", btn_close: "Sluiten", btn_save: "Opslaan", btn_rescan: "Winkels vernieuwen",
    tab_home: "Start", tab_all: "Alle", tab_installed: "Geïnstalleerd", tab_favorites: "Favorieten", tab_unplayed: "Ongespeeld",
    all_stores: "Alle winkels", search_ph: "Games zoeken…",
    row_continue: "Verder spelen", row_favorites: "Favorieten", row_ready: "Klaar om te installeren", row_library: "Jouw bibliotheek", row_stores: "Winkels",
    state_installed: "Geïnstalleerd", state_not_installed: "Niet geïnstalleerd", state_cloud: "Cloud",
    state_ready_play: "Klaar om te spelen", state_ready_install: "Klaar om te installeren",
    btn_play: "▶ Spelen", btn_install: "⬇ Installeren", btn_cancel_dl: "✕ Annuleren", btn_downloading: "Downloaden",
    btn_fav: "☆ Favoriet", btn_favorited: "★ Favoriet", btn_game_settings: "Game-opties", btn_open: "Openen",
    stores_title: "Winkels & accounts", stores_intro: "Eenmaal inloggen — games direct downloaden en starten in OmniPlay.",
    downloads_title: "Downloads", downloads_sub: "Games worden direct in OmniPlay gedownload en geïnstalleerd.",
    manual_title: "Game handmatig toevoegen", manual_sub: "Kies een uitvoerbaar bestand of sleep een game naar OmniPlay.",
    empty_title: "Je bibliotheek is klaar", empty_sub: "Verbind Steam, Epic, GOG, Amazon of itch.io — of voeg een lokale game toe.",
    empty_cta: "Winkel verbinden of game toevoegen",
    foot_play: "Spelen", foot_back: "Terug", foot_fav: "Favoriet", foot_opts: "Opties", foot_nav: "Navigeer met D-pad, stick of pijltjes",
    gm_title: "⚡ Gaming-modus", gm_sub: "Verhoog prestaties en pauzeer zware achtergrond-apps.", gm_status_label: "Status",
    gm_enable: "Inschakelen", gm_disable: "Uitschakelen", gm_ram: "RAM", gm_battery: "Batterij", gm_disk: "Schijf",
    gm_detected_apps: "Actieve achtergrond-apps", gm_detected_hint: "Vink apps aan om te pauzeren tijdens Gaming-modus.",
    gm_no_apps: "Geen zware apps gedetecteerd.", gm_rules: "Prestatieregels",
    gm_auto: "Automatisch inschakelen bij starten", gm_power: "Hoge prestaties energieplan", gm_sleep: "Slaapstand voorkomen",
    gm_surprise: "Verras me!", gm_no_game: "Geen game actief", gm_playing: "Speelt:",
    launch_failed: "Starten mislukt:", game_closed: "gesloten.", played_suffix: "gespeeld", stores_word: "winkels",
    set_general: "Algemeen", set_appearance: "Uiterlijk", set_library: "Bibliotheek", set_controller: "Controller", set_about: "Over",
    set_language: "Taal", set_language_hint: "Taal van de interface.",
    hub_sub: "Emulators, Recomp Launcher, Opslag, Save Sync en Moonlight / WoL.",
    hub_emulators: "Emulators & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Opslag & Opschonen",
    hub_savesync: "Save Sync", hub_streaming: "Streaming & WoL",
  },
  pl: {
    nav_home: "Start", nav_bigpicture: "Big Picture", nav_gaming: "Gaming", nav_stores: "Sklepy",
    nav_downloads: "Pobieranie", nav_hub: "Centrum Konsoli", nav_add: "Dodaj", nav_updates: "Aktualiz.",
    nav_advanced: "Zaawans.", nav_settings: "Ustawienia", nav_screen: "Ekran", nav_minimize: "Minimalizuj", nav_quit: "Wyjdź",
    btn_add_game: "Dodaj grę", btn_close: "Zamknij", btn_save: "Zapisz", btn_rescan: "Odśwież sklepy",
    tab_home: "Start", tab_all: "Wszystkie", tab_installed: "Zainstalowane", tab_favorites: "Ulubione", tab_unplayed: "Nierozegrane",
    all_stores: "Wszystkie sklepy", search_ph: "Szukaj gier…",
    row_continue: "Kontynuuj grę", row_favorites: "Ulubione", row_ready: "Gotowe do instalacji", row_library: "Twoja biblioteka", row_stores: "Sklepy",
    state_installed: "Zainstalowano", state_not_installed: "Nie zainstalowano", state_cloud: "Chmura",
    state_ready_play: "Gotowe do gry", state_ready_install: "Gotowe do instalacji",
    btn_play: "▶ Graj", btn_install: "⬇ Zainstaluj", btn_cancel_dl: "✕ Anuluj", btn_downloading: "Pobieranie",
    btn_fav: "☆ Ulubione", btn_favorited: "★ Ulubione", btn_game_settings: "Opcje gry", btn_open: "Otwórz",
    stores_title: "Sklepy i konta", stores_intro: "Połącz raz w aplikacji — pobieraj i uruchamiaj gry prosto z OmniPlay.",
    downloads_title: "Pobieranie", downloads_sub: "Gry pobierają się i instalują bezpośrednio w OmniPlay.",
    manual_title: "Dodaj grę ręcznie", manual_sub: "Wskaż plik wykonywalny lub przeciągnij grę na okno OmniPlay.",
    empty_title: "Twoja biblioteka jest gotowa", empty_sub: "Połącz Steam, Epic, GOG, Amazon lub itch.io albo dodaj grę z dysku.",
    empty_cta: "Połącz sklep lub dodaj grę",
    foot_play: "Graj", foot_back: "Wstecz", foot_fav: "Ulubione", foot_opts: "Opcje", foot_nav: "Nawiguj padem lub strzałkami",
    gm_title: "⚡ Tryb Gaming", gm_sub: "Zwiększ wydajność i wstrzymaj ciężkie aplikacje w tle.", gm_status_label: "Status",
    gm_enable: "Włącz", gm_disable: "Wyłącz", gm_ram: "RAM", gm_battery: "Bateria", gm_disk: "Dysk",
    gm_detected_apps: "Aplikacje w tle", gm_detected_hint: "Zaznacz aplikacje do wstrzymania w Trybie Gaming.",
    gm_no_apps: "Brak wykrytych ciężkich aplikacji.", gm_rules: "Reguły wydajności",
    gm_auto: "Włącz automatycznie przy uruchomieniu gry", gm_power: "Plan Wysokiej Wydajności", gm_sleep: "Blokuj uśpienie ekranu",
    gm_surprise: "Zaskocz mnie!", gm_no_game: "Brak aktywnej gry", gm_playing: "Grasz w:",
    launch_failed: "Nie udało się uruchomić", game_closed: "zamknięto.", played_suffix: "gry", stores_word: "sklepy",
    set_general: "Ogólne", set_appearance: "Wygląd", set_library: "Biblioteka", set_controller: "Kontroler", set_about: "O aplikacji",
    set_language: "Język", set_language_hint: "Język interfejsu.",
    hub_sub: "Emulatory, Recomp Launcher, Miejsce na dysku, Zapisy i Moonlight / WoL.",
    hub_emulators: "Emulatory i Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Dysk i Czyszczenie",
    hub_savesync: "Synchronizacja", hub_streaming: "Streaming i WoL",
  },
  ru: {
    nav_home: "Главная", nav_bigpicture: "Big Picture", nav_gaming: "Игровой", nav_stores: "Магазины",
    nav_downloads: "Загрузки", nav_hub: "Консоль Хаб", nav_add: "Добавить", nav_updates: "Обновл.",
    nav_advanced: "Расшир.", nav_settings: "Настройки", nav_screen: "Экран", nav_minimize: "Свернуть", nav_quit: "Выход",
    btn_add_game: "Добавить игру", btn_close: "Закрыть", btn_save: "Сохранить", btn_rescan: "Обновить магазины",
    tab_home: "Главная", tab_all: "Все", tab_installed: "Установленные", tab_favorites: "Избранное", tab_unplayed: "Неигранные",
    all_stores: "Все магазины", search_ph: "Поиск игр…",
    row_continue: "Продолжить игру", row_favorites: "Избранное", row_ready: "Готовы к установке", row_library: "Библиотека", row_stores: "Магазины",
    state_installed: "Установлено", state_not_installed: "Не установлено", state_cloud: "Облако",
    state_ready_play: "Готово к запуску", state_ready_install: "Готово к установке",
    btn_play: "▶ Играть", btn_install: "⬇ Установить", btn_cancel_dl: "✕ Отмена", btn_downloading: "Загрузка",
    btn_fav: "☆ В избранное", btn_favorited: "★ Избранное", btn_game_settings: "Настройки игры", btn_open: "Открыть",
    stores_title: "Магазины и аккаунты", stores_intro: "Войдите один раз — загружайте и запускайте игры прямо в OmniPlay.",
    downloads_title: "Загрузки", downloads_sub: "Игры загружаются и устанавливаются прямо внутри OmniPlay.",
    manual_title: "Добавить игру вручную", manual_sub: "Выберите исполняемый файл или перетащите игру в OmniPlay.",
    empty_title: "Библиотека готова", empty_sub: "Подключите Steam, Epic, GOG, Amazon или itch.io — или добавьте игру с диска.",
    empty_cta: "Подключить магазин или добавить игру",
    foot_play: "Играть", foot_back: "Назад", foot_fav: "Избранное", foot_opts: "Опции", foot_nav: "Навигация геймпадом или стрелками",
    gm_title: "⚡ Игровой режим", gm_sub: "Максимум производительности и пауза фоновых программ.", gm_status_label: "Статус",
    gm_enable: "Включить", gm_disable: "Выключить", gm_ram: "ОЗУ", gm_battery: "Батарея", gm_disk: "Диск",
    gm_detected_apps: "Фоновые приложения", gm_detected_hint: "Отметьте приложения для паузы в Игровом режиме.",
    gm_no_apps: "Тяжёлых фоновых приложений не найдено.", gm_rules: "Правила производительности",
    gm_auto: "Включать автоматически при запуске игры", gm_power: "План высокой производительности", gm_sleep: "Запретить сон экрана",
    gm_surprise: "Удиви меня!", gm_no_game: "Нет запущенных игр", gm_playing: "Играет:",
    launch_failed: "Ошибка запуска", game_closed: "закрыто.", played_suffix: "в игре", stores_word: "магазина",
    set_general: "Общие", set_appearance: "Внешний вид", set_library: "Библиотека", set_controller: "Геймпад", set_about: "О программе",
    set_language: "Язык", set_language_hint: "Язык интерфейса.",
    hub_sub: "Эмуляторы, Recomp Launcher, Диск, Сохранения и Moonlight / WoL.",
    hub_emulators: "Эмуляторы и Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Диск и очистка",
    hub_savesync: "Сохранения", hub_streaming: "Стриминг и WoL",
  },
  ja: {
    nav_home: "ホーム", nav_bigpicture: "Big Picture", nav_gaming: "ゲーミング", nav_stores: "ストア",
    nav_downloads: "ダウンロード", nav_hub: "コンソールハブ", nav_add: "追加", nav_updates: "更新",
    nav_advanced: "詳細", nav_settings: "設定", nav_screen: "画面", nav_minimize: "最小化", nav_quit: "終了",
    btn_add_game: "ゲームを追加", btn_close: "閉じる", btn_save: "保存", btn_rescan: "ストアを再スキャン",
    tab_home: "ホーム", tab_all: "すべて", tab_installed: "インストール済", tab_favorites: "お気に入り", tab_unplayed: "未プレイ",
    all_stores: "すべてのストア", search_ph: "ゲームを検索…",
    row_continue: "続きをプレイ", row_favorites: "お気に入り", row_ready: "インストール可能", row_library: "ライブラリ", row_stores: "ストア",
    state_installed: "インストール済", state_not_installed: "未インストール", state_cloud: "クラウド",
    state_ready_play: "プレイ可能", state_ready_install: "インストール可能",
    btn_play: "▶ プレイ", btn_install: "⬇ インストール", btn_cancel_dl: "✕ キャンセル", btn_downloading: "ダウンロード中",
    btn_fav: "☆ お気に入り", btn_favorited: "★ お気に入り", btn_game_settings: "ゲーム設定", btn_open: "開く",
    stores_title: "ストアとアカウント", stores_intro: "アプリ内で一度連携すれば、OmniPlayから直接ダウンロード・起動できます。",
    downloads_title: "ダウンロード", downloads_sub: "ゲームはOmniPlay内で直接ダウンロード・インストールされます。",
    manual_title: "手動でゲームを追加", manual_sub: "実行ファイルを選択するか、ウィンドウへドラッグ＆ドロップしてください。",
    empty_title: "ライブラリの準備完了", empty_sub: "Steam、Epic、GOG、Amazon、itch.ioを連携するか、ローカルゲームを追加してください。",
    empty_cta: "ストアを連携・ゲームを追加",
    foot_play: "プレイ", foot_back: "戻る", foot_fav: "お気に入り", foot_opts: "ゲーム設定", foot_nav: "方向キーまたはスティックで操作",
    gm_title: "⚡ ゲーミングモード", gm_sub: "パフォーマンスを最適化し、重いバックグラウンドアプリを一時停止します。", gm_status_label: "状態",
    gm_enable: "有効化", gm_disable: "無効化", gm_ram: "RAM", gm_battery: "バッテリー", gm_disk: "空き容量",
    gm_detected_apps: "実行中のバックグラウンドアプリ", gm_detected_hint: "ゲーミングモード時に一時停止するアプリを選択してください。",
    gm_no_apps: "重いアプリは検出されませんでした。", gm_rules: "パフォーマンス設定",
    gm_auto: "ゲーム起動時に自動で有効化", gm_power: "高パフォーマンス電源プラン", gm_sleep: "スリープと画面ロックを防止",
    gm_surprise: "おまかせ起動！", gm_no_game: "実行中のゲームなし", gm_playing: "プレイ中:",
    launch_failed: "起動に失敗しました:", game_closed: "を終了しました。", played_suffix: "プレイ", stores_word: "ストア",
    set_general: "一般", set_appearance: "外観", set_library: "ライブラリ", set_controller: "コントローラー", set_about: "情報",
    set_language: "言語", set_language_hint: "UIの表示言語。",
    hub_sub: "エミュレーター、Recomp Launcher、ストレージ、セーブ同期、Moonlight / WoL。",
    hub_emulators: "エミュレーター & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "ストレージ整理",
    hub_savesync: "セーブ同期", hub_streaming: "ストリーミング & WoL",
  },
  ko: {
    nav_home: "홈", nav_bigpicture: "Big Picture", nav_gaming: "게이밍", nav_stores: "스토어",
    nav_downloads: "다운로드", nav_hub: "콘솔 허브", nav_add: "추가", nav_updates: "업데이트",
    nav_advanced: "고급", nav_settings: "설정", nav_screen: "화면", nav_minimize: "최소화", nav_quit: "종료",
    btn_add_game: "게임 추가", btn_close: "닫기", btn_save: "저장", btn_rescan: "스토어 새로고침",
    tab_home: "홈", tab_all: "전체", tab_installed: "설치됨", tab_favorites: "즐겨찾기", tab_unplayed: "미플레이",
    all_stores: "모든 스토어", search_ph: "게임 검색…",
    row_continue: "이어서 플레이", row_favorites: "즐겨찾기", row_ready: "설치 가능", row_library: "내 라이브러리", row_stores: "스토어",
    state_installed: "설치됨", state_not_installed: "미설치", state_cloud: "클라우드",
    state_ready_play: "플레이 준비됨", state_ready_install: "설치 준비됨",
    btn_play: "▶ 플레이", btn_install: "⬇ 설치", btn_cancel_dl: "✕ 취소", btn_downloading: "다운로드 중",
    btn_fav: "☆ 즐겨찾기", btn_favorited: "★ 즐겨찾기", btn_game_settings: "게임 설정", btn_open: "열기",
    stores_title: "스토어 및 계정", stores_intro: "앱 내에서 한 번만 연결하면 OmniPlay에서 바로 다운로드하고 실행할 수 있습니다.",
    downloads_title: "다운로드", downloads_sub: "게임이 OmniPlay 내에서 직접 다운로드 및 설치됩니다.",
    manual_title: "수동으로 게임 추가", manual_sub: "실행 파일을 선택하거나 창에 드래그 앤 드롭하세요.",
    empty_title: "라이브러리 준비 완료", empty_sub: "Steam, Epic, GOG, Amazon, itch.io를 연결하거나 로컬 게임을 추가하세요.",
    empty_cta: "스토어 연결 또는 게임 추가",
    foot_play: "플레이", foot_back: "뒤로", foot_fav: "즐겨찾기", foot_opts: "게임 설정", foot_nav: "방향키 또는 스틱으로 이동",
    gm_title: "⚡ 게이밍 모드", gm_sub: "성능을 높이고 백그라운드 앱을 일시 정지합니다.", gm_status_label: "상태",
    gm_enable: "켜기", gm_disable: "끄기", gm_ram: "RAM", gm_battery: "배터리", gm_disk: "디스크",
    gm_detected_apps: "실행 중인 백그라운드 앱", gm_detected_hint: "게이밍 모드에서 일시 정지할 앱을 선택하세요.",
    gm_no_apps: "감지된 무거운 앱이 없습니다.", gm_rules: "성능 규칙",
    gm_auto: "게임 실행 시 자동 활성화", gm_power: "고성능 전원 모드", gm_sleep: "절전 및 화면 잠금 방지",
    gm_surprise: "랜덤 추천!", gm_no_game: "실행 중인 게임 없음", gm_playing: "플레이 중:",
    launch_failed: "실행 실패:", game_closed: "종료됨.", played_suffix: "플레이", stores_word: "스토어",
    set_general: "일반", set_appearance: "외관", set_library: "라이브러리", set_controller: "컨트롤러", set_about: "정보",
    set_language: "언어", set_language_hint: "인터페이스 언어.",
    hub_sub: "에뮬레이터, Recomp Launcher, 저장소, 세이브 동기화, Moonlight / WoL.",
    hub_emulators: "에뮬레이터 & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "저장소 정리",
    hub_savesync: "세이브 동기화", hub_streaming: "스트리밍 & WoL",
  },
  zh: {
    nav_home: "主页", nav_bigpicture: "大屏模式", nav_gaming: "游戏模式", nav_stores: "商店",
    nav_downloads: "下载", nav_hub: "主机中心", nav_add: "添加", nav_updates: "更新",
    nav_advanced: "高级", nav_settings: "设置", nav_screen: "全屏", nav_minimize: "最小化", nav_quit: "退出",
    btn_add_game: "添加游戏", btn_close: "关闭", btn_save: "保存", btn_rescan: "刷新商店",
    tab_home: "主页", tab_all: "全部", tab_installed: "已安装", tab_favorites: "收藏", tab_unplayed: "未游玩",
    all_stores: "所有商店", search_ph: "搜索游戏…",
    row_continue: "继续游玩", row_favorites: "收藏夹", row_ready: "可安装", row_library: "我的游戏库", row_stores: "商店",
    state_installed: "已安装", state_not_installed: "未安装", state_cloud: "云端",
    state_ready_play: "可游玩", state_ready_install: "可安装",
    btn_play: "▶ 开始游戏", btn_install: "⬇ 安装", btn_cancel_dl: "✕ 取消下载", btn_downloading: "下载中",
    btn_fav: "☆ 收藏", btn_favorited: "★ 已收藏", btn_game_settings: "游戏选项", btn_open: "打开",
    stores_title: "商店与账号", stores_intro: "在应用内登录一次，即可直接在 OmniPlay 下载并启动游戏。",
    downloads_title: "下载管理", downloads_sub: "游戏将直接在 OmniPlay 内下载并安装。",
    manual_title: "手动添加游戏", manual_sub: "选择可执行文件，或将游戏直接拖放到窗口中。",
    empty_title: "游戏库已就绪", empty_sub: "连接 Steam、Epic、GOG、Amazon 或 itch.io，或添加本地游戏。",
    empty_cta: "连接商店或添加游戏",
    foot_play: "开始", foot_back: "返回", foot_fav: "收藏", foot_opts: "游戏选项", foot_nav: "使用手柄方向键、摇杆或键盘方向键导航",
    gm_title: "⚡ 游戏模式", gm_sub: "提升性能并在游玩时暂停高占用后台应用。", gm_status_label: "状态",
    gm_enable: "开启", gm_disable: "关闭", gm_ram: "内存", gm_battery: "电量", gm_disk: "磁盘",
    gm_detected_apps: "运行中的后台应用", gm_detected_hint: "勾选在游戏模式激活时自动暂停的应用。",
    gm_no_apps: "当前未检测到高占用后台应用。", gm_rules: "性能规则",
    gm_auto: "启动游戏时自动开启", gm_power: "高性能电源计划", gm_sleep: "阻止系统休眠和锁屏",
    gm_surprise: "随机选一款！", gm_no_game: "暂无运行中的游戏", gm_playing: "正在游玩：",
    launch_failed: "启动失败：", game_closed: "已关闭。", played_suffix: "已玩", stores_word: "个商店",
    set_general: "常规", set_appearance: "外观", set_library: "游戏库", set_controller: "手柄", set_about: "关于",
    set_language: "语言", set_language_hint: "界面显示语言。",
    hub_sub: "模拟器、Recomp 启动器、存储清理、存档同步与 Moonlight / 远程唤醒。",
    hub_emulators: "模拟器与 Switch 1", hub_recomp: "Recomp 启动器", hub_storage: "存储与清理",
    hub_savesync: "存档同步", hub_streaming: "串流与 WoL",
  },
  tr: {
    nav_home: "Ana Sayfa", nav_bigpicture: "Big Picture", nav_gaming: "Oyun Modu", nav_stores: "Mağazalar",
    nav_downloads: "İndirmeler", nav_hub: "Konsol Merkezi", nav_add: "Ekle", nav_updates: "Güncelleme",
    nav_advanced: "Gelişmiş", nav_settings: "Ayarlar", nav_screen: "Ekran", nav_minimize: "Küçült", nav_quit: "Çıkış",
    btn_add_game: "Oyun ekle", btn_close: "Kapat", btn_save: "Kaydet", btn_rescan: "Mağazaları yenile",
    tab_home: "Ana Sayfa", tab_all: "Tümü", tab_installed: "Yüklü", tab_favorites: "Favoriler", tab_unplayed: "Oynanmamış",
    all_stores: "Tüm mağazalar", search_ph: "Oyun ara…",
    row_continue: "Oynamaya devam et", row_favorites: "Favoriler", row_ready: "Yüklemeye hazır", row_library: "Kütüphanen", row_stores: "Mağazalar",
    state_installed: "Yüklü", state_not_installed: "Yüklü değil", state_cloud: "Bulut",
    state_ready_play: "Oynamaya hazır", state_ready_install: "Yüklemeye hazır",
    btn_play: "▶ Oyna", btn_install: "⬇ Yükle", btn_cancel_dl: "✕ İptal", btn_downloading: "İndiriliyor",
    btn_fav: "☆ Favori", btn_favorited: "★ Favori", btn_game_settings: "Oyun ayarları", btn_open: "Aç",
    stores_title: "Mağazalar ve hesaplar", stores_intro: "Bir kez bağlan — oyunları doğrudan OmniPlay içinden indir ve başlat.",
    downloads_title: "İndirmeler", downloads_sub: "Oyunlar doğrudan OmniPlay içinde indirilir ve kurulur.",
    manual_title: "Manuel oyun ekle", manual_sub: "Bir çalıştırılabilir dosya seçin veya oyunu OmniPlay'e sürükleyin.",
    empty_title: "Kütüphanen hazır", empty_sub: "Steam, Epic, GOG, Amazon veya itch.io bağla ya da yerel bir oyun ekle.",
    empty_cta: "Mağaza bağla veya oyun ekle",
    foot_play: "Oyna", foot_back: "Geri", foot_fav: "Favori", foot_opts: "Ayarlar", foot_nav: "D-pad, analog veya ok tuşlarıyla gezin",
    gm_title: "⚡ Oyun Modu", gm_sub: "Performansı artır ve ağır arka plan uygulamalarını duraklat.", gm_status_label: "Durum",
    gm_enable: "Aç", gm_disable: "Kapat", gm_ram: "RAM", gm_battery: "Pil", gm_disk: "Disk",
    gm_detected_apps: "Arka plan uygulamaları", gm_detected_hint: "Oyun Modu açıkken duraklatılacak uygulamaları seçin.",
    gm_no_apps: "Ağır arka plan uygulaması bulunamadı.", gm_rules: "Performans kuralları",
    gm_auto: "Oyun başlarken otomatik aç", gm_power: "Yüksek Performans güç planı", gm_sleep: "Uyku modunu engelle",
    gm_surprise: "Beni Şaşırt!", gm_no_game: "Çalışan oyun yok", gm_playing: "Oynanıyor:",
    launch_failed: "Başlatılamadı:", game_closed: "kapandı.", played_suffix: "oynandı", stores_word: "mağaza",
    set_general: "Genel", set_appearance: "Görünüm", set_library: "Kütüphane", set_controller: "Kontrolcü", set_about: "Hakkında",
    set_language: "Dil", set_language_hint: "Arayüz dili.",
    hub_sub: "Emülatörler, Recomp Launcher, Depolama, Kayıt Eşitleme ve Moonlight / WoL.",
    hub_emulators: "Emülatörler & Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "Depolama & Temizlik",
    hub_savesync: "Kayıt Eşitleme", hub_streaming: "Akış & WoL",
  },
  ar: {
    nav_home: "الرئيسية", nav_bigpicture: "الشاشة الكبيرة", nav_gaming: "وضع اللعب", nav_stores: "المتاجر",
    nav_downloads: "التنزيلات", nav_hub: "مركز الألعاب", nav_add: "إضافة", nav_updates: "التحديثات",
    nav_advanced: "متقدم", nav_settings: "الإعدادات", nav_screen: "الشاشة", nav_minimize: "تصغير", nav_quit: "خروج",
    btn_add_game: "إضافة لعبة", btn_close: "إغلاق", btn_save: "حفظ", btn_rescan: "تحديث المتاجر",
    tab_home: "الرئيسية", tab_all: "الكل", tab_installed: "المثبتة", tab_favorites: "المفضلة", tab_unplayed: "لم تُلعب",
    all_stores: "كل المتاجر", search_ph: "ابحث عن لعبة…",
    row_continue: "متابعة اللعب", row_favorites: "المفضلة", row_ready: "جاهزة للتثبيت", row_library: "مكتبتك", row_stores: "المتاجر",
    state_installed: "مثبتة", state_not_installed: "غير مثبتة", state_cloud: "سحابي",
    state_ready_play: "جاهزة للعب", state_ready_install: "جاهزة للتثبيت",
    btn_play: "▶ العب", btn_install: "⬇ تثبيت", btn_cancel_dl: "✕ إلغاء", btn_downloading: "جاري التنزيل",
    btn_fav: "☆ مفضلة", btn_favorited: "★ مفضلة", btn_game_settings: "إعدادات اللعبة", btn_open: "فتح",
    stores_title: "المتاجر والحسابات", stores_intro: "سجّل الدخول مرة واحدة داخل التطبيق لتنزيل الألعاب وتشغيلها مباشرة.",
    downloads_title: "التنزيلات", downloads_sub: "يتم تنزيل الألعاب وتثبيتها مباشرة داخل OmniPlay.",
    manual_title: "إضافة لعبة يدوياً", manual_sub: "اختر ملف التشغيل أو اسحب اللعبة وأفلتها هنا.",
    empty_title: "مكتبتك جاهزة", empty_sub: "اربط Steam أو Epic أو GOG أو Amazon أو itch.io أو أضف لعبة محلية.",
    empty_cta: "ربط متجر أو إضافة لعبة",
    foot_play: "العب", foot_back: "رجوع", foot_fav: "مفضلة", foot_opts: "إعدادات", foot_nav: "تنقّل بذراع التحكم أو الأسهم",
    gm_title: "⚡ وضع اللعب", gm_sub: "تحسين الأداء وإيقاف التطبيقات الثقيلة في الخلفية مؤقتاً.", gm_status_label: "الحالة",
    gm_enable: "تفعيل", gm_disable: "إيقاف", gm_ram: "الذاكرة", gm_battery: "البطارية", gm_disk: "القرص",
    gm_detected_apps: "تطبيقات الخلفية النشطة", gm_detected_hint: "حدد التطبيقات لإيقافها مؤقتاً أثناء وضع اللعب.",
    gm_no_apps: "لم يتم اكتشاف تطبيقات ثقيلة حالياً.", gm_rules: "قواعد الأداء",
    gm_auto: "تفعيل تلقائي عند تشغيل لعبة", gm_power: "خطة الأداء العالي", gm_sleep: "منع السكون وقفل الشاشة",
    gm_surprise: "فاجئني!", gm_no_game: "لا توجد لعبة قيد التشغيل", gm_playing: "قيد اللعب:",
    launch_failed: "فشل تشغيل", game_closed: "تم الإغلاق.", played_suffix: "لعب", stores_word: "متاجر",
    set_general: "عام", set_appearance: "المظهر", set_library: "المكتبة", set_controller: "وحدة التحكم", set_about: "حول",
    set_language: "اللغة", set_language_hint: "لغة الواجهة.",
    hub_sub: "المحاكيات، Recomp Launcher، التخزين، مزامنة الحفظ و Moonlight / WoL.",
    hub_emulators: "المحاكيات و Switch 1", hub_recomp: "Recomp Launcher", hub_storage: "التخزين والتنظيف",
    hub_savesync: "مزامنة الحفظ", hub_streaming: "البث و WoL",
  },
};

const I18N_EXTRA = {
  en: {
    nav_desktop: "Desktop", btn_uninstall: "Uninstall",
    quit_title: "Quit OmniPlay?", quit_stay: "Stay",
    quit_msg_saved: "Your library and settings are saved.",
    quit_msg_dl: "A download is in progress. Quitting now will stop active downloads.",
    welcome_title: "Welcome to OmniPlay",
    welcome_sub: "Every store, one Big Screen console library. Sign in right inside OmniPlay, install and play.",
    welcome_step1: "Connect Epic, GOG, Amazon, Steam or itch.io in one click — no terminal needed.",
    welcome_step2: "Your installed and owned games appear together with cover art.",
    welcome_step3: "Press Play or Install directly from your controller or keyboard.",
    welcome_connect: "Connect my stores", welcome_skip: "Skip, show my games",
    store_connected: "Connected", store_connect: "Connect", store_disconnect: "Disconnect",
    store_install_connect: "Install & connect", store_oneclick: "One-click setup",
    store_ready_signin: "Ready to sign in", store_local: "Local detect", store_not_detected: "Not detected",
    store_games_count: "games in library", btn_rescan_short: "Rescan",
    btn_details: "Details", btn_fetch_hd_art: "✨ Fetch HD covers",
    gd_playtime: "Playtime", gd_size: "Install size", gd_store_label: "Store",
    gd_path: "Install folder", gd_about: "About this game",
    gd_no_desc: "No description provided by this store yet.",
    gd_hltb: "HowLongToBeat", gd_hltb_main: "Main Story", gd_hltb_plus: "Main + Sides", gd_hltb_complete: "Completionist",
    gd_achievements: "Achievements", gd_screenshots: "Screenshots", gd_import_shot: "+ Import screenshot",
    free_prime_btn: "Prime Gaming ↗",
    nav_cloud: "Cloud Gaming", nav_free: "Free Games",
    power_sleep: "🌙 Sleep", power_restart: "🔄 Restart", power_shutdown: "⏻ Shut down",
    cloud_title: "☁️ Xbox Cloud Gaming (Game Pass)",
    cloud_sub: "Stream Game Pass Ultimate titles (plus free-to-play Fortnite) right inside OmniPlay with native controller support.",
    cloud_cta_title: "Play Xbox Game Pass instantly in the cloud",
    cloud_cta_sub: "Sign in with your Microsoft account inside OmniPlay's dedicated Cloud Gaming window — zero downloads required.",
    cloud_launch_btn: "▶ Open Xbox Cloud Gaming",
    cloud_quick_title: "Quick launch on Xbox Cloud",
    cloud_eco_title: "Detected Xbox PC / Cloud companions (Xodus, OpenXCloud, Greenlight)",
    cloud_eco_sub: "Xodus brings native PC Game Pass titles to Linux via GDK/Proton; OpenXCloud & Greenlight offer native WebRTC cloud clients.",
    free_title: "🎁 Weekly Free Games",
    free_sub: "Live free game drops from Epic Games Store — claim them before they expire.",
    switcher_title: "Quick Resume & Recent",
    row_lightweight: "Quick installs (< 10 GB)",
  },
  fr: {
    nav_desktop: "Bureau", btn_uninstall: "Désinstaller",
    quit_title: "Quitter OmniPlay ?", quit_stay: "Rester",
    quit_msg_saved: "Votre bibliothèque et vos paramètres sont enregistrés.",
    quit_msg_dl: "Un téléchargement est en cours. Quitter maintenant l'interrompra.",
    welcome_title: "Bienvenue dans OmniPlay",
    welcome_sub: "Tous vos stores dans une seule console Big Screen. Connectez-vous ici, installez et jouez.",
    welcome_step1: "Connectez Epic, GOG, Amazon, Steam ou itch.io en un clic — sans terminal.",
    welcome_step2: "Vos jeux installés et possédés apparaissent ensemble avec leurs jaquettes.",
    welcome_step3: "Appuyez sur Jouer ou Installer directement à la manette ou au clavier.",
    welcome_connect: "Connecter mes stores", welcome_skip: "Passer, voir mes jeux",
    store_connected: "Connecté", store_connect: "Connecter", store_disconnect: "Déconnecter",
    store_install_connect: "Installer et connecter", store_oneclick: "Installation 1 clic",
    store_ready_signin: "Prêt à se connecter", store_local: "Détection locale", store_not_detected: "Non détecté",
    store_games_count: "jeux dans la bibliothèque", btn_rescan_short: "Actualiser",
    btn_details: "Fiche du jeu", btn_fetch_hd_art: "✨ Jaquettes HD auto",
    gd_playtime: "Temps de jeu", gd_size: "Taille sur disque", gd_store_label: "Store",
    gd_path: "Dossier d'installation", gd_about: "À propos de ce jeu",
    gd_no_desc: "Aucune description fournie par ce store pour le moment.",
    gd_hltb: "HowLongToBeat", gd_hltb_main: "Histoire principale", gd_hltb_plus: "Histoire + Extras", gd_hltb_complete: "100 %",
    gd_achievements: "Succès", gd_screenshots: "Captures d'écran", gd_import_shot: "+ Importer une capture",
    free_prime_btn: "Prime Gaming ↗",
    nav_cloud: "Cloud Gaming", nav_free: "Jeux gratuits",
    power_sleep: "🌙 Veille", power_restart: "🔄 Redémarrer", power_shutdown: "⏻ Éteindre",
    cloud_title: "☁️ Xbox Cloud Gaming (Game Pass)",
    cloud_sub: "Jouez en streaming à Xbox Game Pass Ultimate (et Fortnite gratuitement) directement dans OmniPlay à la manette.",
    cloud_cta_title: "Jouez à Xbox Game Pass instantanément dans le cloud",
    cloud_cta_sub: "Connectez-vous à votre compte Microsoft dans la fenêtre dédiée d'OmniPlay — aucun téléchargement requis.",
    cloud_launch_btn: "▶ Lancer Xbox Cloud Gaming",
    cloud_quick_title: "Lancement rapide Xbox Cloud",
    cloud_eco_title: "Compagnons Xbox PC / Cloud détectés (Xodus, OpenXCloud, Greenlight)",
    cloud_eco_sub: "Xodus fait tourner PC Game Pass nativement sur Linux via GDK/Proton ; OpenXCloud et Greenlight sont des clients WebRTC natifs.",
    free_title: "🎁 Jeux gratuits de la semaine",
    free_sub: "Les jeux offerts en direct sur l'Epic Games Store — réclamez-les avant la fin de l'offre.",
    switcher_title: "Quick Resume & Récents",
    row_lightweight: "Jeux légers (< 10 Go)",
  },
  es: {
    nav_desktop: "Escritorio", btn_uninstall: "Desinstalar",
    quit_title: "¿Salir de OmniPlay?", quit_stay: "Quedarse",
    quit_msg_saved: "Tu biblioteca y ajustes están guardados.",
    quit_msg_dl: "Hay una descarga en curso. Salir ahora la detendrá.",
    welcome_title: "Bienvenido a OmniPlay", welcome_sub: "Todas tus tiendas en una sola consola Big Screen.",
    welcome_step1: "Conecta Epic, GOG, Amazon, Steam o itch.io en un clic.",
    welcome_step2: "Tus juegos instalados y comprados aparecen juntos con sus carátulas.",
    welcome_step3: "Pulsa Jugar o Instalar directamente con tu mando o teclado.",
    welcome_connect: "Conectar mis tiendas", welcome_skip: "Omitir, ver mis juegos",
    store_connected: "Conectado", store_connect: "Conectar", store_disconnect: "Desconectar",
    store_install_connect: "Instalar y conectar", store_oneclick: "Configuración 1 clic",
    store_ready_signin: "Listo para iniciar sesión", store_local: "Detección local", store_not_detected: "No detectado",
    store_games_count: "juegos en biblioteca", btn_rescan_short: "Actualizar",
  },
  de: {
    nav_desktop: "Desktop", btn_uninstall: "Deinstallieren",
    quit_title: "OmniPlay beenden?", quit_stay: "Bleiben",
    quit_msg_saved: "Deine Bibliothek und Einstellungen sind gespeichert.",
    quit_msg_dl: "Ein Download läuft. Beim Beenden wird er abgebrochen.",
    welcome_title: "Willkommen bei OmniPlay", welcome_sub: "Alle Stores in einer Big-Screen-Konsole.",
    welcome_step1: "Verbinde Epic, GOG, Amazon, Steam oder itch.io mit einem Klick.",
    welcome_step2: "Deine installierten und gekauften Spiele erscheinen gemeinsam mit Covern.",
    welcome_step3: "Starte oder installiere direkt mit Controller oder Tastatur.",
    welcome_connect: "Stores verbinden", welcome_skip: "Überspringen",
    store_connected: "Verbunden", store_connect: "Verbinden", store_disconnect: "Trennen",
    store_install_connect: "Installieren & verbinden", store_oneclick: "1-Klick-Setup",
    store_ready_signin: "Bereit zur Anmeldung", store_local: "Lokal erkannt", store_not_detected: "Nicht erkannt",
    store_games_count: "Spiele in Bibliothek", btn_rescan_short: "Aktualisieren",
  },
  it: {
    nav_desktop: "Desktop", btn_uninstall: "Disinstalla",
    quit_title: "Uscire da OmniPlay?", quit_stay: "Resta",
    quit_msg_saved: "Libreria e impostazioni sono salvate.",
    quit_msg_dl: "Download in corso. Uscendo ora verrà interrotto.",
    welcome_title: "Benvenuto su OmniPlay", welcome_sub: "Tutti i tuoi store in un'unica console Big Screen.",
    welcome_step1: "Collega Epic, GOG, Amazon, Steam o itch.io in un clic.",
    welcome_step2: "I tuoi giochi installati e posseduti appaiono insieme con le copertine.",
    welcome_step3: "Premi Gioca o Installa dal controller o dalla tastiera.",
    welcome_connect: "Collega i miei store", welcome_skip: "Salta, mostra i giochi",
    store_connected: "Connesso", store_connect: "Connetti", store_disconnect: "Disconnetti",
    store_install_connect: "Installa e connetti", store_oneclick: "Configurazione 1 clic",
    store_ready_signin: "Pronto per accedere", store_local: "Rilevamento locale", store_not_detected: "Non rilevato",
    store_games_count: "giochi in libreria", btn_rescan_short: "Aggiorna",
  },
  pt: {
    nav_desktop: "Desktop", btn_uninstall: "Desinstalar",
    quit_title: "Sair do OmniPlay?", quit_stay: "Ficar",
    quit_msg_saved: "Sua biblioteca e definições estão salvas.",
    quit_msg_dl: "Um download está em andamento. Sair agora irá interrompê-lo.",
    welcome_title: "Bem-vindo ao OmniPlay", welcome_sub: "Todas as suas lojas em um console Big Screen.",
    welcome_step1: "Conecte Epic, GOG, Amazon, Steam ou itch.io em um clique.",
    welcome_step2: "Seus jogos instalados e comprados aparecem juntos com capas.",
    welcome_step3: "Pressione Jogar ou Instalar pelo controle ou teclado.",
    welcome_connect: "Conectar minhas lojas", welcome_skip: "Pular, ver meus jogos",
    store_connected: "Conectado", store_connect: "Conectar", store_disconnect: "Desconectar",
    store_install_connect: "Instalar e conectar", store_oneclick: "Setup 1 clique",
    store_ready_signin: "Pronto para entrar", store_local: "Detecção local", store_not_detected: "Não detectado",
    store_games_count: "jogos na biblioteca", btn_rescan_short: "Atualizar",
  },
  nl: {
    nav_desktop: "Bureaublad", btn_uninstall: "Verwijderen",
    quit_title: "OmniPlay sluiten?", quit_stay: "Blijven",
    quit_msg_saved: "Je bibliotheek en instellingen zijn opgeslagen.",
    quit_msg_dl: "Er loopt een download. Sluiten stopt deze download.",
    welcome_title: "Welkom bij OmniPlay", welcome_sub: "Alle winkels in één Big Screen-console.",
    welcome_step1: "Verbind Epic, GOG, Amazon, Steam of itch.io met één klik.",
    welcome_step2: "Je geïnstalleerde en gekochte games verschijnen samen met hoezen.",
    welcome_step3: "Druk op Spelen of Installeren met controller of toetsenbord.",
    welcome_connect: "Winkels verbinden", welcome_skip: "Overslaan",
    store_connected: "Verbonden", store_connect: "Verbinden", store_disconnect: "Ontkoppelen",
    store_install_connect: "Installeren & verbinden", store_oneclick: "1-klik setup",
    store_ready_signin: "Klaar om in te loggen", store_local: "Lokaal gedetecteerd", store_not_detected: "Niet gevonden",
    store_games_count: "games in bibliotheek", btn_rescan_short: "Vernieuwen",
  },
  pl: {
    nav_desktop: "Pulpit", btn_uninstall: "Odinstaluj",
    quit_title: "Wyjść z OmniPlay?", quit_stay: "Zostań",
    quit_msg_saved: "Twoja biblioteka i ustawienia są zapisane.",
    quit_msg_dl: "Trwa pobieranie. Wyjście przerwie aktywne pobieranie.",
    welcome_title: "Witaj w OmniPlay", welcome_sub: "Wszystkie sklepy w jednej konsoli Big Screen.",
    welcome_step1: "Połącz Epic, GOG, Amazon, Steam lub itch.io jednym kliknięciem.",
    welcome_step2: "Zainstalowane i posiadane gry pojawiają się razem z okładkami.",
    welcome_step3: "Naciśnij Graj lub Zainstaluj padem albo klawiaturą.",
    welcome_connect: "Połącz sklepy", welcome_skip: "Pomiń",
    store_connected: "Połączono", store_connect: "Połącz", store_disconnect: "Rozłącz",
    store_install_connect: "Zainstaluj i połącz", store_oneclick: "Konfiguracja 1 klik",
    store_ready_signin: "Gotowe do logowania", store_local: "Lokalnie", store_not_detected: "Nie wykryto",
    store_games_count: "gier w bibliotece", btn_rescan_short: "Odśwież",
  },
  ru: {
    nav_desktop: "Рабочий стол", btn_uninstall: "Удалить",
    quit_title: "Выйти из OmniPlay?", quit_stay: "Остаться",
    quit_msg_saved: "Библиотека и настройки сохранены.",
    quit_msg_dl: "Идёт загрузка. Выход остановит активные загрузки.",
    welcome_title: "Добро пожаловать в OmniPlay", welcome_sub: "Все магазины в одной консоли Big Screen.",
    welcome_step1: "Подключите Epic, GOG, Amazon, Steam или itch.io в один клик.",
    welcome_step2: "Установленные и купленные игры отображаются вместе с обложками.",
    welcome_step3: "Нажмите Играть или Установить с геймпада или клавиатуры.",
    welcome_connect: "Подключить магазины", welcome_skip: "Пропустить",
    store_connected: "Подключено", store_connect: "Подключить", store_disconnect: "Отключить",
    store_install_connect: "Установить и войти", store_oneclick: "Установка в 1 клик",
    store_ready_signin: "Готово ко входу", store_local: "Локально", store_not_detected: "Не найдено",
    store_games_count: "игр в библиотеке", btn_rescan_short: "Обновить",
  },
  ja: {
    nav_desktop: "デスクトップ", btn_uninstall: "アンインストール",
    quit_title: "OmniPlayを終了しますか？", quit_stay: "キャンセル",
    quit_msg_saved: "ライブラリと設定は保存されています。",
    quit_msg_dl: "ダウンロード中です。終了すると中断されます。",
    welcome_title: "OmniPlayへようこそ", welcome_sub: "すべてのストアを1つのコンソール画面に統合。",
    welcome_step1: "Epic、GOG、Amazon、Steam、itch.ioをワンクリックで連携。",
    welcome_step2: "所有・インストール済みのゲームをアートワーク付きで一覧表示。",
    welcome_step3: "コントローラーやキーボードからそのままプレイ・インストール。",
    welcome_connect: "ストアを連携", welcome_skip: "スキップ",
    store_connected: "連携済み", store_connect: "連携する", store_disconnect: "連携解除",
    store_install_connect: "導入して連携", store_oneclick: "ワンクリック設定",
    store_ready_signin: "サインイン可能", store_local: "ローカル検出", store_not_detected: "未検出",
    store_games_count: "本のゲーム", btn_rescan_short: "再スキャン",
  },
  ko: {
    nav_desktop: "데스크톱", btn_uninstall: "제거",
    quit_title: "OmniPlay를 종료할까요?", quit_stay: "머무르기",
    quit_msg_saved: "라이브러리와 설정이 저장되었습니다.",
    quit_msg_dl: "다운로드가 진행 중입니다. 종료하면 중단됩니다.",
    welcome_title: "OmniPlay에 오신 것을 환영합니다", welcome_sub: "모든 스토어를 하나의 콘솔 라이브러리에.",
    welcome_step1: "Epic, GOG, Amazon, Steam, itch.io를 원클릭으로 연결하세요.",
    welcome_step2: "설치된 게임과 보유한 게임이 표지와 함께 표시됩니다.",
    welcome_step3: "컨트롤러나 키보드로 바로 플레이 또는 설치하세요.",
    welcome_connect: "스토어 연결", welcome_skip: "건너뛰기",
    store_connected: "연결됨", store_connect: "연결", store_disconnect: "연결 해제",
    store_install_connect: "설치 및 연결", store_oneclick: "원클릭 설정",
    store_ready_signin: "로그인 준비됨", store_local: "로컬 감지", store_not_detected: "감지 안 됨",
    store_games_count: "개의 게임", btn_rescan_short: "새로고침",
  },
  zh: {
    nav_desktop: "桌面模式", btn_uninstall: "卸载",
    quit_title: "退出 OmniPlay？", quit_stay: "留下",
    quit_msg_saved: "您的游戏库和设置已保存。",
    quit_msg_dl: "正在下载游戏，现在退出将中断下载。",
    welcome_title: "欢迎使用 OmniPlay", welcome_sub: "将所有商店汇聚于一个大屏主机界面。",
    welcome_step1: "一键连接 Epic、GOG、Amazon、Steam 或 itch.io。",
    welcome_step2: "已安装和已拥有的游戏将附带封面集中展示。",
    welcome_step3: "直接使用手柄或键盘启动或安装游戏。",
    welcome_connect: "连接我的商店", welcome_skip: "跳过，查看游戏",
    store_connected: "已连接", store_connect: "连接", store_disconnect: "断开",
    store_install_connect: "安装并连接", store_oneclick: "一键配置",
    store_ready_signin: "可登录", store_local: "本地检测", store_not_detected: "未检测到",
    store_games_count: "款游戏", btn_rescan_short: "刷新",
  },
  tr: {
    nav_desktop: "Masaüstü", btn_uninstall: "Kaldır",
    quit_title: "OmniPlay kapatılsın mı?", quit_stay: "Kal",
    quit_msg_saved: "Kütüphanen ve ayarların kaydedildi.",
    quit_msg_dl: "Bir indirme sürüyor. Şimdi kapatmak indirmeyi durdurur.",
    welcome_title: "OmniPlay'e Hoş Geldin", welcome_sub: "Tüm mağazalar tek bir konsol arayüzünde.",
    welcome_step1: "Epic, GOG, Amazon, Steam veya itch.io hesaplarını tek tıkla bağla.",
    welcome_step2: "Yüklü ve sahip olduğun oyunlar kapaklarıyla birlikte görünür.",
    welcome_step3: "Kontrolcü veya klavyeyle doğrudan Oyna veya Yükle.",
    welcome_connect: "Mağazalarımı bağla", welcome_skip: "Atla, oyunları göster",
    store_connected: "Bağlı", store_connect: "Bağlan", store_disconnect: "Bağlantıyı kes",
    store_install_connect: "Kur ve bağlan", store_oneclick: "Tek tık kurulum",
    store_ready_signin: "Giriş hazır", store_local: "Yerel algılama", store_not_detected: "Bulunamadı",
    store_games_count: "oyun", btn_rescan_short: "Yenile",
  },
  ar: {
    nav_desktop: "سطح المكتب", btn_uninstall: "إلغاء التثبيت",
    quit_title: "الخروج من OmniPlay؟", quit_stay: "البقاء",
    quit_msg_saved: "تم حفظ مكتبتك وإعداداتك.",
    quit_msg_dl: "هناك تنزيل قيد التقدم. سيؤدي الخروج الآن إلى إيقافه.",
    welcome_title: "مرحباً بك في OmniPlay", welcome_sub: "كل متاجرك في واجهة جهاز ألعاب واحدة.",
    welcome_step1: "اربط Epic أو GOG أو Amazon أو Steam أو itch.io بنقرة واحدة.",
    welcome_step2: "تظهر ألعابك المثبتة والمملوكة مع أغلفتها.",
    welcome_step3: "اضغط العب أو تثبيت مباشرة بذراع التحكم أو لوحة المفاتيح.",
    welcome_connect: "ربط متاجري", welcome_skip: "تخطي، عرض ألعابي",
    store_connected: "متصل", store_connect: "اتصال", store_disconnect: "قطع الاتصال",
    store_install_connect: "تثبيت واتصال", store_oneclick: "إعداد بنقرة واحدة",
    store_ready_signin: "جاهز لتسجيل الدخول", store_local: "كشف محلي", store_not_detected: "غير مكتشف",
    store_games_count: "ألعاب في المكتبة", btn_rescan_short: "تحديث",
  },
};

function t(key) {
  const lang = settings?.language || "en";
  return (
    I18N[lang]?.[key] ||
    I18N_EXTRA[lang]?.[key] ||
    I18N.en[key] ||
    I18N_EXTRA.en[key] ||
    key
  );
}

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
    ["Invisible Steam & SteamCMD", "steam_client", "working", "Runs the official Steam client silently in the background for DRM/Steamworks games, tracks install progress, and supports optional SteamCMD downloads.", "settings"],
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
    ["Launch diagnostics", "launch_status", "working", "Tells real launch failures apart from normal Wine/Proton startup output and keeps tracking games started by forking launchers."],
    ["Launch log viewer", "launch_log", "working", "Captures stdout/stderr of each launch into per-game logs, viewable from Game Detail or the View log action on launch failures."],
    ["Per-game settings & upscaling", "upscale", "working", "GameMode, MangoHud, gamescope FSR, OptiScaler with anti-cheat warning.", "game-settings"],
    ["Proton builds", "proton", "working", "Steam and custom builds detected, GE-Proton preferred, umu-launcher when present.", "settings"],
    ["GE-Proton download", "geproton", "working", "One-click download & install of latest GE-Proton in Settings → Proton.", "settings"],
    ["Compatibility tool manager", "runners", "working", "Linux: detect Proton/Wine builds (Steam, GE-Proton, Heroic, Lutris, system Wine), install or remove GE-Proton releases with checksum verification, global and per-game runner choice, shader cache sizes and cleanup.", "settings"],
    ["Proton health / rollback", "proton_health", "logic", "Repeated crashes on a new Proton build trigger rollback to the working one."],
    ["Anti-cheat status", "anticheat", "logic", "Linux anti-cheat compatibility shown before launch; never circumvention."],
    ["Community fixes", "fixes", "logic", "Reversible FPS unlocks, ultrawide and Proton tweaks."],
    ["FPS overlay", "overlay", "working", "MangoHud toggle per game in Game Settings."],
    ["Game mode & captures", "gamemode", "working", "Feral GameMode toggle per game in Game Settings."],
    ["Instant resume", "suspend", "logic", "Honest per platform: suspend on Linux handhelds, relaunch-only on Windows/macOS."],
    ["Guides & maps overlay", "guides", "logic", "Your bookmarks and guide files, ordered for the overlay."],
    ["Spectator mode", "spectator", "logic", "Watch-only guests, promotable to co-op input."],
    ["ROM library", "rom_library", "working", "Your ROM folders in the unified library with system badges, emulator detection (RetroArch cores, Dolphin, PCSX2, DuckStation, PPSSPP, melonDS, Flatpak), libretro box art and BIOS checks.", "tools"],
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
    ["User profiles & parental controls", "users", "working", "Multiple profiles with per-profile favorites and preferences, child profiles with allowed games, age limits, daily play-time limits, play hours, and an admin PIN."],
    ["Playtime & achievements", "stats", "working", "Real session playtime tracked automatically when your game exits."],
    ["HowLongToBeat", "hltb", "working", "Main story, Main + Sides, and Completionist time-to-beat cached per game in Game Detail."],
    ["Achievements", "achievements", "working", "Steam Web API achievements with icons, rarity percentages, and local caching in Game Detail."],
    ["Screenshot gallery", "screenshots", "working", "Per-game local screenshot gallery (Steam, OmniPlay captures, game folders) with fullscreen lightbox."],
    ["Playtime tracking", "playtime", "working", "Local session history persisted per game."],
    ["Playtime statistics", "sessions", "working", "Stats page with total and per-game playtime, daily charts, streaks and a monthly recap."],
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

const _navLang = (navigator.language || "en").toLowerCase().slice(0, 2);
const DEFAULT_LANG = I18N[_navLang] ? _navLang : "en";

const SETTINGS_DEFAULTS = {
  language: DEFAULT_LANG,
  bigPicture: true,
  startFullscreen: true,
  confirmQuit: true,
  advancedDefault: false,
  theme: "green",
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
let runnerInventory = null;
const activeDownloads = new Map(); // id -> { id, title, store, status, percent, eta, speed, message }
const protonDbCache = new Map(); // appid -> { tier, total_reports }

let section = "recent"; // recent | installed | favorites | all | unplayed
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
function toast(message, isError = false) {
  const box = document.getElementById("toast");
  box.textContent = message;
  box.classList.toggle("error", !!isError);
  box.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, isError ? 13000 : 7000);
}

// Error toast with a "View log" action that opens the launch log viewer.
function toastLaunchFailure(message, gameId) {
  toast(message, true);
  if (!gameId) return;
  const box = document.getElementById("toast");
  const btn = document.createElement("button");
  btn.type = "button";
  btn.className = "toast-action";
  btn.id = "toast-view-log";
  btn.textContent = "View log";
  btn.addEventListener("click", () => {
    box.hidden = true;
    openLaunchLog(gameId);
  });
  box.appendChild(btn);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { box.hidden = true; }, 20000);
}

function escapeHtml(text) {
  return String(text ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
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
  return `${h}h ${t("played_suffix")}`;
}

function formatBytes(bytes) {
  if (!bytes || bytes <= 0) return "";
  const gb = bytes / (1024 * 1024 * 1024);
  if (gb >= 1) return `${gb.toFixed(1)} GB`;
  return `${Math.round(bytes / (1024 * 1024))} MB`;
}

function safeArtUrl(url) {
  if (!url || typeof url !== "string") return "";
  const u = url.trim();
  if (!/^(https?:|file:|asset:)/i.test(u)) return "";
  if (/[\u0000-\u001f\u007f"'()\\]/.test(u)) return "";
  return u;
}

function gameArt(game, kind = "card") {
  const raw = kind === "hero"
    ? (game.hero || game.banner || game.cover || "")
    : (game.banner || game.cover || game.hero || "");
  return safeArtUrl(raw);
}

function applyI18n() {
  const lang = settings.language || "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = lang === "ar" ? "rtl" : "ltr";
  document.querySelectorAll("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n;
    el.textContent = t(key);
  });
  const searchEl = document.getElementById("search");
  if (searchEl) searchEl.placeholder = t("search_ph");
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
  if (invoke && !autoArtTriggered && games.some((g) => !g.cover || !g.hero || !g.banner)) {
    autoArtTriggered = true;
    invoke("auto_fetch_artwork", { maxGames: 24 }).catch(() => {});
  }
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
  if (cont.length) rows.push({ id: "continue", title: t("row_continue"), items: cont });

  const favs = pool.filter((g) => favorites.has(g.id) || g.favorite);
  if (favs.length) rows.push({ id: "favorites", title: t("row_favorites"), items: favs });

  const notInstalled = pool.filter((g) => !g.installed);
  if (notInstalled.length) {
    rows.push({ id: "ready", title: t("row_ready"), items: notInstalled.slice(0, 20) });
  }

  const lightweight = pool.filter(
    (g) => g.install_size && g.install_size > 0 && g.install_size < 10 * 1024 * 1024 * 1024
  );
  if (lightweight.length >= 2) {
    rows.push({ id: "lightweight", title: t("row_lightweight"), items: lightweight.slice(0, 14) });
  }

  const allSorted = [...pool].sort((a, b) => a.title.localeCompare(b.title));
  if (allSorted.length && !cont.length) {
    rows.push({ id: "library", title: t("row_library"), items: allSorted });
  }

  // Stores quick-access row
  const storeCards = (storeStatuses.length ? storeStatuses : DEMO_STORES)
    .filter((s) => s.integration === "full" || s.games > 0)
    .map((s) => ({
      isStoreTile: true,
      id: `store-tile:${s.id}`,
      store: s.id,
      title: s.label,
      subtitle: `${s.games}`,
    }));
  if (storeCards.length && !searchText.trim()) {
    rows.push({ id: "stores", title: t("row_stores"), items: storeCards });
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
    ["recent", t("tab_home")],
    ["all", `${t("tab_all")} (${games.length})`],
    ["installed", `${t("tab_installed")} (${games.filter((g) => g.installed).length})`],
    ["favorites", t("tab_favorites")],
    ["unplayed", t("tab_unplayed")],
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
  const entries = [["all", `${t("all_stores")} (${games.length})`]];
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
    statePill.textContent = `${t("btn_downloading")} ${Math.round(dl.percent || 0)}%`;
  } else {
    statePill.hidden = false;
    statePill.textContent = item.installed ? t("state_installed") : t("state_not_installed");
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
    metaParts.join("  •  ") || (item.installed ? t("state_ready_play") : t("state_ready_install"));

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
    playBtn.textContent = t("btn_cancel_dl");
  } else {
    dlBar.hidden = true;
    playBtn.textContent = item.installed ? t("btn_play") : t("btn_install");
  }

  const isFav = favorites.has(item.id) || item.favorite;
  document.getElementById("hero-fav").textContent = isFav ? t("btn_favorited") : t("btn_fav");
  document.getElementById("hero-settings").textContent = t("btn_game_settings");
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
            <button type="button" class="play-button">${t("btn_open")}</button>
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
      ? `${item.dupStores.length} ${t("stores_word")}`
      : item.installed
        ? t("state_installed")
        : t("state_cloud");
  const stateClass = isDl ? "downloading" : item.installed ? "installed" : "";
  const meta = formatPlaytime(item.playtime_minutes) || (item.developer || "");
  const btnLabel = isDl ? t("btn_downloading") : item.installed ? t("btn_play") : t("btn_install");
  return `
    <article class="card ${focused ? "focused" : ""}" data-row="${rowIdx}" data-idx="${idx}" data-game-id="${escapeHtml(item.id || "")}" style="--card-tint:${tint}">
      <div class="card-art">
        ${
          art
            ? `<img src="${escapeHtml(art)}" alt="" loading="lazy">`
            : `<div class="card-fallback">${escapeHtml(item.title)}</div>`
        }
        <span class="store-badge icon-only" style="background:${tint}" title="${escapeHtml(STORE_LABELS[item.store] || item.store)}">${storeLogoSvg(item.store)}</span>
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

function renderSidebarRecent() {
  const box = document.getElementById("guide-recent-list");
  if (!box) return;
  const sorted = [...games]
    .filter((g) => g.installed || recent.includes(g.id) || g.last_played)
    .sort((a, b) => {
      const la = a.last_played || (recent.indexOf(a.id) >= 0 ? 1e12 - recent.indexOf(a.id) : 0);
      const lb = b.last_played || (recent.indexOf(b.id) >= 0 ? 1e12 - recent.indexOf(b.id) : 0);
      return lb - la;
    })
    .slice(0, 6);
  const items = sorted.length ? sorted : games.slice(0, 6);
  box.innerHTML = items
    .map((g) => {
      const art = gameArt(g, "card");
      const storeLabel = STORE_LABELS[g.store] || g.store;
      return `
        <button type="button" class="guide-recent-item" data-recent-id="${escapeHtml(g.id)}" title="${escapeHtml(g.title)}">
          ${art ? `<img class="guide-recent-thumb" src="${escapeHtml(art)}" alt="" loading="lazy">` : `<span class="guide-recent-thumb"></span>`}
          <span class="guide-recent-meta">
            <strong>${escapeHtml(g.title)}</strong>
            <small>${escapeHtml(storeLabel)}</small>
          </span>
        </button>`;
    })
    .join("");
  box.querySelectorAll(".guide-recent-item").forEach((btn) => {
    btn.addEventListener("click", () => {
      const id = btn.dataset.recentId;
      closeAllPanels();
      section = "all";
      filter = "all";
      searchText = "";
      const list = visibleGames();
      const idx = list.findIndex((g) => g.id === id);
      if (idx >= 0) focusIndex = idx;
      render();
    });
  });
}

function render() {
  renderSections();
  renderFilters();
  renderSidebarRecent();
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
      if (item.installed) toastLaunchFailure(`Could not launch ${item.title}: ${e}`, item.id);
      else toast(`Could not launch ${item.title}: ${e}`);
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

const PANEL_IDS = ["stores", "downloads-panel", "tools-panel", "cloud-panel", "free-panel", "settings", "updates", "advanced", "game-settings", "game-detail"];

const OVERLAY_IDS = ["profiles-overlay", "launch-log-modal", "shot-lightbox", "quit-dialog", "switcher-overlay", "firstrun", "quick-panel", "feature-panel"];

function openPanel() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el && !el.hidden) return el;
  }
  return null;
}

function activeModalOrPanel() {
  for (const id of OVERLAY_IDS) {
    const el = document.getElementById(id);
    if (el && !el.hidden) return el;
  }
  return openPanel();
}

function focusFirstControl(container) {
  if (!container) return;
  requestAnimationFrame(() => {
    const first = [...container.querySelectorAll("button, input, select, textarea, summary, [tabindex='0']")].find(
      (el) => !el.hidden && !el.disabled && el.offsetParent !== null
    );
    if (first) first.focus();
  });
}

function closeAllPanels() {
  for (const id of PANEL_IDS) {
    const el = document.getElementById(id);
    if (el) el.hidden = true;
  }
  document.getElementById("quick-panel").hidden = true;
  const lb = document.getElementById("shot-lightbox");
  if (lb) lb.hidden = true;
  const llm = document.getElementById("launch-log-modal");
  if (llm) llm.hidden = true;
  const sw = document.getElementById("switcher-overlay");
  if (sw) sw.hidden = true;
  document.getElementById("feature-panel").hidden = true;
  updateRailActive("guide-home");
}

function showOnlyPanel(panelId, railId) {
  closeAllPanels();
  const panel = document.getElementById(panelId);
  panel.hidden = false;
  if (railId) updateRailActive(railId);
  render();
  window.scrollTo({ top: 0, behavior: "instant" });
  focusFirstControl(panel);
}

function updateRailActive(activeId) {
  document.querySelectorAll("#guide button").forEach((b) => {
    b.classList.toggle("active", b.id === activeId);
  });
}

function back() {
  const profilesOverlay = document.getElementById("profiles-overlay");
  if (profilesOverlay && !profilesOverlay.hidden) {
    window.OmniPlayProfiles?.back();
    return;
  }
  const llm = document.getElementById("launch-log-modal");
  if (llm && !llm.hidden) {
    closeLaunchLog();
    return;
  }
  const lb = document.getElementById("shot-lightbox");
  if (lb && !lb.hidden) {
    closeShotLightbox();
    return;
  }
  const sw = document.getElementById("switcher-overlay");
  if (sw && !sw.hidden) {
    sw.hidden = true;
    return;
  }
  if (!document.getElementById("quit-dialog").hidden) {
    closeQuitDialog();
    return;
  }
  if (!document.getElementById("firstrun").hidden) {
    dismissFirstRun();
    return;
  }
  if (!document.getElementById("quick-panel").hidden) {
    document.getElementById("quick-panel").hidden = true;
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
            ? `${t("store_connected")} · ${s.username}`
            : t("store_connected")
          : s.state === "backend-missing"
            ? t("store_oneclick")
            : s.state === "ready"
              ? t("store_ready_signin")
              : s.state === "detect-only"
                ? t("store_local")
                : s.state === "manual"
                  ? "Manual"
                  : t("store_not_detected");

      let primaryBtn = "";
      if (s.action === "connect") {
        const label = s.state === "backend-missing" ? t("store_install_connect") : t("store_connect");
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="${s.state === "backend-missing" ? "install-backend" : "connect"}">${label}</button>`;
      } else if (s.action === "disconnect") {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="disconnect">${t("store_disconnect")}</button>`;
      } else if (s.action === "add-manual") {
        primaryBtn = `<button type="button" class="btn-primary store-primary" data-store="${s.id}" data-action="add-manual">${t("btn_add_game")}</button>`;
      } else {
        primaryBtn = `<button type="button" class="btn-ghost store-primary" data-store="${s.id}" data-action="rescan">${t("btn_rescan_short")}</button>`;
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
    runnerOptionsHtml(detectedProtons.map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`).join(""));

  // Load persisted Rust options + local upscale preferences
  let rustOpts = {
    proton: "", args: "", env: "", gamemode: false, mangohud: false,
    gamescope: false, gamescope_resolution: "", offline: false,
    perf_profile: null, fps_cap: null, upscaler: null,
    render_resolution: "", upscale_quality: null, custom_prefix: "",
  };
  if (invoke) {
    try {
      rustOpts = await invoke("get_game_options", { id: item.id });
    } catch { /* ignore */ }
  }
  const local = gameSettings[item.id] || {};
  pSel.value = rustOpts.proton || local.proton || "";
  document.getElementById("settings-options").value = rustOpts.args || local.options || "";
  document.getElementById("settings-env").value = rustOpts.env || "";
  document.getElementById("settings-prefix").value = rustOpts.custom_prefix || local.prefix || "";
  document.getElementById("settings-perf-profile").value = rustOpts.perf_profile || local.perfProfile || "";
  document.getElementById("settings-fps-cap").value = rustOpts.fps_cap ? String(rustOpts.fps_cap) : (local.fpsCap ? String(local.fpsCap) : "");
  document.getElementById("settings-gamemode").checked = !!rustOpts.gamemode;
  document.getElementById("settings-mangohud").checked = !!rustOpts.mangohud;
  document.getElementById("settings-gamescope").checked = !!rustOpts.gamescope;
  document.getElementById("settings-offline").checked = !!rustOpts.offline;
  document.getElementById("settings-upscaler").value = rustOpts.upscaler || local.upscaler || "none";
  document.getElementById("settings-quality").value = String(rustOpts.upscale_quality ?? local.quality ?? 2);
  document.getElementById("settings-render").value = rustOpts.render_resolution || local.render || "";
  refreshGameShaderCache(item.id);
  document.getElementById("settings-output").value = rustOpts.gamescope_resolution || local.output || "";
  document.getElementById("settings-optiscaler-ack").checked = !!local.optiscalerAck;
  updateOptiscalerWarning();

  // Per-game controller remapping profile
  const savedCtrl = rustOpts.controller_profile || local.controllerProfile || null;
  perGameCtrlState.gameId = item.id;
  perGameCtrlState.profile = savedCtrl
    ? normalizeControllerProfile(savedCtrl, item.id)
    : globalDefaultControllerProfile
      ? normalizeControllerProfile({ ...globalDefaultControllerProfile, game_id: item.id }, item.id)
      : createDefaultControllerProfile(item.id);
  const ctrlModeSel = document.getElementById("settings-ctrl-mode");
  if (ctrlModeSel) {
    ctrlModeSel.value = savedCtrl ? "custom" : "inherit";
  }
  renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
    onChange: updatePerGameCtrlSummary,
    gameId: item.id,
  });
  updatePerGameCtrlSummary();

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
  document.body.classList.toggle("big-picture", !!settings.bigPicture);
  document.body.classList.toggle("no-backdrop", !settings.backdrop);
  document.body.classList.toggle("no-anim", !settings.animations);
  document.getElementById("clock").hidden = !settings.showClock;
  applyI18n();
  if (typeof syncBigPictureButton === "function") syncBigPictureButton();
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

function readSteamCloseDelay() {
  const raw = document.getElementById("set-steam-bg-close-delay")?.dataset.seconds;
  if (raw === undefined || raw === "") return 30;
  const value = Number(raw);
  return Number.isFinite(value) ? Math.min(3600, Math.max(0, Math.round(value))) : 30;
}

function showSteamCloseDelay(seconds) {
  const el = document.getElementById("set-steam-bg-close-delay");
  if (!el) return;
  el.dataset.seconds = String(seconds);
  el.textContent = "Delay before closing Steam: " + seconds + " seconds";
}

document.getElementById("set-steam-bg-close-delay")?.addEventListener("click", async () => {
  const choices = [5, 15, 30, 60, 120, 300];
  const current = readSteamCloseDelay();
  showSteamCloseDelay(choices.find((v) => v > current) ?? choices[0]);
  await syncRustConfig();
});

function readSteamBgForm() {
  const pathVal = document.getElementById("set-steamcmd-path")?.value.trim() || "";
  const userVal = document.getElementById("set-steamcmd-user")?.value.trim() || "";
  return {
    enabled: !!document.getElementById("set-steam-bg-enabled")?.checked,
    start_on_launch: !!document.getElementById("set-steam-bg-startup")?.checked,
    shutdown_after_session: !!document.getElementById("set-steam-bg-shutdown")?.checked,
    close_after_game: !!document.getElementById("set-steam-bg-close-game")?.checked,
    close_after_game_delay_secs: readSteamCloseDelay(),
    use_steamcmd: !!document.getElementById("set-steamcmd-enabled")?.checked,
    steamcmd_path: pathVal || null,
    steamcmd_username: userVal || null,
  };
}

function applySteamStatusUi(st) {
  const badge = document.getElementById("set-steam-badge");
  const msgEl = document.getElementById("set-steam-status");
  const startBtn = document.getElementById("set-steam-start");
  const stopBtn = document.getElementById("set-steam-stop");
  const cmdEl = document.getElementById("set-steamcmd-status");
  const cmdToggle = document.getElementById("set-steamcmd-enabled");
  const cmdLogin = document.getElementById("set-steamcmd-login");
  if (!badge || !msgEl) return;

  const labels = {
    not_installed: ["Not installed", ""],
    stopped: ["Stopped", ""],
    starting: ["Starting…", "ready"],
    running_hidden: ["Running hidden", "ok"],
    running: ["Running", "ok"],
    stopping: ["Stopping…", "ready"],
  };
  const [label, cls] = labels[st?.state] || ["Unknown", ""];
  badge.textContent = label;
  badge.className = "store-pill" + (cls ? " " + cls : "");
  msgEl.textContent = st?.message || "";
  if (startBtn) {
    startBtn.disabled = !st?.installed || st.state === "running_hidden" || st.state === "running" || st.state === "starting";
  }
  if (stopBtn) {
    stopBtn.disabled = !st?.installed || (st.state !== "running_hidden" && st.state !== "running");
  }
  if (cmdEl) {
    cmdEl.textContent = st?.steamcmd_available
      ? `Detected: ${st.steamcmd_path}`
      : "Not detected. Install SteamCMD (or set a custom path below) to enable CLI downloads.";
  }
  if (cmdToggle && !st?.steamcmd_available && !document.getElementById("set-steamcmd-path")?.value.trim()) {
    cmdToggle.title = "Install SteamCMD or set a custom path to use CLI downloads.";
  }
  if (cmdLogin) {
    cmdLogin.disabled = !st?.steamcmd_available;
  }
}

async function refreshSteamStatus() {
  if (!invoke) {
    applySteamStatusUi({
      state: "stopped",
      installed: true,
      steamcmd_available: false,
      message: "Demo mode: Invisible Steam manages the local Steam client in the installed app.",
    });
    return;
  }
  try {
    const st = await invoke("steam_status");
    applySteamStatusUi(st);
  } catch (e) {
    const msgEl = document.getElementById("set-steam-status");
    if (msgEl) msgEl.textContent = String(e);
  }
}

async function syncRustConfig() {
  if (!invoke || !rustConfig) return;
  rustConfig.install_dir = settings.downloadDir || null;
  rustConfig.default_proton = settings.protonDefault || null;
  rustConfig.extra_folders = [...settings.scanFolders];
  rustConfig.steam_background = readSteamBgForm();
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
      const sb = rustConfig.steam_background || {};
      const elEnabled = document.getElementById("set-steam-bg-enabled");
      const elStartup = document.getElementById("set-steam-bg-startup");
      const elShutdown = document.getElementById("set-steam-bg-shutdown");
      const elCmdEnabled = document.getElementById("set-steamcmd-enabled");
      const elCmdPath = document.getElementById("set-steamcmd-path");
      const elCmdUser = document.getElementById("set-steamcmd-user");
      if (elEnabled) elEnabled.checked = sb.enabled !== false;
      if (elStartup) elStartup.checked = !!sb.start_on_launch;
      if (elShutdown) elShutdown.checked = !!sb.shutdown_after_session;
      const elCloseGame = document.getElementById("set-steam-bg-close-game");
      const elCloseDelay = document.getElementById("set-steam-bg-close-delay");
      if (elCloseGame) elCloseGame.checked = sb.close_after_game !== false;
      if (elCloseDelay) {
        showSteamCloseDelay(Number.isFinite(sb.close_after_game_delay_secs) ? sb.close_after_game_delay_secs : 30);
      }
      if (elCmdEnabled) elCmdEnabled.checked = !!sb.use_steamcmd;
      if (elCmdPath) elCmdPath.value = sb.steamcmd_path || "";
      if (elCmdUser) elCmdUser.value = sb.steamcmd_username || "";
      if (rustConfig.default_controller_profile) {
        globalDefaultControllerProfile = normalizeControllerProfile(
          rustConfig.default_controller_profile,
          "default"
        );
        globalCtrlState.profile = normalizeControllerProfile(
          rustConfig.default_controller_profile,
          "default"
        );
      }
    } catch { /* demo */ }
    try {
      const presets = await invoke("controller_presets");
      if (Array.isArray(presets) && presets.length) controllerPresets = presets;
    } catch { /* keep fallback presets */ }
    try {
      const defProf = await invoke("get_default_controller_profile");
      globalDefaultControllerProfile = defProf
        ? normalizeControllerProfile(defProf, "default")
        : null;
      globalCtrlState.profile = globalDefaultControllerProfile
        ? normalizeControllerProfile(globalDefaultControllerProfile, "default")
        : createDefaultControllerProfile("default");
    } catch { /* demo */ }
    await refreshSteamStatus();
    try {
      detectedProtons = await invoke("proton_builds");
      const sel = document.getElementById("set-proton-default");
      sel.innerHTML =
        `<option value="">Automatic (GE-Proton preferred)</option>` +
        runnerOptionsHtml(detectedProtons
          .map((b) => `<option value="${escapeHtml(b.name)}">${escapeHtml(b.name)}</option>`)
          .join(""));
      sel.value = settings.protonDefault || "";
      refreshRunnerManager();
      document.getElementById("set-proton-status").textContent = detectedProtons.length
        ? `${detectedProtons.length} Proton build${detectedProtons.length === 1 ? "" : "s"} detected.`
        : "No Proton builds detected yet. Click Install latest GE-Proton below.";
    } catch { /* demo */ }
  }
  renderGlobalControllerEditor();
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
  msg.textContent = downloadsInProgress() ? t("quit_msg_dl") : t("quit_msg_saved");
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
  const installBtn = document.getElementById("update-install");
  const setInstallBtn = document.getElementById("set-update-install");
  if (!invoke) {
    if (announce) toast("Demo mode: updates run in the installed app.");
    return;
  }
  try {
    const version = await invoke("app_version");
    document.getElementById("update-current").textContent = `Current version: v${version}`;
    const decision = await invoke("check_update", { channel: updateChannel.value });
    const kind = decision.status || decision.kind;
    if (kind === "update_available" || kind === "update-available") {
      const text = `OmniPlay v${decision.version} is available!`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = false;
      if (setInstallBtn) setInstallBtn.hidden = false;
      showUpdateBanner(text);
      if (announce) toast(text);
    } else if (kind === "up_to_date" || kind === "up-to-date") {
      const text = `OmniPlay v${version} is up to date.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = true;
      if (setInstallBtn) setInstallBtn.hidden = true;
      if (announce) toast(text);
    } else {
      const text = `New release v${decision.version || ""} available on GitHub Releases.`;
      statusEl.textContent = text;
      setStatus.textContent = text;
      installBtn.hidden = true;
      if (setInstallBtn) setInstallBtn.hidden = true;
      if (announce) toast(text);
    }
  } catch (e) {
    if (announce) toast(`Update check failed: ${e}`, true);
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
  const panel = activeModalOrPanel();
  if (!panel) return [];
  return [...panel.querySelectorAll("button, input, select, textarea, summary, [tabindex='0']")].filter(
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

let currentDetailGame = null;
let autoArtTriggered = false;

async function openGameDetail(item = focusedItem()) {
  if (!item || item.isStoreTile) return;
  currentDetailGame = item;
  showOnlyPanel("game-detail", null);

  const heroArt = gameArt(item, "hero");
  const coverArt = safeArtUrl(item.cover || item.banner || item.hero || "");
  const backdrop = document.getElementById("gd-backdrop");
  backdrop.style.backgroundImage = heroArt
    ? `url("${heroArt.replace(/"/g, '\\"')}")`
    : `linear-gradient(135deg, ${STORE_COLORS[item.store] || "#107c10"}, #15181c)`;

  const poster = document.getElementById("gd-poster");
  const fallback = document.getElementById("gd-poster-fallback");
  if (coverArt) {
    poster.src = coverArt;
    poster.hidden = false;
    fallback.hidden = true;
  } else {
    poster.hidden = true;
    fallback.textContent = item.title;
    fallback.hidden = false;
  }

  const storeChip = document.getElementById("gd-store");
  const storeName = STORE_LABELS[item.store] || item.store;
  storeChip.innerHTML = `${storeLogoSvg(item.store)}${escapeHtml(storeName)}`;
  storeChip.style.background = STORE_COLORS[item.store] || "var(--accent)";

  document.getElementById("gd-state").textContent = item.installed
    ? t("state_installed")
    : t("state_not_installed");
  document.getElementById("gd-title").textContent = item.title;
  document.getElementById("gd-dev").textContent =
    item.developer || (item.installed ? t("state_ready_play") : t("state_ready_install"));

  const noteEl = document.getElementById("gd-note");
  if (item.note) {
    noteEl.textContent = item.note;
    noteEl.hidden = false;
  } else {
    noteEl.hidden = true;
  }

  const dl = activeDownloads.get(item.id);
  const dlBar = document.getElementById("gd-dl-bar");
  const playBtn = document.getElementById("gd-play");
  if (dl && dl.status === "downloading") {
    dlBar.hidden = false;
    const pct = Math.min(100, Math.max(0, dl.percent || 0));
    document.getElementById("gd-dl-fill").style.width = `${pct}%`;
    document.getElementById("gd-dl-text").textContent = `${pct.toFixed(1)}%${dl.speed ? ` • ${dl.speed}` : ""}`;
    playBtn.textContent = t("btn_cancel_dl");
  } else {
    dlBar.hidden = true;
    playBtn.textContent = item.installed ? t("btn_play") : t("btn_install");
  }

  const isFav = favorites.has(item.id) || item.favorite;
  document.getElementById("gd-fav").textContent = isFav ? t("btn_favorited") : t("btn_fav");
  document.getElementById("gd-uninstall").hidden = !(
    item.installed && ["steam", "epic", "gog", "amazon", "manual"].includes(item.store)
  );

  const pt = formatPlaytime(item.playtime_minutes);
  const launches = localPlay[item.id] || 0;
  document.getElementById("gd-stat-playtime").textContent =
    pt || (launches ? `${launches}×` : "0m");
  document.getElementById("gd-stat-size").textContent =
    formatBytes(item.install_size) || (item.installed ? "—" : t("state_cloud"));
  const storesList = item.dupStores && item.dupStores.length > 1
    ? item.dupStores.map((s) => STORE_LABELS[s] || s).join(", ")
    : storeName;
  document.getElementById("gd-stat-store").textContent = storesList;
  document.getElementById("gd-stat-path").textContent =
    item.install_dir || (item.installed ? storeName : t("state_not_installed"));

  document.getElementById("gd-description").textContent =
    item.description || item.note || t("gd_no_desc");

  loadGameHltb(item, false);
  loadGameAchievements(item, false);
  loadGameScreenshots(item);

  const pdbEl = document.getElementById("gd-protondb");
  if (item.store === "steam" && item.store_id && invoke) {
    if (protonDbCache.has(item.store_id)) {
      const r = protonDbCache.get(item.store_id);
      pdbEl.textContent = `ProtonDB: ${r.tier.toUpperCase()}`;
      pdbEl.hidden = false;
    } else {
      pdbEl.hidden = true;
      try {
        const rating = await invoke("fetch_protondb", { appid: Number(item.store_id) });
        protonDbCache.set(item.store_id, rating);
        if (currentDetailGame?.id === item.id) {
          pdbEl.textContent = `ProtonDB: ${rating.tier.toUpperCase()}`;
          pdbEl.hidden = false;
        }
      } catch { /* ignore */ }
    }
  } else {
    pdbEl.hidden = true;
  }
}

document.getElementById("hero-play").addEventListener("click", playFocused);
document.getElementById("hero-details").addEventListener("click", () => openGameDetail(focusedItem()));
document.getElementById("hero-fav").addEventListener("click", toggleFavorite);
document.getElementById("hero-settings").addEventListener("click", openGameSettings);

document.getElementById("gd-back").addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("gd-play").addEventListener("click", () => {
  if (currentDetailGame) playFocused();
});
document.getElementById("gd-fav").addEventListener("click", () => {
  toggleFavorite();
  if (currentDetailGame) openGameDetail(currentDetailGame);
});
document.getElementById("gd-options").addEventListener("click", () => openGameSettings());
document.getElementById("gd-uninstall").addEventListener("click", async () => {
  if (!currentDetailGame || !invoke) return;
  try {
    toast(await invoke("uninstall_game", { id: currentDetailGame.id }));
    closeAllPanels();
    await loadLibrary(true);
  } catch (e) {
    toast(`Uninstall failed: ${e}`, true);
  }
});

// ---- Game Detail Insights: HLTB, Achievements & Screenshots ---------

const hltbCache = new Map();
const achievementsCache = new Map();
let currentDetailShots = [];
let lightboxIndex = 0;

function formatHltbSeconds(secs) {
  if (!secs || secs <= 0) return "—";
  if (secs < 3600) return `${Math.max(1, Math.round(secs / 60))}m`;
  const halfHours = Math.max(2, Math.round(secs / 1800));
  return halfHours % 2 === 0 ? `${halfHours / 2}h` : `${Math.floor(halfHours / 2)}.5h`;
}

function hltbSearchUrl(title) {
  return `https://howlongtobeat.com/?q=${encodeURIComponent(title || "")}`;
}

function renderHltbEntry(item, entry, unavailableMsg = "") {
  const status = document.getElementById("gd-hltb-status");
  const mainEl = document.getElementById("gd-hltb-main");
  const plusEl = document.getElementById("gd-hltb-plus");
  const compEl = document.getElementById("gd-hltb-complete");
  const linkBtn = document.getElementById("gd-hltb-link");
  if (!mainEl || !plusEl || !compEl) return;

  if (entry && (entry.main_seconds || entry.plus_seconds || entry.complete_seconds)) {
    mainEl.textContent = formatHltbSeconds(entry.main_seconds);
    plusEl.textContent = formatHltbSeconds(entry.plus_seconds);
    compEl.textContent = formatHltbSeconds(entry.complete_seconds);
    if (linkBtn) linkBtn.dataset.url = entry.url || hltbSearchUrl(item.title);
    if (status) status.hidden = true;
  } else {
    mainEl.textContent = "—";
    plusEl.textContent = "—";
    compEl.textContent = "—";
    if (linkBtn) linkBtn.dataset.url = hltbSearchUrl(item.title);
    if (status) {
      status.textContent = unavailableMsg || "No HowLongToBeat times available right now (offline or unmatched).";
      status.hidden = false;
    }
  }
}

async function loadGameHltb(item, forceRefresh = false) {
  const status = document.getElementById("gd-hltb-status");
  const linkBtn = document.getElementById("gd-hltb-link");
  if (linkBtn) linkBtn.dataset.url = hltbSearchUrl(item.title);

  if (!invoke) {
    renderHltbEntry(item, null, "HowLongToBeat times load in the desktop app.");
    return;
  }
  if (!forceRefresh && hltbCache.has(item.id)) {
    renderHltbEntry(item, hltbCache.get(item.id));
    return;
  }
  if (status) {
    status.textContent = "Checking HowLongToBeat…";
    status.hidden = false;
  }
  document.getElementById("gd-hltb-main").textContent = "…";
  document.getElementById("gd-hltb-plus").textContent = "…";
  document.getElementById("gd-hltb-complete").textContent = "…";
  try {
    const entry = await invoke("fetch_game_hltb", {
      title: item.title,
      forceRefresh,
    });
    hltbCache.set(item.id, entry || null);
    if (currentDetailGame?.id === item.id) {
      renderHltbEntry(item, entry || null);
    }
  } catch {
    if (currentDetailGame?.id === item.id) {
      renderHltbEntry(item, null);
    }
  }
}

function renderAchievementsSummary(summary) {
  const pill = document.getElementById("gd-ach-pill");
  const progWrap = document.getElementById("gd-ach-progress-wrap");
  const progFill = document.getElementById("gd-ach-progress-fill");
  const status = document.getElementById("gd-ach-status");
  const list = document.getElementById("gd-ach-list");
  if (!list) return;

  if (!summary || !summary.total) {
    if (pill) pill.hidden = true;
    if (progWrap) progWrap.hidden = true;
    list.innerHTML = "";
    if (status) {
      status.textContent = summary?.message || "No achievements available for this title.";
      status.hidden = false;
    }
    return;
  }

  if (pill) {
    pill.textContent = `${summary.unlocked} / ${summary.total} · ${summary.percent}%`;
    pill.hidden = false;
  }
  if (progWrap && progFill) {
    progFill.style.width = `${Math.min(100, Math.max(0, summary.percent || 0))}%`;
    progWrap.hidden = false;
  }
  if (status) status.hidden = true;

  list.innerHTML = summary.achievements
    .slice(0, 60)
    .map((a) => {
      const iconUrl = safeArtUrl(a.unlocked ? (a.icon || a.icon_gray || "") : (a.icon_gray || a.icon || ""));
      const iconHtml = iconUrl
        ? `<img class="gd-ach-icon" src="${escapeHtml(iconUrl)}" alt="" loading="lazy">`
        : `<div class="gd-ach-icon-fallback" aria-hidden="true">${a.unlocked ? "🏆" : "🔒"}</div>`;
      const parts = [];
      parts.push(a.unlocked ? "Unlocked" : "Locked");
      if (a.unlocked && a.unlock_time) {
        try {
          parts.push(new Date(a.unlock_time * 1000).toLocaleDateString());
        } catch { /* ignore */ }
      }
      if (typeof a.global_percent === "number") {
        parts.push(`${a.global_percent.toFixed(1)}% of players`);
      }
      return `<div class="gd-ach-item ${a.unlocked ? "unlocked" : "locked"}">
        ${iconHtml}
        <div class="gd-ach-meta">
          <strong>${escapeHtml(a.name)}</strong>
          ${a.description ? `<p>${escapeHtml(a.description)}</p>` : ""}
          <span class="gd-ach-sub">${escapeHtml(parts.join(" · "))}</span>
        </div>
      </div>`;
    })
    .join("");
}

async function loadGameAchievements(item, forceRefresh = false) {
  const pill = document.getElementById("gd-ach-pill");
  const progWrap = document.getElementById("gd-ach-progress-wrap");
  const status = document.getElementById("gd-ach-status");
  const list = document.getElementById("gd-ach-list");
  if (!list) return;

  if (!invoke) {
    renderAchievementsSummary({ total: 0, message: "Achievements load in the desktop app." });
    return;
  }
  if (!forceRefresh && achievementsCache.has(item.id)) {
    renderAchievementsSummary(achievementsCache.get(item.id));
    return;
  }
  if (pill) pill.hidden = true;
  if (progWrap) progWrap.hidden = true;
  list.innerHTML = "";
  if (status) {
    status.textContent = "Loading achievements…";
    status.hidden = false;
  }
  try {
    const summary = await invoke("fetch_game_achievements", {
      id: item.id,
      forceRefresh,
    });
    achievementsCache.set(item.id, summary);
    if (currentDetailGame?.id === item.id) {
      renderAchievementsSummary(summary);
    }
  } catch (e) {
    if (currentDetailGame?.id === item.id) {
      renderAchievementsSummary({ total: 0, message: String(e) });
    }
  }
}

function renderScreenshotsGrid(shots) {
  currentDetailShots = Array.isArray(shots) ? shots : [];
  const countEl = document.getElementById("gd-shots-count");
  const status = document.getElementById("gd-shots-status");
  const grid = document.getElementById("gd-shots-grid");
  if (!grid) return;

  if (!currentDetailShots.length) {
    if (countEl) countEl.hidden = true;
    grid.innerHTML = "";
    if (status) {
      status.textContent = "No local screenshots found yet. Capture in Steam or import one.";
      status.hidden = false;
    }
    return;
  }

  if (countEl) {
    countEl.textContent = String(currentDetailShots.length);
    countEl.hidden = false;
  }
  if (status) status.hidden = true;

  grid.innerHTML = currentDetailShots
    .map((s, idx) => {
      const url = safeArtUrl(s.url);
      if (!url) return "";
      return `<button type="button" class="gd-shot-btn" data-shot-idx="${idx}" aria-label="${escapeHtml(s.filename)}">
        <img src="${escapeHtml(url)}" alt="${escapeHtml(s.filename)}" loading="lazy">
        <span class="gd-shot-tag">${escapeHtml(s.source)}</span>
      </button>`;
    })
    .join("");

  grid.querySelectorAll(".gd-shot-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      openShotLightbox(Number(btn.dataset.shotIdx || 0));
    });
  });
}

async function loadGameScreenshots(item) {
  const status = document.getElementById("gd-shots-status");
  const grid = document.getElementById("gd-shots-grid");
  if (!grid) return;

  if (!invoke) {
    renderScreenshotsGrid([]);
    if (status) {
      status.textContent = "Local screenshots load in the desktop app.";
      status.hidden = false;
    }
    return;
  }
  grid.innerHTML = "";
  if (status) {
    status.textContent = "Scanning local screenshots…";
    status.hidden = false;
  }
  try {
    const shots = await invoke("list_game_screenshots", { id: item.id });
    if (currentDetailGame?.id === item.id) {
      renderScreenshotsGrid(shots);
    }
  } catch {
    if (currentDetailGame?.id === item.id) {
      renderScreenshotsGrid([]);
    }
  }
}

function syncShotLightbox() {
  if (!currentDetailShots.length) return;
  lightboxIndex = ((lightboxIndex % currentDetailShots.length) + currentDetailShots.length) % currentDetailShots.length;
  const shot = currentDetailShots[lightboxIndex];
  const img = document.getElementById("shot-lb-img");
  const cap = document.getElementById("shot-lb-caption");
  const cnt = document.getElementById("shot-lb-counter");
  const url = safeArtUrl(shot.url);
  if (img && url) {
    img.src = url;
    img.alt = shot.filename;
  }
  if (cap) {
    const dateStr = shot.modified_unix ? ` · ${new Date(shot.modified_unix * 1000).toLocaleDateString()}` : "";
    cap.textContent = `${shot.filename} (${shot.source})${dateStr}`;
  }
  if (cnt) {
    cnt.textContent = `${lightboxIndex + 1} / ${currentDetailShots.length}`;
  }
}

function openShotLightbox(index) {
  if (!currentDetailShots.length) return;
  lightboxIndex = index;
  const lb = document.getElementById("shot-lightbox");
  if (!lb) return;
  lb.hidden = false;
  syncShotLightbox();
  focusFirstControl(lb);
}

function moveShotLightbox(delta) {
  if (!currentDetailShots.length) return;
  lightboxIndex += delta;
  syncShotLightbox();
}

function closeShotLightbox() {
  const lb = document.getElementById("shot-lightbox");
  if (lb) lb.hidden = true;
}

document.getElementById("gd-hltb-refresh")?.addEventListener("click", () => {
  if (currentDetailGame) loadGameHltb(currentDetailGame, true);
});
document.getElementById("gd-hltb-link")?.addEventListener("click", async (e) => {
  const url = e.currentTarget?.dataset?.url;
  if (!url || !invoke) return;
  try {
    toast(await invoke("open_external_url", { url }));
  } catch (err) {
    toast(String(err), true);
  }
});
document.getElementById("gd-ach-refresh")?.addEventListener("click", () => {
  if (currentDetailGame) loadGameAchievements(currentDetailGame, true);
});
document.getElementById("gd-shots-import")?.addEventListener("click", async () => {
  if (!currentDetailGame || !invoke) return;
  try {
    const picked = await invoke("pick_image");
    if (!picked) return;
    await invoke("import_game_screenshot", { id: currentDetailGame.id, path: picked });
    toast("Screenshot imported!");
    await loadGameScreenshots(currentDetailGame);
  } catch (err) {
    toast(`Import failed: ${err}`, true);
  }
});
document.getElementById("shot-lb-prev")?.addEventListener("click", () => moveShotLightbox(-1));
document.getElementById("shot-lb-next")?.addEventListener("click", () => moveShotLightbox(1));
document.getElementById("shot-lb-close")?.addEventListener("click", closeShotLightbox);


const fetchArtBtn = document.getElementById("set-fetch-art");
if (fetchArtBtn) {
  fetchArtBtn.addEventListener("click", async () => {
    if (!invoke) {
      toast("Demo mode: automatic HD covers fetch in the installed app.");
      return;
    }
    fetchArtBtn.disabled = true;
    toast("Fetching missing HD covers in background…");
    try {
      toast(await invoke("auto_fetch_artwork", { maxGames: 60 }));
    } catch (e) {
      toast(String(e), true);
    } finally {
      fetchArtBtn.disabled = false;
    }
  });
}

document.getElementById("guide-home").addEventListener("click", () => {
  closeAllPanels();
  section = "recent";
  updateRailActive("guide-home");
  render();
});
const guideLibBtn = document.getElementById("guide-library");
if (guideLibBtn) {
  guideLibBtn.addEventListener("click", () => {
    closeAllPanels();
    section = "all";
    focusIndex = 0;
    updateRailActive("guide-library");
    render();
  });
}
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
  const fpsRaw = Number(document.getElementById("settings-fps-cap").value);
  const perfProfile = document.getElementById("settings-perf-profile").value || null;
  const qualityNum = Number(document.getElementById("settings-quality").value);
  const renderRes = document.getElementById("settings-render").value.trim();
  const customPrefix = document.getElementById("settings-prefix").value.trim();
  const options = {
    proton: document.getElementById("settings-proton").value || null,
    args: document.getElementById("settings-options").value.trim(),
    env: document.getElementById("settings-env").value,
    gamemode: document.getElementById("settings-gamemode").checked,
    mangohud: document.getElementById("settings-mangohud").checked,
    gamescope: document.getElementById("settings-gamescope").checked || upscaler === "gamescope-fsr",
    gamescope_resolution: document.getElementById("settings-output").value.trim(),
    offline: document.getElementById("settings-offline").checked,
    perf_profile: perfProfile,
    fps_cap: Number.isFinite(fpsRaw) && fpsRaw > 0 ? fpsRaw : null,
    upscaler: upscaler === "none" ? null : upscaler,
    render_resolution: renderRes,
    upscale_quality: Number.isFinite(qualityNum) ? qualityNum : null,
    custom_prefix: customPrefix,
    controller_profile:
      document.getElementById("settings-ctrl-mode")?.value === "custom"
        ? normalizeControllerProfile(perGameCtrlState.profile, currentSettingsGame.id)
        : null,
  };
  gameSettings[currentSettingsGame.id] = {
    proton: options.proton || "",
    options: options.args,
    prefix: customPrefix,
    perfProfile: perfProfile || "",
    fpsCap: options.fps_cap || "",
    upscaler,
    quality: qualityNum,
    render: renderRes,
    output: options.gamescope_resolution,
    optiscalerAck: ack,
    controllerProfile: options.controller_profile,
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
    document.querySelectorAll(".settings-page").forEach((p) => { p.hidden = p.dataset.page !== cat || p.dataset.unsupported === "1"; });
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

bindSetting("set-language", "language", undefined, () => {
  render();
  updateGamingPill(gamingModeActive);
  if (!document.getElementById("stores").hidden) renderStores();
});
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

// Invisible Steam & SteamCMD settings bindings
for (const id of [
  "set-steam-bg-enabled",
  "set-steam-bg-startup",
  "set-steam-bg-shutdown",
  "set-steam-bg-close-game",
  "set-steamcmd-enabled",
]) {
  document.getElementById(id)?.addEventListener("change", async () => {
    await syncRustConfig();
    await refreshSteamStatus();
  });
}

document.getElementById("set-steamcmd-save")?.addEventListener("click", async () => {
  await syncRustConfig();
  await refreshSteamStatus();
  toast("Steam settings saved.");
});

document.getElementById("set-steamcmd-user")?.addEventListener("change", async () => {
  await syncRustConfig();
});

document.getElementById("set-steamcmd-browse")?.addEventListener("click", async () => {
  if (!invoke) {
    toast("File picker works in the installed app.");
    return;
  }
  try {
    const picked = await invoke("pick_executable");
    if (picked?.path) {
      document.getElementById("set-steamcmd-path").value = picked.path;
      await syncRustConfig();
      await refreshSteamStatus();
      toast("SteamCMD path saved.");
    }
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-steam-start")?.addEventListener("click", async () => {
  if (!invoke) {
    toast("Invisible Steam works in the installed app.");
    return;
  }
  toast("Starting Steam silently in the background…");
  try {
    const st = await invoke("steam_start_hidden");
    applySteamStatusUi(st);
    toast("Steam is running in the background.");
  } catch (e) {
    toast(String(e));
    await refreshSteamStatus();
  }
});

document.getElementById("set-steam-stop")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    const st = await invoke("steam_shutdown");
    applySteamStatusUi(st);
    toast("Steam shut down.");
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("set-steam-refresh")?.addEventListener("click", async () => {
  await refreshSteamStatus();
});

document.getElementById("set-steamcmd-login")?.addEventListener("click", async () => {
  await syncRustConfig();
  if (!invoke) {
    toast("SteamCMD login terminal works in the installed app.");
    return;
  }
  try {
    const msg = await invoke("steamcmd_open_login");
    toast(msg);
  } catch (e) {
    toast(String(e));
  }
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
async function runInstallUpdate() {
  if (!invoke) return;
  const bar1 = document.getElementById("update-progress");
  const bar2 = document.getElementById("set-update-progress");
  if (bar1) bar1.hidden = false;
  if (bar2) bar2.hidden = false;
  try {
    toast("Downloading & installing update…");
    await invoke("install_update", { channel: updateChannel.value });
  } catch (e) {
    toast(`Update install failed: ${e}`, true);
  }
}

document.getElementById("update-install").addEventListener("click", runInstallUpdate);
const setUpdateInstallBtn = document.getElementById("set-update-install");
if (setUpdateInstallBtn) setUpdateInstallBtn.addEventListener("click", runInstallUpdate);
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

  listen("steam-status", (event) => {
    if (event.payload) applySteamStatusUi(event.payload);
  });

  listen("artwork-updated", (event) => {
    const { id, cover, banner, hero } = event.payload || {};
    const g = games.find((x) => x.id === id);
    if (!g) return;
    if (cover) g.cover = cover;
    if (banner) g.banner = banner;
    if (hero) g.hero = hero;
    if (!openPanel()) render();
    else if (currentDetailGame?.id === id && !document.getElementById("game-detail").hidden) {
      openGameDetail(g);
    }
  });

  listen("update-progress", (event) => {
    const { downloaded, total, finished } = event.payload || {};
    for (const id of ["update-progress", "set-update-progress"]) {
      const bar = document.getElementById(id);
      if (!bar) continue;
      bar.hidden = false;
      if (finished) bar.value = 100;
      else if (total) bar.value = Math.round((downloaded * 100) / total);
    }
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
  const llm = document.getElementById("launch-log-modal");
  if (llm && !llm.hidden) {
    handleLaunchLogKey(e);
    return;
  }
  const lb = document.getElementById("shot-lightbox");
  if (lb && !lb.hidden) {
    if (e.key === "ArrowRight") { e.preventDefault(); moveShotLightbox(1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); moveShotLightbox(-1); }
    return;
  }
  const sw = document.getElementById("switcher-overlay");
  if (sw && !sw.hidden) {
    if (e.key === "ArrowRight") { e.preventDefault(); moveSwitcher(1); }
    else if (e.key === "ArrowLeft") { e.preventDefault(); moveSwitcher(-1); }
    else if (e.key === "Enter" || e.key === " ") { e.preventDefault(); activateSwitcherCard(); }
    else if (e.key === "x" || e.key === "X") { e.preventDefault(); closeRunningFromSwitcher(); }
    else if (e.key === "Tab") { e.preventDefault(); sw.hidden = true; }
    return;
  }
  if (activeModalOrPanel()) {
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
  else if (e.key === "i" || e.key === "I") { playUiSound("select"); openGameDetail(); }
  else if (e.key === "s" || e.key === "S") { playUiSound("select"); openGameSettings(); }
  else if (e.key === "g" || e.key === "G") { playUiSound("select"); openQuickPanel(); }
  else if (e.key === "Tab") { e.preventDefault(); playUiSound("select"); openAppSwitcher(); }
  else if (e.key === "F10") { e.preventDefault(); toggleBigPicture(); }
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
  refreshControllerEditorLabels();
}

// ---- Per-Game & Global Controller Remapping -------------------------

const CONTROLLER_BUTTONS = [
  ["a", "A"],
  ["b", "B"],
  ["x", "X"],
  ["y", "Y"],
  ["lb", "LB"],
  ["rb", "RB"],
  ["lt", "LT"],
  ["rt", "RT"],
  ["back1", "Back 1 (L4)"],
  ["back2", "Back 2 (R4)"],
  ["dpad-up", "D-Pad Up"],
  ["dpad-down", "D-Pad Down"],
  ["dpad-left", "D-Pad Left"],
  ["dpad-right", "D-Pad Right"],
  ["start", "Start / Menu"],
  ["select", "Select / View"],
  ["left-stick-click", "Left Stick (L3)"],
  ["right-stick-click", "Right Stick (R3)"],
];

let controllerPresets = [
  { id: "default", name: "Default (Standard)", description: "Standard layout with no button remaps." },
  { id: "nintendo", name: "Nintendo Swap (A/B & X/Y)", description: "Swaps A with B and X with Y." },
  { id: "bumper-jumper", name: "Bumper Jumper", description: "Swaps A and LB; maps Back 1 to A and Back 2 to B." },
  { id: "tactical", name: "Tactical (Crouch on R3)", description: "Swaps Right Stick Click (R3) with B." },
  { id: "back-paddles", name: "Handheld Back Paddles", description: "Maps Back 1 to A and Back 2 to B." },
  { id: "inverted-camera", name: "Inverted Camera (Right Y)", description: "Inverts Right Stick vertical axis." },
];

function createDefaultControllerProfile(gameId = "") {
  return {
    game_id: gameId,
    name: "Default",
    remap: {},
    invert_left_y: false,
    invert_right_y: false,
    deadzone: 0.1,
    turbo: [],
  };
}

function normalizeControllerProfile(raw, gameId = "") {
  const base = createDefaultControllerProfile(gameId);
  if (!raw || typeof raw !== "object") return base;
  const remap = {};
  if (raw.remap && typeof raw.remap === "object") {
    for (const [phys, virt] of Object.entries(raw.remap)) {
      if (phys && virt && phys !== virt) remap[phys] = virt;
    }
  }
  const dzNum = Number(raw.deadzone);
  const deadzone = Number.isFinite(dzNum) ? Math.max(0, Math.min(0.5, Math.round(dzNum * 20) / 20)) : 0.1;
  const turbo = Array.isArray(raw.turbo)
    ? [...new Set(raw.turbo.filter((b) => typeof b === "string" && b))]
    : [];
  const invert_left_y = !!raw.invert_left_y;
  const invert_right_y = !!raw.invert_right_y;
  const isDefault =
    Object.keys(remap).length === 0 &&
    !invert_left_y &&
    !invert_right_y &&
    turbo.length === 0 &&
    Math.abs(deadzone - 0.1) < 0.001;
  const trimmedName = typeof raw.name === "string" ? raw.name.trim() : "";
  return {
    game_id: gameId || raw.game_id || "",
    name: trimmedName || (isDefault ? "Default" : "Custom"),
    remap,
    invert_left_y,
    invert_right_y,
    deadzone,
    turbo,
  };
}

function isIdentityControllerProfile(profile) {
  if (!profile) return true;
  const p = normalizeControllerProfile(profile, profile.game_id || "");
  return (
    Object.keys(p.remap).length === 0 &&
    !p.invert_left_y &&
    !p.invert_right_y &&
    p.turbo.length === 0 &&
    Math.abs(p.deadzone - 0.1) < 0.001
  );
}

function summarizeControllerProfile(profile) {
  if (!profile || isIdentityControllerProfile(profile)) return "Standard";
  const p = normalizeControllerProfile(profile, profile.game_id || "");
  const parts = [];
  const remapCount = Object.keys(p.remap).length;
  if (remapCount) parts.push(`${remapCount} remap${remapCount === 1 ? "" : "s"}`);
  if (p.invert_left_y) parts.push("Inv L-Y");
  if (p.invert_right_y) parts.push("Inv R-Y");
  if (Math.abs(p.deadzone - 0.1) >= 0.001) parts.push(`DZ ${p.deadzone.toFixed(2)}`);
  if (p.turbo.length) parts.push(`${p.turbo.length} turbo`);
  const label = p.name && p.name !== "Default" && p.name !== "Custom" ? `${p.name} · ` : "";
  return label + (parts.length ? parts.join(", ") : "Custom");
}

function controllerButtonLabel(id) {
  const mode = settings.glyphs === "auto" ? detectedPadKind : settings.glyphs;
  if (mode === "playstation") {
    if (id === "a") return "✕ (Cross)";
    if (id === "b") return "○ (Circle)";
    if (id === "x") return "□ (Square)";
    if (id === "y") return "△ (Triangle)";
    if (id === "lb") return "L1";
    if (id === "rb") return "R1";
    if (id === "lt") return "L2";
    if (id === "rt") return "R2";
  } else if (mode === "nintendo") {
    if (id === "a") return "B (Bottom)";
    if (id === "b") return "A (Right)";
    if (id === "x") return "Y (Left)";
    if (id === "y") return "X (Top)";
    if (id === "lb") return "L";
    if (id === "rb") return "R";
    if (id === "lt") return "ZL";
    if (id === "rt") return "ZR";
  }
  const found = CONTROLLER_BUTTONS.find(([k]) => k === id);
  return found ? found[1] : id;
}

function buildLocalPresetProfile(gameId, presetId) {
  const p = createDefaultControllerProfile(gameId);
  if (presetId === "nintendo") {
    p.name = "Nintendo Swap (A/B & X/Y)";
    p.remap = { a: "b", b: "a", x: "y", y: "x" };
  } else if (presetId === "bumper-jumper") {
    p.name = "Bumper Jumper";
    p.remap = { lb: "a", a: "lb", back1: "a", back2: "b" };
  } else if (presetId === "tactical") {
    p.name = "Tactical (Crouch on R3)";
    p.remap = { "right-stick-click": "b", b: "right-stick-click" };
  } else if (presetId === "back-paddles") {
    p.name = "Handheld Back Paddles";
    p.remap = { back1: "a", back2: "b" };
  } else if (presetId === "inverted-camera") {
    p.name = "Inverted Camera (Right Y)";
    p.invert_right_y = true;
  }
  return p;
}

async function resolvePresetProfile(gameId, presetId) {
  if (invoke) {
    try {
      const fromCore = await invoke("controller_preset_profile", {
        gameId,
        presetId,
      });
      if (fromCore) return normalizeControllerProfile(fromCore, gameId);
    } catch { /* fall back to local preset */ }
  }
  return buildLocalPresetProfile(gameId, presetId);
}

let globalDefaultControllerProfile = null;
try {
  const savedGlobal = localStorage.getItem("omniplay-default-controller-profile");
  if (savedGlobal) {
    const parsed = JSON.parse(savedGlobal);
    if (parsed) globalDefaultControllerProfile = normalizeControllerProfile(parsed, "default");
  }
} catch { /* ignore */ }

const globalCtrlState = {
  profile: globalDefaultControllerProfile
    ? normalizeControllerProfile(globalDefaultControllerProfile, "default")
    : createDefaultControllerProfile("default"),
};
const perGameCtrlState = {
  gameId: "",
  profile: createDefaultControllerProfile(""),
};

function renderControllerEditor(container, stateObj, { onChange, gameId }) {
  if (!container) return;
  const profile = normalizeControllerProfile(stateObj.profile, gameId);
  stateObj.profile = profile;

  const presetOptions = controllerPresets
    .map((p) => `<option value="${escapeHtml(p.id)}">${escapeHtml(p.name)}</option>`)
    .join("");

  const rowsHtml = CONTROLLER_BUTTONS.map(([physId]) => {
    const mapped = profile.remap[physId] || physId;
    const isRemapped = mapped !== physId;
    const isTurbo = profile.turbo.includes(physId);
    const targetOptions = [
      `<option value="${escapeHtml(physId)}"${!isRemapped ? " selected" : ""}>Default (${escapeHtml(controllerButtonLabel(physId))})</option>`,
      ...CONTROLLER_BUTTONS.filter(([k]) => k !== physId).map(
        ([k]) => `<option value="${escapeHtml(k)}"${mapped === k ? " selected" : ""}>→ ${escapeHtml(controllerButtonLabel(k))}</option>`
      ),
    ].join("");
    return `
      <div class="ctrl-row${isRemapped ? " remapped" : ""}" data-phys="${escapeHtml(physId)}">
        <span class="ctrl-phys-label" title="${escapeHtml(controllerButtonLabel(physId))}">${escapeHtml(controllerButtonLabel(physId))}</span>
        <select class="ctrl-map-select" data-phys="${escapeHtml(physId)}" aria-label="Remap ${escapeHtml(controllerButtonLabel(physId))}">
          ${targetOptions}
        </select>
        <button type="button" class="ctrl-turbo-btn" data-phys="${escapeHtml(physId)}" aria-pressed="${isTurbo ? "true" : "false"}" title="Toggle Turbo auto-repeat">Turbo</button>
      </div>`;
  }).join("");

  container.innerHTML = `
    <div class="ctrl-toolbar">
      <select class="ctrl-preset-select" aria-label="Controller preset">${presetOptions}</select>
      <button type="button" class="btn-ghost ctrl-apply-preset">Apply preset</button>
      <button type="button" class="btn-ghost ctrl-reset-btn">Reset</button>
    </div>
    <div class="ctrl-axes-row">
      <div class="ctrl-dz-wrap">
        <span class="setting-label">Stick deadzone (0.00 – 0.50)</span>
        <div class="ctrl-dz-stepper">
          <button type="button" class="btn-ghost ctrl-step-btn ctrl-dz-dec" aria-label="Decrease deadzone">−</button>
          <input type="range" class="ctrl-dz-range" min="0" max="0.5" step="0.05" value="${profile.deadzone.toFixed(2)}" aria-label="Stick deadzone">
          <button type="button" class="btn-ghost ctrl-step-btn ctrl-dz-inc" aria-label="Increase deadzone">+</button>
          <span class="ctrl-dz-val">${profile.deadzone.toFixed(2)}</span>
        </div>
      </div>
      <div class="ctrl-invert-wrap">
        <label><input type="checkbox" class="ctrl-inv-ly"${profile.invert_left_y ? " checked" : ""}> Invert Left Stick Y</label>
        <label><input type="checkbox" class="ctrl-inv-ry"${profile.invert_right_y ? " checked" : ""}> Invert Right Stick Y</label>
      </div>
    </div>
    <div class="ctrl-button-grid">${rowsHtml}</div>`;

  const presetSel = container.querySelector(".ctrl-preset-select");
  const dzRange = container.querySelector(".ctrl-dz-range");
  const dzVal = container.querySelector(".ctrl-dz-val");

  const updateDeadzone = (nextVal) => {
    const clamped = Math.max(0, Math.min(0.5, Math.round(nextVal * 20) / 20));
    stateObj.profile.deadzone = clamped;
    dzRange.value = clamped.toFixed(2);
    dzVal.textContent = clamped.toFixed(2);
    onChange();
  };

  container.querySelector(".ctrl-apply-preset").addEventListener("click", async () => {
    const presetId = presetSel.value;
    stateObj.profile = await resolvePresetProfile(gameId, presetId);
    renderControllerEditor(container, stateObj, { onChange, gameId });
    onChange();
    toast(`Applied preset: ${stateObj.profile.name}`);
  });

  container.querySelector(".ctrl-reset-btn").addEventListener("click", () => {
    stateObj.profile = createDefaultControllerProfile(gameId);
    renderControllerEditor(container, stateObj, { onChange, gameId });
    onChange();
  });

  container.querySelector(".ctrl-dz-dec").addEventListener("click", () => {
    updateDeadzone((stateObj.profile.deadzone || 0) - 0.05);
  });
  container.querySelector(".ctrl-dz-inc").addEventListener("click", () => {
    updateDeadzone((stateObj.profile.deadzone || 0) + 0.05);
  });
  dzRange.addEventListener("input", () => {
    updateDeadzone(parseFloat(dzRange.value));
  });

  container.querySelector(".ctrl-inv-ly").addEventListener("change", (e) => {
    stateObj.profile.invert_left_y = e.target.checked;
    onChange();
  });
  container.querySelector(".ctrl-inv-ry").addEventListener("change", (e) => {
    stateObj.profile.invert_right_y = e.target.checked;
    onChange();
  });

  container.querySelectorAll(".ctrl-map-select").forEach((sel) => {
    sel.addEventListener("change", () => {
      const phys = sel.dataset.phys;
      const virt = sel.value;
      if (virt === phys) {
        delete stateObj.profile.remap[phys];
      } else {
        stateObj.profile.remap[phys] = virt;
      }
      stateObj.profile.name = isIdentityControllerProfile(stateObj.profile) ? "Default" : "Custom";
      const row = sel.closest(".ctrl-row");
      if (row) row.classList.toggle("remapped", virt !== phys);
      onChange();
    });
  });

  container.querySelectorAll(".ctrl-turbo-btn").forEach((btn) => {
    btn.addEventListener("click", () => {
      const phys = btn.dataset.phys;
      const idx = stateObj.profile.turbo.indexOf(phys);
      if (idx >= 0) {
        stateObj.profile.turbo.splice(idx, 1);
        btn.setAttribute("aria-pressed", "false");
      } else {
        stateObj.profile.turbo.push(phys);
        btn.setAttribute("aria-pressed", "true");
      }
      onChange();
    });
  });
}

function updateGlobalCtrlSummary() {
  const badge = document.getElementById("global-ctrl-summary");
  if (!badge) return;
  const text = summarizeControllerProfile(globalCtrlState.profile);
  badge.textContent = text;
  badge.classList.toggle("active", text !== "Standard");
}

function updatePerGameCtrlSummary() {
  const modeSel = document.getElementById("settings-ctrl-mode");
  const badge = document.getElementById("settings-ctrl-summary");
  const hint = document.getElementById("settings-ctrl-global-hint");
  const editor = document.getElementById("settings-ctrl-editor");
  if (!modeSel || !badge || !editor) return;
  const globalText = summarizeControllerProfile(globalDefaultControllerProfile);
  if (hint) hint.textContent = `Global default: ${globalText}`;
  if (modeSel.value === "custom") {
    editor.hidden = false;
    const text = summarizeControllerProfile(perGameCtrlState.profile);
    badge.textContent = `Custom: ${text}`;
    badge.classList.add("active");
  } else {
    editor.hidden = true;
    badge.textContent = `Inherits global (${globalText})`;
    badge.classList.toggle("active", globalText !== "Standard");
  }
}

function renderGlobalControllerEditor() {
  const container = document.getElementById("global-ctrl-editor");
  if (!container) return;
  renderControllerEditor(container, globalCtrlState, {
    onChange: updateGlobalCtrlSummary,
    gameId: "default",
  });
  updateGlobalCtrlSummary();
}

function refreshControllerEditorLabels() {
  if (document.getElementById("global-ctrl-editor")?.children.length) {
    renderGlobalControllerEditor();
  }
  const gs = document.getElementById("game-settings");
  const modeSel = document.getElementById("settings-ctrl-mode");
  if (gs && !gs.hidden && modeSel && modeSel.value === "custom") {
    renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
      onChange: updatePerGameCtrlSummary,
      gameId: perGameCtrlState.gameId,
    });
  }
}

document.getElementById("settings-ctrl-mode")?.addEventListener("change", () => {
  const modeSel = document.getElementById("settings-ctrl-mode");
  if (modeSel.value === "custom") {
    renderControllerEditor(document.getElementById("settings-ctrl-editor"), perGameCtrlState, {
      onChange: updatePerGameCtrlSummary,
      gameId: perGameCtrlState.gameId,
    });
  }
  updatePerGameCtrlSummary();
});

document.getElementById("global-ctrl-save")?.addEventListener("click", async () => {
  const clean = normalizeControllerProfile(globalCtrlState.profile, "default");
  const payload = isIdentityControllerProfile(clean) ? null : clean;
  globalDefaultControllerProfile = payload;
  if (payload) {
    localStorage.setItem("omniplay-default-controller-profile", JSON.stringify(payload));
  } else {
    localStorage.removeItem("omniplay-default-controller-profile");
  }
  if (invoke) {
    try {
      const saved = await invoke("save_default_controller_profile", { profile: payload });
      globalDefaultControllerProfile = saved ? normalizeControllerProfile(saved, "default") : null;
      if (rustConfig) rustConfig.default_controller_profile = globalDefaultControllerProfile;
      toast(
        globalDefaultControllerProfile
          ? `Global controller profile saved (${summarizeControllerProfile(globalDefaultControllerProfile)}).`
          : "Global controller profile reset to Standard."
      );
    } catch (e) {
      toast(`Could not save global controller profile: ${e}`);
      return;
    }
  } else {
    toast("Global controller profile saved.");
  }
  updateGlobalCtrlSummary();
});

document.getElementById("global-ctrl-reset")?.addEventListener("click", async () => {
  globalCtrlState.profile = createDefaultControllerProfile("default");
  globalDefaultControllerProfile = null;
  localStorage.removeItem("omniplay-default-controller-profile");
  if (invoke) {
    try {
      await invoke("save_default_controller_profile", { profile: null });
      if (rustConfig) rustConfig.default_controller_profile = null;
    } catch (e) {
      toast(`Could not reset global controller profile: ${e}`);
      return;
    }
  }
  renderGlobalControllerEditor();
  toast("Global controller profile reset to Standard.");
});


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

// ---- Quick Console Slide-Over Drawer, Gaming Mode & Big Picture -----

let gamingModeActive = false;

function syncBigPictureButton() {
  const btn = document.getElementById("bigpicture-toggle");
  if (btn) {
    btn.innerHTML = settings.bigPicture
      ? `🖥️ <span>${escapeHtml(t("nav_desktop"))}</span>`
      : `🎮 <span>${escapeHtml(t("nav_bigpicture"))}</span>`;
  }
  const dFull = document.getElementById("dock-fullscreen");
  const dDesk = document.getElementById("dock-desktop");
  if (dFull) dFull.classList.toggle("active", !!settings.bigPicture);
  if (dDesk) dDesk.classList.toggle("active", !settings.bigPicture);
}

function toggleBigPicture(force) {
  const next = typeof force === "boolean" ? force : !settings.bigPicture;
  settings.bigPicture = next;
  saveSettings();
  document.body.classList.toggle("big-picture", next);
  syncBigPictureButton();
  if (invoke) {
    invoke("window_set_fullscreen", { fullscreen: next }).catch(() => {});
  }
  playUiSound("select");
}

document.getElementById("bigpicture-toggle").addEventListener("click", () => toggleBigPicture());
document.getElementById("guide-bigpicture").addEventListener("click", () => toggleBigPicture(true));
const dockFullBtn = document.getElementById("dock-fullscreen");
const dockDeskBtn = document.getElementById("dock-desktop");
if (dockFullBtn) dockFullBtn.addEventListener("click", () => toggleBigPicture(true));
if (dockDeskBtn) dockDeskBtn.addEventListener("click", () => toggleBigPicture(false));
document.getElementById("quick-bigpicture").addEventListener("click", () => {
  document.getElementById("quick-panel").hidden = true;
  toggleBigPicture();
});

function updateGamingPill(active) {
  gamingModeActive = !!active;
  const pill = document.getElementById("gaming-pill");
  if (pill) {
    pill.classList.toggle("on", gamingModeActive);
    pill.textContent = gamingModeActive ? `⚡ ${t("nav_gaming")} ON` : `⚡ ${t("nav_gaming")}`;
  }
  const st = document.getElementById("tele-gm-state");
  const btn = document.getElementById("quick-gm-toggle");
  if (st) st.textContent = gamingModeActive ? "ACTIVE" : "OFF";
  if (btn) btn.textContent = gamingModeActive ? t("gm_disable") : t("gm_enable");
}

async function openQuickPanel() {
  const drawer = document.getElementById("quick-panel");
  drawer.hidden = !drawer.hidden;
  if (!drawer.hidden) {
    await refreshQuickTelemetry();
    focusFirstControl(drawer);
  }
}

async function refreshQuickTelemetry() {
  const appsBox = document.getElementById("gm-detected-list");
  const selectedApps = new Set(
    (rustConfig?.gaming_mode?.background_apps_to_close || []).map((s) => s.toLowerCase())
  );
  if (!invoke) {
    document.getElementById("tele-ram").textContent = "7.4 / 16 GB";
    document.getElementById("tele-battery").textContent = "86% ⚡";
    document.getElementById("tele-disk").textContent = "240 GB";
    document.getElementById("tele-power").textContent = "Power profile: balanced";
    document.getElementById("tele-running").textContent = t("gm_no_game");
    appsBox.innerHTML = [
      { process_name: "chrome", label: "Google Chrome", ram_mb: 1240 },
      { process_name: "discord", label: "Discord", ram_mb: 340 },
    ]
      .map(
        (a) => `<label class="bg-app-row"><span><input type="checkbox" class="bg-app-chk" value="${escapeHtml(a.process_name)}"> ${escapeHtml(a.label)}</span><span class="ram">${a.ram_mb} MB</span></label>`
      )
      .join("");
    return;
  }
  try {
    const status = await invoke("gaming_mode_status");
    updateGamingPill(status.gaming_mode_active);
    document.getElementById("tele-ram").textContent =
      status.ram_used_gb != null && status.ram_total_gb != null
        ? `${status.ram_used_gb.toFixed(1)} / ${status.ram_total_gb.toFixed(0)} GB`
        : "—";
    document.getElementById("tele-battery").textContent =
      status.battery_percent != null
        ? `${status.battery_percent}%${status.battery_charging ? " ⚡" : ""}`
        : "AC";
    document.getElementById("tele-disk").textContent =
      status.free_disk_gb != null ? `${status.free_disk_gb.toFixed(0)} GB` : "—";
    let powerLine = `Power profile: ${status.power_profile || status.os}`;
    try {
      const rec = await invoke("handheld_recommendation", { travelMode: false, heavyGame: true });
      if (rec && rec.profile) {
        const tdp = rec.tdp_watts ? `, ${rec.tdp_watts}W TDP` : "";
        powerLine += ` · Suggested: ${rec.profile} (${rec.fps_cap} FPS${tdp})`;
      }
    } catch { /* ignore */ }
    document.getElementById("tele-power").textContent = powerLine;
    document.getElementById("tele-running").textContent = status.running_game
      ? `${t("gm_playing")} ${status.running_game}`
      : t("gm_no_game");
    const bgApps = status.background_apps || [];
    appsBox.innerHTML = bgApps.length
      ? bgApps
          .map(
            (a) => `
          <label class="bg-app-row">
            <span><input type="checkbox" class="bg-app-chk" value="${escapeHtml(a.process_name)}" ${selectedApps.has(a.process_name.toLowerCase()) ? "checked" : ""}> ${escapeHtml(a.label)}</span>
            <span class="ram">${a.ram_mb} MB</span>
          </label>`
          )
          .join("")
      : `<span class="setting-hint">${t("gm_no_apps")}</span>`;
    appsBox.querySelectorAll(".bg-app-chk").forEach((chk) => {
      chk.addEventListener("change", async () => {
        if (!rustConfig) return;
        const set = new Set(rustConfig.gaming_mode.background_apps_to_close || []);
        if (chk.checked) set.add(chk.value);
        else set.delete(chk.value);
        rustConfig.gaming_mode.background_apps_to_close = [...set];
        document.getElementById("gm-apps").value = rustConfig.gaming_mode.background_apps_to_close.join(", ");
        await syncRustConfig();
      });
    });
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
document.getElementById("quick-close").addEventListener("click", () => {
  document.getElementById("quick-panel").hidden = true;
});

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

document.getElementById("quick-surprise").addEventListener("click", async () => {
  let pick = null;
  if (invoke) {
    try {
      pick = await invoke("pick_random_game", { minutesAvailable: 30 });
    } catch { /* fallback below */ }
  }
  if (!pick) {
    const pool = games.filter((g) => g.installed).length ? games.filter((g) => g.installed) : games;
    if (!pool.length) {
      toast("Connect a store or add a game first!");
      return;
    }
    pick = pool[Math.floor(Math.random() * pool.length)];
  }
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

let currentRunningGame = null;
let switcherIndex = 0;

if (listen) {
  listen("gaming-mode", (event) => {
    updateGamingPill(!!event.payload);
  });
  listen("game-started", (event) => {
    currentRunningGame = event.payload || null;
  });
  listen("game-exited", async (event) => {
    if (!currentRunningGame || !event.payload?.id || currentRunningGame.id === event.payload.id) {
      currentRunningGame = null;
    }
    const { id, title, minutes, error } = event.payload || {};
    if (error) {
      toastLaunchFailure(`${t("launch_failed")} ${title || "game"}: ${error}`, id);
    } else if (title) {
      toast(minutes > 0 ? `${title} ${t("game_closed")} (+${minutes}m)` : `${title} ${t("game_closed")}`);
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
    const llm = document.getElementById("launch-log-modal");
    const inLaunchLog = !!(llm && !llm.hidden);
    const lb = document.getElementById("shot-lightbox");
    const inLightbox = !!(lb && !lb.hidden);
    const sw = document.getElementById("switcher-overlay");
    const inSwitcher = !!(sw && !sw.hidden);
    const activeBox = activeModalOrPanel();
    const inPanel = !!activeBox;

    if (inLaunchLog) {
      if (edge(12)) scrollLaunchLog(-1);
      if (edge(13)) scrollLaunchLog(1);
      if (edge(14)) { playUiSound("move"); movePanelFocus("ArrowLeft"); }
      if (edge(15)) { playUiSound("move"); movePanelFocus("ArrowRight"); }
      if (edge(4)) { playUiSound("move"); moveLaunchLogSession(-1); }
      if (edge(5)) { playUiSound("move"); moveLaunchLogSession(1); }
      if (edge(0)) {
        if (llm.contains(document.activeElement) && document.activeElement.tagName === "BUTTON") {
          playUiSound("select");
          document.activeElement.click();
        }
      }
      if (edge(1)) { playUiSound("back"); closeLaunchLog(); }
    } else if (inLightbox) {
      if (edge(14) || edge(4)) { playUiSound("move"); moveShotLightbox(-1); }
      if (edge(15) || edge(5)) { playUiSound("move"); moveShotLightbox(1); }
      if (edge(1)) { playUiSound("back"); closeShotLightbox(); }
    } else if (inSwitcher) {
      if (edge(14) || edge(4)) { playUiSound("move"); moveSwitcher(-1); }
      if (edge(15) || edge(5)) { playUiSound("move"); moveSwitcher(1); }
      if (edge(0)) { playUiSound("select"); activateSwitcherCard(); }
      if (edge(1)) { playUiSound("back"); sw.hidden = true; }
      if (edge(2)) { playUiSound("back"); closeRunningFromSwitcher(); }
    } else {
      if (edge(12)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowUp") : move(0, -1); }
      if (edge(13)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowDown") : move(0, 1); }
      if (edge(14)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowLeft") : move(-1, 0); }
      if (edge(15)) { playUiSound("move"); inPanel ? movePanelFocus("ArrowRight") : move(1, 0); }
      if (edge(0)) {
        if (inPanel) {
          const el = activeBox.contains(document.activeElement)
            ? document.activeElement
            : panelControls()[0];
          if (el) {
            if (document.activeElement !== el) el.focus();
            if (el.tagName === "SELECT" && el.options.length > 0) {
              el.selectedIndex = (el.selectedIndex + 1) % el.options.length;
              el.dispatchEvent(new Event("change", { bubbles: true }));
            } else {
              el.click();
            }
          }
        } else {
          runMappedAction(settings.mapping.a);
        }
      }
      if (edge(1)) runMappedAction(settings.mapping.b);
      if (edge(2)) {
        if (inPanel) {
          const el = document.activeElement;
          if (el && activeBox.contains(el) && el.tagName === "SELECT" && el.options.length > 0) {
            el.selectedIndex = (el.selectedIndex - 1 + el.options.length) % el.options.length;
            el.dispatchEvent(new Event("change", { bubbles: true }));
          }
        } else {
          runMappedAction(settings.mapping.x);
        }
      }
      if (!inPanel && edge(3)) runMappedAction(settings.mapping.y);
      const lb = edge(4);
      const rb = edge(5);
      if (!inPanel && (lb || rb)) {
        const order = ["recent", "all", "installed", "favorites", "unplayed"];
        const idx = order.indexOf(section);
        const next = (idx + (rb ? 1 : -1) + order.length) % order.length;
        section = order[next];
        focusRow = 0;
        focusIndex = 0;
        closeAllPanels();
        playUiSound("move");
        render();
      }
    }
    if (edge(16)) openQuickPanel(); // Guide / Xbox / PS button

    const now = performance.now();
    const dz = settings.deadzone || 0.5;
    if (now - lastStickMove > 180) {
      const ax = pad.axes[0] || 0;
      const ay = pad.axes[1] || 0;
      if (Math.abs(ax) > dz) {
        playUiSound("move");
        if (inSwitcher) moveSwitcher(ax > 0 ? 1 : -1);
        else if (inLaunchLog) movePanelFocus(ax > 0 ? "ArrowRight" : "ArrowLeft");
        else if (inPanel) movePanelFocus(ax > 0 ? "ArrowRight" : "ArrowLeft");
        else move(ax > 0 ? 1 : -1, 0);
        lastStickMove = now;
      } else if (Math.abs(ay) > dz) {
        playUiSound("move");
        if (inLaunchLog) {
          scrollLaunchLog(ay > 0 ? 1 : -1);
        } else if (!inSwitcher) {
          inPanel ? movePanelFocus(ay > 0 ? "ArrowDown" : "ArrowUp") : move(0, ay > 0 ? 1 : -1);
        }
        lastStickMove = now;
      }
    }
  }
  requestAnimationFrame(pollGamepad);
}

// ---- Xbox Cloud Gaming, Weekly Free Games, App Switcher & Power -----

const CLOUD_QUICK_TITLES = [
  ["Fortnite (Free — no Game Pass needed)", "https://www.xbox.com/play/games/fortnite/BT5P2X999VH2"],
  ["Forza Horizon 5", "https://www.xbox.com/play/games/forza-horizon-5/9NNX1VBB6R18"],
  ["Sea of Thieves", "https://www.xbox.com/play/games/sea-of-thieves-2024-edition/9P2N57MC619K"],
  ["Halo Infinite", "https://www.xbox.com/play/games/halo-infinite-campaign/9NP1P1WFS0LB"],
  ["Starfield", "https://www.xbox.com/play/games/starfield/9NCJSXWZTP88"],
  ["Browse full Xbox Cloud catalog", "https://www.xbox.com/play"],
];

async function launchXboxCloud(url = "https://www.xbox.com/play") {
  if (!invoke) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  try {
    toast(await invoke("launch_xbox_cloud", { url }));
  } catch (e) {
    toast(String(e), true);
  }
}

async function openCloudPanel() {
  showOnlyPanel("cloud-panel", "guide-cloud");
  const grid = document.getElementById("cloud-quick-grid");
  grid.innerHTML = CLOUD_QUICK_TITLES.map(
    ([title, url]) => `
      <div class="rom-card">
        <strong>${escapeHtml(title)}</strong>
        <span>Xbox Cloud Gaming</span>
        <button type="button" class="play-button cloud-item-btn" data-url="${escapeHtml(url)}">${t("btn_play")}</button>
      </div>`
  ).join("");
  grid.querySelectorAll(".cloud-item-btn").forEach((btn) => {
    btn.addEventListener("click", () => launchXboxCloud(btn.dataset.url));
  });

  const ecoBox = document.getElementById("cloud-eco-status");
  if (!invoke) {
    ecoBox.innerHTML = [
      ["Xodus (PC Game Pass on Linux)", "Not installed"],
      ["OpenXCloud (Native WebRTC)", "Not installed"],
      ["Greenlight (Xbox Cloud / Remote)", "Not installed"],
    ]
      .map(([n, s]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(s)}</span></div>`)
      .join("");
    return;
  }
  try {
    const eco = await invoke("detect_xbox_ecosystem");
    ecoBox.innerHTML = [
      ["Xodus (PC Game Pass / GDK on Linux)", eco.xodus_installed ? "✅ Detected" : "Not installed"],
      ["OpenXCloud (Native WebRTC)", eco.openxcloud_installed ? "✅ Detected" : "Not installed"],
      ["Greenlight (xCloud / Remote Play)", eco.greenlight_installed ? "✅ Detected" : "Not installed"],
    ]
      .map(([n, s]) => `<div class="rom-card"><strong>${escapeHtml(n)}</strong><span>${escapeHtml(s)}</span></div>`)
      .join("");
  } catch { /* ignore */ }
}

document.getElementById("guide-cloud")?.addEventListener("click", openCloudPanel);
document.getElementById("cloud-close")?.addEventListener("click", () => { closeAllPanels(); render(); });
document.getElementById("cloud-launch-home")?.addEventListener("click", () => launchXboxCloud("https://www.xbox.com/play"));

async function openFreeGamesPanel() {
  showOnlyPanel("free-panel", "guide-free");
  const list = document.getElementById("free-list");
  if (!invoke) {
    list.innerHTML = `<p class="setting-hint">Live Epic Games Store weekly freebies load in the installed app.</p>`;
    return;
  }
  list.innerHTML = `<p class="setting-hint">Checking Epic Games Store weekly free games…</p>`;
  try {
    const offers = await invoke("fetch_free_games");
    if (!offers.length) {
      list.innerHTML = `<p class="setting-hint">No free game offers returned right now.</p>`;
      return;
    }
    list.innerHTML = offers
      .map(
        (o) => `
      <article class="free-card">
        ${safeArtUrl(o.image) ? `<img src="${escapeHtml(safeArtUrl(o.image))}" alt="" loading="lazy">` : ""}
        <div class="free-card-body">
          <span class="hero-pill">${o.active_now ? "FREE NOW" : "UPCOMING"} · ${escapeHtml(o.store)}</span>
          <h4>${escapeHtml(o.title)}</h4>
          <div class="free-card-foot">
            <span class="setting-hint">${o.end_date ? escapeHtml(o.end_date) : ""}</span>
            <button type="button" class="btn-primary free-claim-btn" data-url="${escapeHtml(o.url)}">Claim</button>
          </div>
        </div>
      </article>`
      )
      .join("");
    list.querySelectorAll(".free-claim-btn").forEach((btn) => {
      btn.addEventListener("click", async () => {
        try {
          toast(await invoke("open_external_url", { url: btn.dataset.url }));
        } catch (e) {
          toast(String(e), true);
        }
      });
    });
  } catch (e) {
    list.innerHTML = `<p class="setting-hint">${escapeHtml(String(e))}</p>`;
  }
}

document.getElementById("guide-free")?.addEventListener("click", openFreeGamesPanel);
document.getElementById("free-refresh")?.addEventListener("click", openFreeGamesPanel);
document.getElementById("free-prime-link")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    toast(await invoke("open_external_url", { url: "https://gaming.amazon.com/home" }));
  } catch (e) {
    toast(String(e), true);
  }
});
document.getElementById("free-close")?.addEventListener("click", () => { closeAllPanels(); render(); });

function syncSwitcherActive() {
  const cards = [...document.querySelectorAll("#switcher-strip .switcher-card")];
  if (!cards.length) return;
  switcherIndex = Math.max(0, Math.min(switcherIndex, cards.length - 1));
  cards.forEach((c, i) => c.classList.toggle("active", i === switcherIndex));
  cards[switcherIndex].focus();
  cards[switcherIndex].scrollIntoView({ behavior: "smooth", inline: "center", block: "nearest" });
}

function moveSwitcher(delta) {
  const cards = document.querySelectorAll("#switcher-strip .switcher-card");
  if (!cards.length) return;
  switcherIndex = (switcherIndex + delta + cards.length) % cards.length;
  syncSwitcherActive();
}

function activateSwitcherCard() {
  const cards = [...document.querySelectorAll("#switcher-strip .switcher-card")];
  const card = cards[switcherIndex];
  if (!card) return;
  const overlay = document.getElementById("switcher-overlay");
  if (card.dataset.swRunning === "1") {
    overlay.hidden = true;
    toast(`Resuming ${currentRunningGame?.title || "game"}…`);
    return;
  }
  const id = card.dataset.swId;
  overlay.hidden = true;
  closeAllPanels();
  section = "all";
  filter = "all";
  searchText = "";
  const list = visibleGames();
  const idx = list.findIndex((g) => g.id === id);
  if (idx >= 0) focusIndex = idx;
  render();
  playFocused();
}

async function closeRunningFromSwitcher() {
  if (!currentRunningGame) return;
  if (!invoke) {
    toast("Demo mode: closing a running game runs in the installed app.");
    return;
  }
  try {
    toast(await invoke("stop_running_game"));
    currentRunningGame = null;
    await openAppSwitcher();
  } catch (e) {
    toast(String(e), true);
  }
}

async function openAppSwitcher() {
  const overlay = document.getElementById("switcher-overlay");
  const strip = document.getElementById("switcher-strip");
  if (!overlay || !strip) return;
  if (invoke) {
    try {
      currentRunningGame = await invoke("get_running_game");
    } catch { /* ignore */ }
  }
  const pool = [...games]
    .filter((g) => g.installed || recent.includes(g.id))
    .sort((a, b) => (b.last_played || 0) - (a.last_played || 0))
    .slice(0, 8);
  let items = pool.length ? pool : games.slice(0, 6);
  if (currentRunningGame) {
    const runningEntry = games.find((g) => g.id === currentRunningGame.id) || {
      id: currentRunningGame.id,
      title: currentRunningGame.title,
      store: "manual",
      installed: true,
    };
    items = [runningEntry, ...items.filter((g) => g.id !== runningEntry.id)].slice(0, 8);
  }
  switcherIndex = 0;
  strip.innerHTML = items
    .map((g, i) => {
      const isRunning = !!(currentRunningGame && g.id === currentRunningGame.id);
      const art = gameArt(g, "hero");
      return `
      <article class="switcher-card ${i === 0 ? "active" : ""} ${isRunning ? "running" : ""}" data-sw-id="${escapeHtml(g.id)}" data-sw-running="${isRunning ? "1" : "0"}" tabindex="0">
        <div class="switcher-card-head">
          <span>${escapeHtml(g.title)}</span>
          ${isRunning
            ? `<span class="switcher-running-pill">RUNNING NOW</span>`
            : `<span class="hero-pill">${escapeHtml(STORE_LABELS[g.store] || g.store)}</span>`}
        </div>
        ${art ? `<img src="${escapeHtml(art)}" alt="">` : ""}
        <div class="switcher-card-foot">
          <span><kbd class="xb xb-a">A</kbd> ${isRunning ? "Resume" : escapeHtml(t("foot_play"))}</span>
          <div class="switcher-card-actions">
            ${isRunning ? `<button type="button" class="btn-danger sw-close-btn">Close Game</button>` : ""}
            <button type="button" class="btn-primary sw-play-btn" data-sw-id="${escapeHtml(g.id)}" data-sw-running="${isRunning ? "1" : "0"}">${isRunning ? "Resume" : t("btn_play")}</button>
          </div>
        </div>
      </article>`;
    })
    .join("");
  strip.querySelectorAll(".sw-close-btn").forEach((btn) => {
    btn.addEventListener("click", (e) => {
      e.stopPropagation();
      closeRunningFromSwitcher();
    });
  });
  strip.querySelectorAll(".sw-play-btn, .switcher-card").forEach((el) => {
    el.addEventListener("click", (e) => {
      e.stopPropagation();
      const card = el.closest(".switcher-card");
      const cards = [...strip.querySelectorAll(".switcher-card")];
      switcherIndex = Math.max(0, cards.indexOf(card));
      if (el.classList.contains("sw-play-btn")) {
        activateSwitcherCard();
      } else {
        syncSwitcherActive();
      }
    });
  });
  overlay.hidden = false;
  requestAnimationFrame(() => syncSwitcherActive());
}

document.getElementById("switcher-close")?.addEventListener("click", () => {
  document.getElementById("switcher-overlay").hidden = true;
});

for (const [btnId, action] of [
  ["power-sleep", "sleep"],
  ["power-restart", "restart"],
  ["power-shutdown", "shutdown"],
]) {
  document.getElementById(btnId)?.addEventListener("click", async () => {
    closeQuitDialog();
    if (!invoke) {
      toast(`Demo mode: power action "${action}" runs in the installed app.`);
      return;
    }
    try {
      toast(await invoke("system_power_action", { action }));
    } catch (e) {
      toast(String(e), true);
    }
  });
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
  window.scrollTo({ top: 0, behavior: "instant" });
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

// ---- Compatibility tool manager (Linux) -----------------------------


function runnerOptionsHtml(fallback) {
  if (!runnerInventory || !runnerInventory.supported || !runnerInventory.runners.length) return fallback;
  return runnerInventory.runners
    .map((r) => '<option value="' + escapeHtml(r.id) + '">' + escapeHtml(r.name) + "</option>")
    .join("");
}

function setLinuxOnlyVisible(visible) {
  document.querySelectorAll("[data-linux-only]").forEach((el) => {
    if (!el.classList.contains("settings-page")) el.hidden = !visible;
    else if (!visible) el.hidden = true;
    el.dataset.unsupported = visible ? "" : "1";
  });
  const tab = document.querySelector('#settings-nav button[data-cat="proton"]');
  if (tab) tab.hidden = !visible;
}

async function refreshRunnerManager() {
  if (!invoke) {
    setLinuxOnlyVisible(false);
    return;
  }
  try {
    runnerInventory = await invoke("runner_inventory");
  } catch {
    runnerInventory = null;
  }
  const supported = !!(runnerInventory && runnerInventory.supported);
  setLinuxOnlyVisible(supported);
  if (!supported) return;
  const list = document.getElementById("runner-list");
  const status = document.getElementById("runner-inventory-status");
  const runners = runnerInventory.runners || [];
  const labels = { steam: "Steam", custom: "Custom", heroic: "Heroic", lutris: "Lutris", system: "System" };
  status.textContent = runners.length + " compatibility tool" + (runners.length === 1 ? "" : "s") +
    " detected. umu-launcher: " + (runnerInventory.umu_available ? "available" : "not found") +
    ". GE-Proton installs to " + runnerInventory.install_dir + ".";
  list.innerHTML = runners.length
    ? runners.map((r) => "<li><span>" + escapeHtml(r.name) + ' <span class="runner-meta">' +
        escapeHtml(labels[r.source] || r.source) + " · " + escapeHtml(r.kind) + "</span></span>" +
        (r.removable ? '<button type="button" class="btn-danger" data-remove-runner="' + escapeHtml(r.id) + '">Remove</button>' : "") +
        "</li>").join("")
    : "<li><span>No Proton or Wine builds detected.</span></li>";
  const sel = document.getElementById("set-proton-default");
  if (sel) {
    sel.innerHTML = '<option value="">Automatic (GE-Proton preferred)</option>' + runnerOptionsHtml("");
    sel.value = settings.protonDefault || "";
  }
  refreshSharedShaderCaches();
}

async function refreshSharedShaderCaches() {
  const el = document.getElementById("runner-shared-cache");
  if (!invoke || !el) return;
  try {
    const report = await invoke("shared_shader_caches");
    el.textContent = report.entries.length
      ? report.entries.map((e) => e.label + ": " + formatBytes(e.bytes)).join(" · ")
      : "No shared shader caches found.";
  } catch (e) {
    el.textContent = String(e);
  }
}

async function refreshGameShaderCache(id) {
  const row = document.getElementById("settings-shader-row");
  const el = document.getElementById("settings-shader-status");
  if (!row || !el) return;
  if (!invoke || !runnerInventory || !runnerInventory.supported) {
    row.hidden = true;
    return;
  }
  row.hidden = false;
  el.textContent = "Checking shader caches…";
  try {
    const report = await invoke("game_shader_cache", { id });
    el.textContent = report.entries.length
      ? formatBytes(report.total_bytes) + " total · " + report.entries.map((e) => e.label + ": " + formatBytes(e.bytes)).join(" · ")
      : "No shader cache for this game yet.";
  } catch (e) {
    el.textContent = String(e);
  }
}

async function reloadReleaseList() {
  const status = document.getElementById("runner-release-status");
  const list = document.getElementById("runner-releases");
  if (!invoke || !list) return;
  status.textContent = "Loading releases…";
  try {
    const releases = await invoke("ge_proton_releases");
    list.innerHTML = releases.map((r) => "<li><span>" + escapeHtml(r.tag) + ' <span class="runner-meta">' +
      (r.size ? formatBytes(r.size) : "") + (r.checksum_url ? "" : " · no checksum") + "</span></span>" +
      (r.installed
        ? '<button type="button" class="btn-danger" data-remove-runner="' + escapeHtml(r.tag) + '">Remove</button>'
        : '<button type="button" class="btn-primary" data-install-runner="' + escapeHtml(r.tag) + '"' + (r.checksum_url ? "" : " disabled") + ">Install</button>") +
      "</li>").join("");
    status.textContent = releases.length + " release" + (releases.length === 1 ? "" : "s") + " found.";
  } catch (e) {
    status.textContent = String(e);
  }
}

async function handleRunnerClick(e) {
  const remove = e.target.closest("[data-remove-runner]");
  const install = e.target.closest("[data-install-runner]");
  if (!invoke || (!remove && !install)) return;
  const button = remove || install;
  button.disabled = true;
  try {
    if (remove) {
      toast(await invoke("remove_ge_proton", { name: remove.dataset.removeRunner }));
    } else {
      toast(await invoke("install_ge_proton_release", { tag: install.dataset.installRunner }));
    }
    if (document.getElementById("runner-releases").children.length) await reloadReleaseList();
    await refreshRunnerManager();
    await refreshSettingsDynamic();
  } catch (err) {
    toast(String(err));
    button.disabled = false;
  }
}

document.getElementById("runner-list")?.addEventListener("click", handleRunnerClick);
document.getElementById("runner-releases")?.addEventListener("click", handleRunnerClick);
document.getElementById("runner-refresh-releases")?.addEventListener("click", reloadReleaseList);

document.getElementById("runner-clear-shared")?.addEventListener("click", async () => {
  if (!invoke) return;
  try {
    await invoke("clear_shared_shader_caches");
    toast("Shared shader caches cleared.");
    refreshSharedShaderCaches();
  } catch (e) {
    toast(String(e));
  }
});

document.getElementById("settings-shader-clear")?.addEventListener("click", async () => {
  if (!invoke || !currentSettingsGame) return;
  try {
    await invoke("clear_game_shader_cache", { id: currentSettingsGame.id });
    toast("Shader cache cleared.");
    refreshGameShaderCache(currentSettingsGame.id);
  } catch (e) {
    toast(String(e));
  }
});

if (listen) {
  listen("ge-proton-progress", (event) => {
    const p = event.payload || {};
    const bar = document.getElementById("runner-progress");
    const status = document.getElementById("runner-release-status");
    if (!bar || !status) return;
    bar.hidden = p.stage === "done";
    const pct = p.total ? Math.round((p.downloaded / p.total) * 100) : 0;
    bar.value = p.stage === "downloading" ? pct : 100;
    status.textContent = p.stage === "downloading"
      ? p.tag + ": downloading " + pct + "% (" + formatBytes(p.downloaded) + (p.total ? " / " + formatBytes(p.total) : "") + ")"
      : p.tag + ": " + p.stage + "…";
  });
}

refreshRunnerManager();

// ---- Launch log viewer ----------------------------------------------

let launchLogGameId = null;
let launchLogSessions = [];
let launchLogIndex = 0;
let launchLogReturnFocus = null;

function launchLogModal() {
  return document.getElementById("launch-log-modal");
}

function renderLaunchLog(view) {
  const body = document.getElementById("launch-log-body");
  const meta = document.getElementById("launch-log-meta");
  const label = document.getElementById("launch-log-session");
  launchLogSessions = view?.sessions || [];
  const current = view?.session || null;
  launchLogIndex = current ? Math.max(0, launchLogSessions.findIndex((s) => s.session === current.session)) : 0;
  body.textContent = "";
  if (!view || !current || !view.lines.length) {
    const empty = document.createElement("span");
    empty.className = "launch-log-empty";
    empty.textContent = invoke
      ? "No launch log recorded for this game yet. Launch the game once and its output will appear here."
      : "Launch logs are available in the installed app.";
    body.appendChild(empty);
    label.textContent = "";
    meta.textContent = "";
  } else {
    for (const line of view.lines) {
      const span = document.createElement("span");
      span.className = line.error ? "launch-log-line error" : "launch-log-line";
      span.textContent = line.text + "\n";
      body.appendChild(span);
    }
    const started = current.started_unix_ms ? new Date(current.started_unix_ms).toLocaleString() : "";
    label.textContent = `Session ${launchLogSessions.length - launchLogIndex} of ${launchLogSessions.length}`;
    const size = current.size_bytes >= 1024 ? `${Math.round(current.size_bytes / 1024)} KB` : `${current.size_bytes} B`;
    meta.textContent = `${started} · ${current.status} · ${size}${view.truncated ? " · earlier output dropped" : ""}`;
    // Jump to the end, where launch failures usually show up.
    body.scrollTop = body.scrollHeight;
  }
  const prev = document.getElementById("launch-log-prev");
  const next = document.getElementById("launch-log-next");
  if (prev) prev.disabled = launchLogIndex >= launchLogSessions.length - 1;
  if (next) next.disabled = launchLogIndex <= 0;
}

async function loadLaunchLog(session = null) {
  if (!launchLogGameId) return;
  if (!invoke) {
    renderLaunchLog(null);
    return;
  }
  try {
    const view = await invoke("read_launch_log", { id: launchLogGameId, session });
    renderLaunchLog(view);
  } catch (e) {
    renderLaunchLog(null);
    toast(`Could not read launch log: ${e}`, true);
  }
}

async function openLaunchLog(gameId, title = "") {
  if (!gameId) return;
  launchLogGameId = gameId;
  launchLogReturnFocus = document.activeElement;
  const modal = launchLogModal();
  if (!modal) return;
  document.getElementById("launch-log-title").textContent = title ? `Launch log · ${title}` : "Launch log";
  modal.hidden = false;
  await loadLaunchLog(null);
  focusFirstControl(modal);
}

function closeLaunchLog() {
  const modal = launchLogModal();
  if (modal) modal.hidden = true;
  const target = launchLogReturnFocus;
  launchLogReturnFocus = null;
  if (target && typeof target.focus === "function" && document.contains(target)) target.focus();
}

function moveLaunchLogSession(delta) {
  // Sessions are newest first: delta -1 = older, +1 = newer.
  const target = launchLogIndex - delta;
  if (target < 0 || target >= launchLogSessions.length) return;
  loadLaunchLog(launchLogSessions[target].session);
}

function scrollLaunchLog(direction) {
  const body = document.getElementById("launch-log-body");
  if (body) body.scrollBy({ top: direction * Math.max(60, body.clientHeight * 0.8), behavior: "smooth" });
}

function handleLaunchLogKey(e) {
  if (e.key === "ArrowUp" || e.key === "PageUp") { e.preventDefault(); scrollLaunchLog(-1); }
  else if (e.key === "ArrowDown" || e.key === "PageDown") { e.preventDefault(); scrollLaunchLog(1); }
  else if (e.key === "ArrowLeft" || e.key === "ArrowRight") {
    e.preventDefault();
    movePanelFocus(e.key);
  }
}

document.getElementById("gd-launch-log")?.addEventListener("click", () => {
  if (currentDetailGame) openLaunchLog(currentDetailGame.id, currentDetailGame.title);
});
document.getElementById("launch-log-close")?.addEventListener("click", closeLaunchLog);
document.getElementById("launch-log-prev")?.addEventListener("click", () => moveLaunchLogSession(-1));
document.getElementById("launch-log-next")?.addEventListener("click", () => moveLaunchLogSession(1));
document.getElementById("launch-log-refresh")?.addEventListener("click", () => {
  const s = launchLogSessions[launchLogIndex];
  loadLaunchLog(s ? s.session : null);
});
document.getElementById("launch-log-copy")?.addEventListener("click", async () => {
  const body = document.getElementById("launch-log-body");
  const text = body ? body.textContent : "";
  try {
    await navigator.clipboard.writeText(text);
    toast("Launch log copied to clipboard.");
  } catch {
    // Fallback for webviews without async clipboard access.
    const area = document.createElement("textarea");
    area.value = text;
    document.body.appendChild(area);
    area.select();
    let ok = false;
    try { ok = document.execCommand("copy"); } catch { ok = false; }
    area.remove();
    toast(ok ? "Launch log copied to clipboard." : "Could not copy the launch log.", !ok);
  }
});
document.getElementById("launch-log-clear")?.addEventListener("click", async () => {
  if (!launchLogGameId || !invoke) return;
  try {
    toast(await invoke("clear_launch_logs", { id: launchLogGameId }));
    await loadLaunchLog(null);
  } catch (e) {
    toast(`Could not clear launch logs: ${e}`, true);
  }
});
