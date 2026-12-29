// Playtime statistics page: totals, per-day charts, streaks and monthly recap.
// Loaded after app.js and reuses its panel, focus and escaping helpers.

(() => {
  const panel = document.getElementById("stats-panel");
  if (!panel) return;
  if (typeof PANEL_IDS !== "undefined" && !PANEL_IDS.includes("stats-panel")) {
    PANEL_IDS.push("stats-panel");
  }

  let range = 7;
  let lastStats = null;

  function fmtDuration(seconds) {
    const mins = Math.round((seconds || 0) / 60);
    if (mins < 60) return `${mins}m`;
    const h = Math.floor(mins / 60);
    const m = mins % 60;
    return m ? `${h}h ${m}m` : `${h}h`;
  }

  function fmtHours(seconds) {
    const hours = (seconds || 0) / 3600;
    return `${hours >= 10 ? Math.round(hours) : hours.toFixed(1)} h`;
  }

  function dayLabel(date, compact) {
    const d = new Date(`${date}T12:00:00`);
    if (Number.isNaN(d.getTime())) return date;
    return compact
      ? String(d.getDate())
      : d.toLocaleDateString("en", { weekday: "short" });
  }

  function chartSvg(days, compact) {
    const width = 900;
    const height = 240;
    const top = 22;
    const bottom = 30;
    const max = Math.max(1, ...days.map((d) => d.seconds));
    const slot = width / Math.max(1, days.length);
    const barW = Math.max(4, slot * 0.62);
    const bars = days.map((d, i) => {
      const h = d.seconds > 0 ? Math.max(3, ((height - top - bottom) * d.seconds) / max) : 2;
      const x = i * slot + (slot - barW) / 2;
      const y = height - bottom - h;
      const value = d.seconds > 0 && !compact
        ? `<text class="stats-value" x="${x + barW / 2}" y="${y - 6}" text-anchor="middle">${escapeHtml(fmtDuration(d.seconds))}</text>`
        : "";
      const showLabel = !compact || i % 3 === 0 || i === days.length - 1;
      const label = showLabel
        ? `<text class="stats-axis" x="${x + barW / 2}" y="${height - 10}" text-anchor="middle">${escapeHtml(dayLabel(d.date, compact))}</text>`
        : "";
      return `<g><title>${escapeHtml(d.date)}: ${escapeHtml(fmtDuration(d.seconds))}</title>` +
        `<rect class="stats-bar ${d.seconds > 0 ? "" : "empty"}" x="${x.toFixed(1)}" y="${y.toFixed(1)}" width="${barW.toFixed(1)}" height="${h.toFixed(1)}" rx="3"></rect>` +
        `${value}${label}</g>`;
    }).join("");
    return `<svg viewBox="0 0 ${width} ${height}" role="img" aria-label="Playtime per day, last ${days.length} days">${bars}</svg>`;
  }

  function gameRows(list, emptyText) {
    if (!list || !list.length) return `<p class="stats-muted">${escapeHtml(emptyText)}</p>`;
    const max = Math.max(1, ...list.map((g) => g.seconds));
    return `<ul class="stats-list">${list.map((g) => `
      <li><button type="button" class="stats-row" data-game-id="${escapeHtml(g.game_id)}">
        <span class="stats-row-title">${escapeHtml(g.title)}</span>
        <span class="stats-row-bar"><span style="width:${Math.round((g.seconds / max) * 100)}%"></span></span>
        <span class="stats-row-time">${escapeHtml(fmtDuration(g.seconds))}</span>
      </button></li>`).join("")}</ul>`;
  }

  function renderStats(stats) {
    const body = document.getElementById("stats-body");
    const days = range === 30 ? stats.days_30 : stats.days_7;
    const most = stats.most_played;
    const month = stats.month;
    const baselineNote = stats.baseline_seconds > 0
      ? `<p class="stats-muted">Includes ${escapeHtml(fmtDuration(stats.baseline_seconds))} of lifetime playtime reported by stores or recorded before session tracking. Daily charts only show tracked sessions.</p>`
      : "";
    body.innerHTML = `
      <div class="stats-cards">
        <div class="stats-card"><span>Total playtime</span><strong>${escapeHtml(fmtHours(stats.total_seconds))}</strong><small>${stats.total_sessions} tracked session${stats.total_sessions === 1 ? "" : "s"}</small></div>
        <div class="stats-card"><span>Games played</span><strong>${stats.games_played}</strong></div>
        <div class="stats-card"><span>Most played</span><strong>${escapeHtml(most ? most.title : "—")}</strong><small>${most ? escapeHtml(fmtDuration(most.seconds)) : ""}</small></div>
        <div class="stats-card"><span>Current streak</span><strong>${stats.current_streak_days} day${stats.current_streak_days === 1 ? "" : "s"}</strong><small>Longest: ${stats.longest_streak_days} day${stats.longest_streak_days === 1 ? "" : "s"}</small></div>
      </div>
      <div class="stats-chart">
        <h3>Last ${range} days</h3>
        ${chartSvg(days, range === 30)}
      </div>
      <div class="stats-columns">
        <div class="stats-games">
          <h3>Per game</h3>
          ${gameRows(stats.games.slice(0, 25), "No playtime recorded yet. Play a game from OmniPlay to start tracking.")}
        </div>
        <div class="stats-recap">
          <h3>Your ${escapeHtml(month.label)}</h3>
          <div class="stats-recap-hours">${escapeHtml(fmtHours(month.seconds))}</div>
          <p class="stats-muted">${month.sessions} session${month.sessions === 1 ? "" : "s"} over ${month.days_played} day${month.days_played === 1 ? "" : "s"}</p>
          <h4>Top games</h4>
          ${gameRows(month.top_games, "Nothing played this month yet.")}
          <h4>New games played</h4>
          ${month.new_games.length
            ? `<ul class="stats-list">${month.new_games.map((g) => `<li><button type="button" class="stats-row" data-game-id="${escapeHtml(g.game_id)}"><span class="stats-row-title">${escapeHtml(g.title)}</span><span></span><span class="stats-row-time">${escapeHtml(fmtDuration(g.seconds))}</span></button></li>`).join("")}</ul>`
            : `<p class="stats-muted">No new games this month.</p>`}
        </div>
      </div>
      ${baselineNote}`;
    document.getElementById("stats-range-7").setAttribute("aria-pressed", String(range === 7));
    document.getElementById("stats-range-30").setAttribute("aria-pressed", String(range === 30));
  }

  function demoStats() {
    const today = new Date();
    const mk = (n) => Array.from({ length: n }, (_, i) => {
      const d = new Date(today.getFullYear(), today.getMonth(), today.getDate() - (n - 1 - i));
      const iso = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      return { date: iso, seconds: ((i * 37) % 5) * 1800, sessions: i % 2 };
    });
    const list = (typeof games !== "undefined" ? games : []).slice(0, 5).map((g, i) => ({
      game_id: g.id, title: g.title, store: g.store, seconds: (6 - i) * 5400, sessions: 3, baseline_seconds: 0,
    }));
    return {
      total_seconds: list.reduce((a, g) => a + g.seconds, 0),
      total_sessions: 12,
      games_played: list.length,
      tracked_seconds: 0,
      baseline_seconds: 0,
      games: list,
      most_played: list[0] || null,
      days_7: mk(7),
      days_30: mk(30),
      current_streak_days: 2,
      longest_streak_days: 5,
      month: {
        year: today.getFullYear(), month: today.getMonth() + 1,
        label: today.toLocaleDateString("en", { month: "long" }),
        seconds: 18000, sessions: 6, days_played: 4,
        top_games: list.slice(0, 3), new_games: list.slice(0, 1),
      },
    };
  }

  async function loadStats() {
    const body = document.getElementById("stats-body");
    if (!invoke) {
      lastStats = demoStats();
      renderStats(lastStats);
      return;
    }
    if (!lastStats) body.innerHTML = `<p class="stats-muted">Loading statistics…</p>`;
    try {
      lastStats = await invoke("playtime_stats");
      renderStats(lastStats);
    } catch (e) {
      body.innerHTML = `<p class="stats-muted">Could not load statistics: ${escapeHtml(String(e))}</p>`;
    }
  }

  function openStats() {
    showOnlyPanel("stats-panel", "guide-stats");
    loadStats();
  }

  document.getElementById("guide-stats")?.addEventListener("click", openStats);
  document.getElementById("stats-close").addEventListener("click", () => {
    closeAllPanels();
    render();
  });
  for (const [id, value] of [["stats-range-7", 7], ["stats-range-30", 30]]) {
    document.getElementById(id).addEventListener("click", () => {
      range = value;
      if (lastStats) renderStats(lastStats);
      document.getElementById(id).focus();
    });
  }
  document.getElementById("stats-body").addEventListener("click", (e) => {
    const row = e.target.closest(".stats-row");
    if (!row || typeof games === "undefined") return;
    const game = games.find((g) => g.id === row.dataset.gameId);
    if (game) openGameDetail(game);
  });
})();
