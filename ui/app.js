// OmniPlay Big Screen prototype.
//
// Navigation model: a single focus index moved with arrow keys, D-pad
// or left stick (Gamepad API), A/Enter to play, B/Esc to go back,
// X to toggle favorite. In the Tauri shell the library comes from the
// Rust core (`scan_library` command); in a plain browser it falls back
// to demo data so the interface can be tried anywhere.

const DEMO_GAMES = [
  { id: "steam:570", title: "Dota 2", store: "steam", installed: true },
  { id: "epic:demo", title: "Epic demo game", store: "epic", installed: true },
  { id: "gog:demo", title: "GOG classic", store: "gog", installed: true },
  { id: "manual:demo", title: "My DRM-free game", store: "manual", installed: true },
];

const STORE_LABELS = {
  steam: "Steam", epic: "Epic Games", gog: "GOG", amazon: "Amazon",
  itch: "itch.io", ea: "EA app", ubisoft: "Ubisoft", xbox: "Xbox",
  battlenet: "Battle.net", manual: "Manual",
};

let games = [];
let filter = "all";
let focusIndex = 0;
const favorites = new Set();

async function loadLibrary() {
  // Tauri v2 exposes commands through window.__TAURI__.core.invoke.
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
  return filter === "all" ? games : games.filter((g) => g.store === filter);
}

function renderFilters() {
  const nav = document.getElementById("filters");
  const stores = ["all", ...new Set(games.map((g) => g.store))];
  nav.innerHTML = "";
  for (const store of stores) {
    const button = document.createElement("button");
    button.textContent = store === "all" ? "All games" : STORE_LABELS[store] || store;
    button.className = store === filter ? "active" : "";
    button.onclick = () => { filter = store; focusIndex = 0; render(); };
    nav.appendChild(button);
  }
}

function render() {
  renderFilters();
  const grid = document.getElementById("grid");
  const list = visibleGames();
  document.getElementById("empty").hidden = list.length > 0;
  grid.innerHTML = "";
  list.forEach((game, index) => {
    const card = document.createElement("article");
    card.className = "card" + (index === focusIndex ? " focused" : "");
    const cover = game.cover
      ? `<img src="${game.cover}" alt="">`
      : `<span>${game.title.charAt(0)}</span>`;
    card.innerHTML = `
      <div class="cover">${cover}</div>
      <div class="meta">
        <div class="title">${game.title} ${favorites.has(game.id) ? '<span class="fav">★</span>' : ""}</div>
        <div class="store">${STORE_LABELS[game.store] || game.store}${game.installed ? "" : " · not installed"}</div>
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
  render();
}

document.addEventListener("keydown", (event) => {
  switch (event.key) {
    case "ArrowLeft": move(-1, 0); break;
    case "ArrowRight": move(1, 0); break;
    case "ArrowUp": move(0, -1); break;
    case "ArrowDown": move(0, 1); break;
    case "Enter": playFocused(); break;
    case "x": case "X": toggleFavorite(); break;
    case "Escape": filter = "all"; focusIndex = 0; render(); break;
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
    if (edge(1)) { filter = "all"; focusIndex = 0; render(); } // B
    lastPadState = pressed;
  }
  requestAnimationFrame(pollGamepad);
}

loadLibrary().then(render);
requestAnimationFrame(pollGamepad);
