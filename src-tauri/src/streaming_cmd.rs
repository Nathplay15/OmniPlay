//! Tauri commands for local PC -> handheld game streaming (Moonlight client
//! + Sunshine host).

use omniplay_core::config::AppConfig;
use omniplay_core::streaming::{
    self, MoonlightDetection, StreamApp, StreamHost, StreamQuality, StreamingStore,
    SunshineDetection, SunshineExportEntry, SunshineExportReport,
};
use serde::{Deserialize, Serialize};
use std::net::UdpSocket;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tauri::State;

#[derive(Serialize)]
pub struct StreamingOverview {
    pub moonlight: MoonlightDetection,
    pub sunshine: SunshineDetection,
    pub hosts: Vec<StreamHost>,
    pub all_apps: Vec<StreamApp>,
    pub sunshine_apps_json_override: Option<String>,
}

#[derive(Deserialize)]
pub struct StreamHostInput {
    pub id: Option<String>,
    pub name: String,
    pub address: String,
    pub mac: Option<String>,
    #[serde(default)]
    pub quality: StreamQuality,
    pub resolution: Option<String>,
    pub fps: Option<u32>,
    pub bitrate_kbps: Option<u32>,
    #[serde(default = "default_true")]
    pub fullscreen: bool,
    #[serde(default)]
    pub audio_on_host: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Serialize)]
pub struct PairHostResponse {
    pub host_id: String,
    pub pin: String,
    pub already_paired: bool,
    pub paired: bool,
    pub message: String,
    pub overview: StreamingOverview,
}

#[derive(Serialize)]
pub struct ListHostAppsResponse {
    pub host_id: String,
    pub apps: Vec<StreamApp>,
    pub unpaired: bool,
    pub error: Option<String>,
    pub overview: StreamingOverview,
}

#[derive(Serialize)]
pub struct SunshinePreview {
    pub apps_json_path: Option<String>,
    pub apps_json_exists: bool,
    pub existing_user_apps: usize,
    pub entries_to_export: Vec<SunshineExportEntry>,
    pub total_after_export: usize,
}

fn load_store_with_migration() -> StreamingStore {
    let path = StreamingStore::default_path();
    let mut store = StreamingStore::load(&path);
    let cfg = AppConfig::load();
    if store.migrate_legacy_host(cfg.moonlight_host.as_deref(), cfg.moonlight_mac.as_deref()) {
        let _ = store.save(&path);
    }
    store
}

fn build_overview(store: &StreamingStore) -> StreamingOverview {
    let moonlight = streaming::detect_moonlight();
    let sunshine = streaming::detect_sunshine(store.sunshine_apps_json_override.as_deref());
    let all_apps = store.all_apps();
    StreamingOverview {
        moonlight,
        sunshine,
        hosts: store.hosts.clone(),
        all_apps,
        sunshine_apps_json_override: store.sunshine_apps_json_override.clone(),
    }
}

/// Run a child command with a wall-clock timeout so offline hosts never hang.
fn run_with_timeout(
    program: &str,
    args: &[String],
    timeout: Duration,
) -> Result<(String, String, bool), String> {
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Could not start {program}: {e}"))?;

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => {
                let output = child.wait_with_output().map_err(|e| e.to_string())?;
                return Ok((
                    String::from_utf8_lossy(&output.stdout).to_string(),
                    String::from_utf8_lossy(&output.stderr).to_string(),
                    output.status.success(),
                ));
            }
            Ok(None) => {
                if start.elapsed() >= timeout {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(format!(
                        "Timed out after {}s waiting for Moonlight. Make sure the host PC is awake and Sunshine is running.",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(Duration::from_millis(120));
            }
            Err(e) => return Err(e.to_string()),
        }
    }
}

#[tauri::command]
pub fn streaming_overview() -> StreamingOverview {
    let store = load_store_with_migration();
    build_overview(&store)
}

#[tauri::command]
pub fn streaming_generate_pin() -> String {
    streaming::generate_pair_pin()
}

#[tauri::command]
pub fn streaming_save_host(host: StreamHostInput) -> Result<StreamingOverview, String> {
    let address = streaming::validate_host_address(&host.address)?;
    let name = host.name.trim();
    let display_name = if name.is_empty() {
        address.clone()
    } else {
        name.chars().take(60).collect()
    };

    let mac = host
        .mac
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if let Some(ref m) = mac {
        if streaming::wake_on_lan_packet(m).is_none() {
            return Err("Invalid MAC address (use AA:BB:CC:DD:EE:FF).".into());
        }
    }

    let mut store = load_store_with_migration();
    let path = StreamingStore::default_path();

    if let Some(ref id) = host.id {
        if let Some(existing) = store.hosts.iter_mut().find(|h| &h.id == id) {
            let address_changed = !existing.address.eq_ignore_ascii_case(&address);
            existing.name = display_name.clone();
            existing.address = address.clone();
            existing.mac = mac.clone();
            existing.quality = host.quality;
            existing.resolution = host.resolution.filter(|s| !s.trim().is_empty());
            existing.fps = host.fps.map(|f| f.clamp(30, 240));
            existing.bitrate_kbps = host.bitrate_kbps.map(|b| b.clamp(1_000, 150_000));
            existing.fullscreen = host.fullscreen;
            existing.audio_on_host = host.audio_on_host;
            if address_changed {
                existing.paired = false;
                existing.apps.clear();
            } else {
                for app in &mut existing.apps {
                    app.host_name = display_name.clone();
                    app.host_address = address.clone();
                }
            }
        } else {
            return Err("Unknown streaming host.".into());
        }
    } else {
        let id = streaming::make_host_id(&display_name, &store.hosts);
        store.hosts.push(StreamHost {
            id,
            name: display_name,
            address: address.clone(),
            mac: mac.clone(),
            quality: host.quality,
            resolution: host.resolution.filter(|s| !s.trim().is_empty()),
            fps: host.fps.map(|f| f.clamp(30, 240)),
            bitrate_kbps: host.bitrate_kbps.map(|b| b.clamp(1_000, 150_000)),
            fullscreen: host.fullscreen,
            audio_on_host: host.audio_on_host,
            paired: false,
            apps: Vec::new(),
            last_refreshed_unix: None,
        });
    }

    store.save(&path)?;

    // Keep legacy config fields synced with the primary host.
    if let Some(first) = store.hosts.first() {
        let mut cfg = AppConfig::load();
        cfg.moonlight_host = Some(first.address.clone());
        cfg.moonlight_mac = first.mac.clone();
        let _ = cfg.save();
    }

    Ok(build_overview(&store))
}

#[tauri::command]
pub fn streaming_delete_host(host_id: String) -> Result<StreamingOverview, String> {
    let mut store = load_store_with_migration();
    let before = store.hosts.len();
    store.hosts.retain(|h| h.id != host_id);
    if store.hosts.len() == before {
        return Err("Unknown streaming host.".into());
    }
    store.save(&StreamingStore::default_path())?;
    Ok(build_overview(&store))
}

#[tauri::command]
pub async fn streaming_pair_host(
    host_id: String,
    pin: Option<String>,
) -> Result<PairHostResponse, String> {
    let store = load_store_with_migration();
    let host = store
        .hosts
        .iter()
        .find(|h| h.id == host_id)
        .cloned()
        .ok_or_else(|| "Unknown streaming host.".to_string())?;
    let det = streaming::detect_moonlight();
    let program = det.command.clone().ok_or_else(|| {
        format!(
            "Moonlight is not installed. Download Moonlight Qt from {}",
            det.download_url
        )
    })?;
    let pin_str = match pin {
        Some(p) if !p.trim().is_empty() => streaming::validate_pair_pin(&p)?,
        _ => streaming::generate_pair_pin(),
    };
    let args = streaming::build_pair_args(&det, &host.address, Some(&pin_str))?;

    let (stdout, stderr, ok) = tauri::async_runtime::spawn_blocking(move || {
        run_with_timeout(&program, &args, Duration::from_secs(90))
    })
    .await
    .map_err(|e| e.to_string())??;

    let parsed = streaming::parse_pair_output(&stdout, &stderr, ok);

    let mut store = load_store_with_migration();
    if parsed.paired {
        if let Some(h) = store.hosts.iter_mut().find(|h| h.id == host_id) {
            h.paired = true;
        }
        let _ = store.save(&StreamingStore::default_path());
    }

    Ok(PairHostResponse {
        host_id,
        pin: parsed.pin.unwrap_or(pin_str),
        already_paired: parsed.already_paired,
        paired: parsed.paired,
        message: parsed.message,
        overview: build_overview(&store),
    })
}

#[tauri::command]
pub async fn streaming_list_apps(host_id: String) -> Result<ListHostAppsResponse, String> {
    let store = load_store_with_migration();
    let host = store
        .hosts
        .iter()
        .find(|h| h.id == host_id)
        .cloned()
        .ok_or_else(|| "Unknown streaming host.".to_string())?;
    let det = streaming::detect_moonlight();
    let program = det.command.clone().ok_or_else(|| {
        format!(
            "Moonlight is not installed. Download Moonlight Qt from {}",
            det.download_url
        )
    })?;
    let args = streaming::build_list_args(&det, &host.address)?;

    let (stdout, stderr, ok) = tauri::async_runtime::spawn_blocking(move || {
        run_with_timeout(&program, &args, Duration::from_secs(35))
    })
    .await
    .map_err(|e| e.to_string())??;

    let parsed = streaming::parse_list_apps_output(&stdout, &stderr, ok);

    let mut store = load_store_with_migration();
    let mut mapped_apps = Vec::new();
    if parsed.error.is_none() {
        for app_name in parsed.apps {
            mapped_apps.push(StreamApp {
                name: app_name,
                host_id: host.id.clone(),
                host_name: host.name.clone(),
                host_address: host.address.clone(),
            });
        }
        if let Some(h) = store.hosts.iter_mut().find(|h| h.id == host_id) {
            h.paired = true;
            h.apps = mapped_apps.clone();
            h.last_refreshed_unix = Some(streaming::unix_now());
        }
        let _ = store.save(&StreamingStore::default_path());
    } else if parsed.unpaired {
        if let Some(h) = store.hosts.iter_mut().find(|h| h.id == host_id) {
            h.paired = false;
        }
        let _ = store.save(&StreamingStore::default_path());
    }

    Ok(ListHostAppsResponse {
        host_id,
        apps: mapped_apps,
        unpaired: parsed.unpaired,
        error: parsed.error,
        overview: build_overview(&store),
    })
}

#[tauri::command]
pub fn streaming_launch(host_id: String, app_name: String) -> Result<String, String> {
    let store = load_store_with_migration();
    let host = store
        .hosts
        .iter()
        .find(|h| h.id == host_id)
        .cloned()
        .ok_or_else(|| "Unknown streaming host.".to_string())?;
    let det = streaming::detect_moonlight();
    let program = det.command.clone().ok_or_else(|| {
        format!(
            "Moonlight is not installed. Download Moonlight Qt from {}",
            det.download_url
        )
    })?;
    let args = streaming::build_stream_args(&det, &host, &app_name)?;
    Command::new(&program)
        .args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not launch Moonlight ({program}): {e}"))?;
    Ok(format!("Streaming {app_name} from {}…", host.name))
}

#[tauri::command]
pub fn streaming_wake_host(host_id: String) -> Result<String, String> {
    let store = load_store_with_migration();
    let host = store
        .hosts
        .iter()
        .find(|h| h.id == host_id)
        .ok_or_else(|| "Unknown streaming host.".to_string())?;
    let mac = host
        .mac
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No MAC address configured for this host.".to_string())?;
    let packet = streaming::wake_on_lan_packet(mac)
        .ok_or_else(|| "Invalid MAC address (use AA:BB:CC:DD:EE:FF).".to_string())?;
    let socket = UdpSocket::bind("0.0.0.0:0").map_err(|e| e.to_string())?;
    socket.set_broadcast(true).map_err(|e| e.to_string())?;
    socket
        .send_to(&packet, "255.255.255.255:9")
        .map_err(|e| e.to_string())?;
    Ok(format!("Wake-on-LAN packet sent to {} ({mac}).", host.name))
}

fn collect_sunshine_entries(
    state: &State<'_, crate::AppState>,
    include_omniplay: bool,
) -> Vec<SunshineExportEntry> {
    let mut entries = Vec::new();
    if include_omniplay {
        if let Ok(exe) = std::env::current_exe() {
            entries.push(streaming::omniplay_big_picture_sunshine_entry(&exe));
        }
    }
    let games = state
        .library
        .lock()
        .map(|lib| lib.games.clone())
        .unwrap_or_default();
    for game in &games {
        if let Some(entry) = streaming::game_to_sunshine_entry(game) {
            entries.push(entry);
        }
    }
    entries
}

#[tauri::command]
pub fn streaming_sunshine_preview(
    include_omniplay: bool,
    apps_json_override: Option<String>,
    state: State<'_, crate::AppState>,
) -> Result<SunshinePreview, String> {
    let store = load_store_with_migration();
    let effective_override = apps_json_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(store.sunshine_apps_json_override.as_deref());
    let det = streaming::detect_sunshine(effective_override);
    let entries = collect_sunshine_entries(&state, include_omniplay);

    let existing_raw = det
        .apps_json_path
        .as_ref()
        .map(PathBuf::from)
        .filter(|p| p.is_file())
        .and_then(|p| std::fs::read_to_string(p).ok());

    let (_, exported_count, preserved_count, total_count) =
        streaming::merge_sunshine_apps_json(existing_raw.as_deref(), &entries)?;

    let entries_to_export = entries.into_iter().take(exported_count.max(1)).collect();

    Ok(SunshinePreview {
        apps_json_path: det.apps_json_path,
        apps_json_exists: det.apps_json_exists,
        existing_user_apps: preserved_count,
        entries_to_export,
        total_after_export: total_count,
    })
}

#[tauri::command]
pub fn streaming_sunshine_export(
    include_omniplay: bool,
    apps_json_override: Option<String>,
    state: State<'_, crate::AppState>,
) -> Result<SunshineExportReport, String> {
    let mut store = load_store_with_migration();
    let cleaned_override = apps_json_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(String::from);
    if cleaned_override.is_some() {
        store.sunshine_apps_json_override = cleaned_override.clone();
        let _ = store.save(&StreamingStore::default_path());
    }

    let det = streaming::detect_sunshine(store.sunshine_apps_json_override.as_deref());
    let target = det.apps_json_path.ok_or_else(|| {
        "Sunshine apps.json path was not detected. Install Sunshine or specify its apps.json path first.".to_string()
    })?;
    let entries = collect_sunshine_entries(&state, include_omniplay);
    streaming::write_sunshine_apps_json_safely(&PathBuf::from(target), &entries)
}

#[tauri::command]
pub fn streaming_sunshine_clean(
    apps_json_override: Option<String>,
) -> Result<SunshineExportReport, String> {
    let store = load_store_with_migration();
    let effective = apps_json_override
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or(store.sunshine_apps_json_override.as_deref());
    let det = streaming::detect_sunshine(effective);
    let target = det
        .apps_json_path
        .ok_or_else(|| "Sunshine apps.json path was not detected.".to_string())?;
    streaming::remove_omniplay_from_sunshine_apps_json(&PathBuf::from(target))
}
