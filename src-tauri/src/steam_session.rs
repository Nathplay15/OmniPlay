//! Track Steam games launched through Steam URIs and close the background
//! client after the game ends.

use super::*;
use omniplay_core::steam_client::session::{
    Cooldown, Observation, Phase, Probe, SessionChange, SessionTracker, ShutdownContext,
    ShutdownDecision,
};
use std::sync::{MutexGuard, OnceLock};

const POLL: Duration = Duration::from_secs(2);

struct Tracked {
    token: u64,
    game_id: String,
    title: String,
    tracker: SessionTracker,
}

struct Monitor {
    epoch: Instant,
    sessions: Vec<Tracked>,
    probe: Option<Probe>,
    cooldown: Cooldown,
    thread_running: bool,
    next_token: u64,
    displayed: Option<u64>,
    management_until: Option<Instant>,
}

static MONITOR: OnceLock<Mutex<Monitor>> = OnceLock::new();
static OPERATIONS: Mutex<()> = Mutex::new(());

fn monitor() -> MutexGuard<'static, Monitor> {
    MONITOR
        .get_or_init(|| {
            Mutex::new(Monitor {
                epoch: Instant::now(),
                sessions: Vec::new(),
                probe: None,
                cooldown: Cooldown::default(),
                thread_running: false,
                next_token: 0,
                displayed: None,
                management_until: None,
            })
        })
        .lock()
        .unwrap_or_else(|e| e.into_inner())
}

/// Serialize Steam commands with automatic shutdown.
pub(super) fn operations() -> MutexGuard<'static, ()> {
    OPERATIONS.lock().unwrap_or_else(|e| e.into_inner())
}

pub(super) fn note_management(action: steam_client::SteamUriAction) {
    let hold = match action {
        steam_client::SteamUriAction::RunGame => return,
        // The install watcher registers its download just after dispatch.
        steam_client::SteamUriAction::Install => Duration::from_secs(30),
        // Give the user time to confirm Steam's uninstall dialog.
        steam_client::SteamUriAction::Uninstall => Duration::from_secs(120),
    };
    let mut m = monitor();
    let until = Instant::now() + hold;
    if m.management_until.map(|t| t < until).unwrap_or(true) {
        m.management_until = Some(until);
    }
}

/// Called when a non-Steam game becomes the running game.
pub(super) fn clear_displayed() {
    monitor().displayed = None;
}

pub(super) fn begin(app: &tauri::AppHandle, game: &Game) -> u64 {
    let _op = operations();
    let mut m = monitor();
    let Some(appid) = game
        .store_id
        .as_deref()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|id| *id != 0)
    else {
        return 0;
    };

    if m.sessions.iter().any(|s| {
        s.tracker.appid == appid && matches!(s.tracker.phase, Phase::Launching | Phase::Running)
    }) {
        // Already tracked. A failed duplicate dispatch must not remove the
        // original session.
        return 0;
    }
    if m.displayed.is_some_and(|token| {
        m.sessions
            .iter()
            .any(|s| s.token == token && s.tracker.appid == appid)
    }) {
        m.displayed = None;
    }
    m.sessions.retain(|s| s.tracker.appid != appid);

    m.next_token += 1;
    let token = m.next_token;
    let now = m.epoch.elapsed();
    let probe = m.probe.get_or_insert_with(Probe::new);
    probe.add_game(appid, game.install_dir.clone());
    m.sessions.push(Tracked {
        token,
        game_id: game.id.clone(),
        title: game.title.clone(),
        tracker: SessionTracker::new(appid, now),
    });
    if !m.thread_running {
        m.thread_running = true;
        let app = app.clone();
        std::thread::spawn(move || run(app));
    }
    token
}

pub(super) fn cancel(token: u64) {
    if token != 0 {
        monitor().sessions.retain(|s| s.token != token);
    }
}

fn set_displayed(app: &tauri::AppHandle, m: &mut Monitor, index: usize) {
    let st = app.state::<AppState>();
    let s = &m.sessions[index];
    let info = RunningGame {
        id: s.game_id.clone(),
        title: s.title.clone(),
        pid: s.tracker.pids.first().copied().unwrap_or(0),
        started_at: now_unix(),
        session: format!("omniplay-steam-{}-{}", std::process::id(), s.token),
    };
    if let Ok(mut rg) = st.running_game.lock() {
        *rg = Some(info.clone());
    }
    m.displayed = Some(s.token);
    let _ = app.emit("game-started", info);
}

fn end_displayed(app: &tauri::AppHandle, m: &mut Monitor, index: usize, played: Duration) {
    let st = app.state::<AppState>();
    let token = m.sessions[index].token;
    let game_id = m.sessions[index].game_id.clone();
    let title = m.sessions[index].title.clone();
    let secs = played.as_secs();
    let minutes = if secs >= 30 { secs.div_ceil(60) } else { 0 };

    if minutes > 0 {
        let mut pt = PlaytimeStore::load(omniplay_core::config_dir().join("playtime.json"));
        pt.record_session(&game_id, minutes, now_unix());
        let _ = pt.save();
    }
    // Session history for the Stats page (sessions under 30 seconds are ignored).
    let ended = now_unix();
    let _ = omniplay_core::sessions::record_session(
        &game_id,
        "steam",
        &title,
        ended.saturating_sub(secs),
        ended,
    );

    let mut other_remaining: Option<usize> = None;
    let was_displayed = m.displayed == Some(token);
    if was_displayed {
        m.displayed = None;
        other_remaining = m
            .sessions
            .iter()
            .rposition(|s| s.token != token && s.tracker.phase == Phase::Running);
        if let Ok(mut rg) = st.running_game.lock() {
            if rg.as_ref().is_some_and(|r| r.id == game_id) {
                *rg = None;
            }
        }
    }
    let _ = app.emit(
        "game-exited",
        GameExitedEvent {
            id: game_id,
            title,
            minutes,
            error: None,
        },
    );
    if was_displayed {
        if let Some(i) = other_remaining {
            set_displayed(app, m, i);
        }
    } else {
        // Another game remains active; restore the frontend's view of it.
        if let Some(current) = st.running_game.lock().ok().and_then(|r| r.clone()) {
            let _ = app.emit("game-started", current);
        }
    }
}

fn steam_downloads_active(st: &AppState) -> bool {
    let Ok(downloads) = st.downloads.lock() else {
        return true;
    };
    if downloads.is_empty() {
        return false;
    }
    let library = st.library.lock().ok();
    downloads.keys().any(|id| {
        id.starts_with("steam:")
            || library.as_ref().is_some_and(|l| {
                l.games
                    .iter()
                    .any(|g| &g.id == id && g.store == Store::Steam)
            })
    })
}

fn add_local_activity(st: &AppState, m: &Monitor, obs: &mut Observation) {
    if steam_downloads_active(st) || m.management_until.is_some_and(|t| Instant::now() < t) {
        obs.busy = true;
    }
    // A game from another store may depend on the Steam client (for example,
    // a manually added shortcut). Keep Steam open while anything is running.
    if st.running_game.lock().map(|r| r.is_some()).unwrap_or(true) {
        obs.busy = true;
    }
}

fn owned(st: &AppState) -> bool {
    let install = steam_client::detect_steam_client().is_some();
    let running = steam_client::is_steam_running();
    match st.steam_lifecycle.lock() {
        Ok(mut lc) => {
            lc.sync_observation(install, running);
            lc.started_by_omniplay()
                && matches!(
                    lc.state(),
                    steam_client::SteamClientState::RunningHidden
                        | steam_client::SteamClientState::Running
                )
        }
        Err(_) => false,
    }
}

fn run(app: tauri::AppHandle) {
    loop {
        std::thread::sleep(POLL);
        let _op = operations();
        if !tick(&app) {
            return;
        }
    }
}

/// Returns false when the monitoring thread has stopped.
fn tick(app: &tauri::AppHandle) -> bool {
    let st = app.state::<AppState>();
    let mut m = monitor();
    if m.sessions
        .iter()
        .all(|s| s.tracker.phase == Phase::Finished)
    {
        m.sessions.clear();
        m.probe = None;
        m.cooldown.clear();
        m.displayed = None;
        m.thread_running = false;
        return false;
    }
    let now = m.epoch.elapsed();
    let need_pids = m
        .sessions
        .iter()
        .any(|s| s.tracker.phase != Phase::Grace && s.tracker.pids.is_empty());
    let Some(mut obs) = m.probe.as_mut().map(|p| p.observe(now, false, need_pids)) else {
        return true;
    };

    for i in 0..m.sessions.len() {
        match m.sessions[i].tracker.update(now, &obs) {
            Some(SessionChange::Started) => set_displayed(app, &mut m, i),
            Some(SessionChange::Ended { played }) => {
                end_displayed(app, &mut m, i, played);
                m.cooldown.start(now);
            }
            Some(SessionChange::Abandoned) | None => {}
        }
        if m.displayed == Some(m.sessions[i].token) {
            let pid = m.sessions[i].tracker.pids.first().copied().unwrap_or(0);
            if pid != 0 {
                if let Ok(mut rg) = st.running_game.lock() {
                    if let Some(r) = rg.as_mut() {
                        if r.id == m.sessions[i].game_id {
                            r.pid = pid;
                        }
                    }
                }
            }
        }
    }

    let in_grace = m.sessions.iter().any(|s| s.tracker.phase == Phase::Grace);
    if in_grace {
        let cfg = AppConfig::load().steam_background;
        add_local_activity(&st, &m, &mut obs);
        let ctx = ShutdownContext {
            owned_by_omniplay: owned(&st),
            launching: m
                .sessions
                .iter()
                .any(|s| matches!(s.tracker.phase, Phase::Launching | Phase::Running)),
        };
        let mut decision = m.cooldown.decide(now, &obs, &cfg, ctx);

        if decision == ShutdownDecision::Shutdown {
            // Re-read every source immediately before shutting Steam down.
            let fresh_now = m.epoch.elapsed();
            let mut fresh = m
                .probe
                .as_mut()
                .map(|p| p.observe(fresh_now, true, false))
                .unwrap_or_default();
            add_local_activity(&st, &m, &mut fresh);
            let cfg = AppConfig::load().steam_background;
            let ctx = ShutdownContext {
                owned_by_omniplay: owned(&st),
                launching: ctx.launching,
            };
            decision = m.cooldown.decide(fresh_now, &fresh, &cfg, ctx);
            if decision == ShutdownDecision::Shutdown {
                shutdown(app, &st);
            }
        }

        if matches!(
            decision,
            ShutdownDecision::Shutdown | ShutdownDecision::Leave
        ) {
            for s in &mut m.sessions {
                if s.tracker.phase == Phase::Grace {
                    s.tracker.phase = Phase::Finished;
                }
            }
            m.cooldown.clear();
        }
    }

    m.sessions.retain(|s| s.tracker.phase != Phase::Finished);
    if m.sessions.is_empty() {
        m.probe = None;
        m.cooldown.clear();
        m.displayed = None;
        m.thread_running = false;
        return false;
    }
    true
}

fn shutdown(app: &tauri::AppHandle, st: &AppState) {
    // Never issue -shutdown to a stopped client: it could start Steam again.
    if !steam_client::is_steam_running() || !owned(st) {
        return;
    }
    let Some(install) = steam_client::detect_steam_client() else {
        return;
    };
    let cmd = steam_client::shutdown_command_for(std::env::consts::OS, &install);
    let mut proc = std::process::Command::new(&cmd.program);
    proc.args(&cmd.args);
    if let Some(dir) = &cmd.working_dir {
        proc.current_dir(dir);
    }
    backends::hide_console(&mut proc);

    match proc.spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        Err(_) => return,
    }
    if let Ok(mut lc) = st.steam_lifecycle.lock() {
        lc.mark_stopping();
    }
    emit_steam_status(app, st);

    // Finish the shutdown before allowing another launch to start Steam.
    let started = Instant::now();
    while steam_client::is_steam_running() && started.elapsed() < Duration::from_secs(20) {
        std::thread::sleep(Duration::from_millis(300));
    }
    if let Ok(mut lc) = st.steam_lifecycle.lock() {
        if steam_client::is_steam_running() {
            lc.mark_ready_hidden();
        } else {
            lc.mark_stopped();
        }
    }
    emit_steam_status(app, st);
}

/// Stop the displayed Steam game. Returns None when the running game is not
/// a tracked Steam session.
pub(super) fn stop(running: &RunningGame) -> Option<Result<String, String>> {
    let mut m = monitor();
    let token = m.displayed?;
    let appid = m
        .sessions
        .iter()
        .find(|s| s.token == token && s.game_id == running.id)?
        .tracker
        .appid;
    let now = m.epoch.elapsed();
    let pids = m
        .probe
        .as_mut()
        .map(|p| p.observe(now, true, false))
        .and_then(|obs| obs.active.get(&appid).cloned())
        .unwrap_or_default();
    let pids: Vec<u32> = pids
        .into_iter()
        .filter(|pid| *pid > 1 && *pid != std::process::id())
        .collect();
    if pids.is_empty() {
        return Some(Err(format!(
            "Could not find the process for {}. Close the game directly.",
            running.title
        )));
    }

    // On Linux the list places game processes first and Steam's reaper last.
    // Terminate the game processes; fall back to all detected processes only
    // when needed.
    let mut closed = false;
    let mut last_error = None;
    for (index, pid) in pids.iter().enumerate() {
        #[cfg(unix)]
        let result = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .status();
        #[cfg(windows)]
        let result = {
            let mut cmd = std::process::Command::new("taskkill");
            cmd.args(["/PID", &pid.to_string(), "/T", "/F"]);
            backends::hide_console(&mut cmd);
            cmd.status()
        };
        match result {
            Ok(status) if status.success() => {
                closed = true;
                // Windows terminates the whole process tree.
                if cfg!(windows) && index == 0 {
                    break;
                }
            }
            Ok(_) => {}
            Err(e) => last_error = Some(e.to_string()),
        }
    }
    if closed {
        Some(Ok(format!("Closing {}…", running.title)))
    } else {
        Some(Err(format!(
            "Could not close {} ({}).",
            running.title,
            last_error.unwrap_or_else(|| "process may have already exited".into())
        )))
    }
}
