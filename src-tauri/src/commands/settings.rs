use crate::apply::apply_settings;
use crate::database::{self, log_event};
use crate::error::{AppError, AppResult};
use crate::events::{build_snapshot, notify};
use crate::filesystem;
use crate::models::{
    AppInfo, AppSnapshot, BrowserConfig, BrowserEvent, Category, CategoryInput, MaintenanceReport,
    NetSample, NetworkDiagnostics, Schedule, ScheduleInput, StatsSummary,
};
use crate::settings::{generate_token, Settings};
use crate::state::AppState;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{Emitter, State};
use tauri_plugin_opener::OpenerExt;

// ───────────────────────────── Settings ─────────────────────────────

#[tauri::command]
pub async fn get_settings(state: State<'_, Arc<AppState>>) -> AppResult<Settings> {
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn update_settings(
    state: State<'_, Arc<AppState>>,
    mut settings: Settings,
) -> AppResult<Settings> {
    // Empty proxy password means "keep the stored one".
    if settings.proxy_password.is_empty() {
        settings.proxy_password = state.settings.read().proxy_password.clone();
    }
    settings.normalize();
    apply_settings(&state, &settings).await?;
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn set_proxy_password(
    state: State<'_, Arc<AppState>>,
    password: Option<String>,
) -> AppResult<Settings> {
    let mut settings = state.settings.read().clone();
    settings.proxy_password = password.unwrap_or_default();
    settings.normalize();
    apply_settings(&state, &settings).await?;
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn set_queue_mode(
    state: State<'_, Arc<AppState>>,
    mode: String,
) -> AppResult<Settings> {
    if !matches!(mode.as_str(), "parallel" | "sequential") {
        return Err(AppError::invalid("Queue mode must be 'parallel' or 'sequential'"));
    }
    let mut settings = state.settings.read().clone();
    settings.queue_mode = mode;
    settings.normalize();
    apply_settings(&state, &settings).await?;
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn set_max_active_downloads(
    state: State<'_, Arc<AppState>>,
    max: u32,
) -> AppResult<Settings> {
    let mut settings = state.settings.read().clone();
    settings.max_active_downloads = max.clamp(1, 20);
    settings.normalize();
    apply_settings(&state, &settings).await?;
    Ok(state.settings.read().clone())
}

#[tauri::command]
pub async fn set_global_limits(
    state: State<'_, Arc<AppState>>,
    down_kbps: u64,
    up_kbps: u64,
) -> AppResult<Settings> {
    let mut settings = state.settings.read().clone();
    settings.global_down_limit_kbps = down_kbps.min(10_000_000);
    settings.global_up_limit_kbps = up_kbps.min(10_000_000);
    settings.normalize();
    apply_settings(&state, &settings).await?;
    Ok(state.settings.read().clone())
}

// ───────────────────────────── Categories ─────────────────────────────

#[tauri::command]
pub async fn list_categories(state: State<'_, Arc<AppState>>) -> AppResult<Vec<Category>> {
    database::list_categories(&state.db).await
}

#[tauri::command]
pub async fn create_category(
    state: State<'_, Arc<AppState>>,
    input: CategoryInput,
) -> AppResult<Category> {
    database::create_category(&state.db, input).await
}

#[tauri::command]
pub async fn update_category(
    state: State<'_, Arc<AppState>>,
    id: String,
    input: CategoryInput,
) -> AppResult<Category> {
    database::update_category(&state.db, &id, input).await
}

#[tauri::command]
pub async fn delete_category(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    database::delete_category(&state.db, &id).await
}

// ───────────────────────────── Schedules ─────────────────────────────

const ACTIONS: &[&str] = &[
    "start_queue",
    "pause_all",
    "retry_failed",
    "add_download",
    "set_bandwidth",
    "shutdown",
];

#[tauri::command]
pub async fn list_schedules(state: State<'_, Arc<AppState>>) -> AppResult<Vec<Schedule>> {
    Ok(state.scheduler.list().await)
}

#[tauri::command]
pub async fn save_schedule(
    state: State<'_, Arc<AppState>>,
    input: ScheduleInput,
) -> AppResult<Schedule> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.len() > 80 {
        return Err(AppError::invalid("Schedule name must be 1–80 characters"));
    }
    let action = input.action.trim().to_string();
    if !ACTIONS.contains(&action.as_str()) {
        return Err(AppError::invalid(format!("Unknown schedule action '{action}'")));
    }
    let run_at = input.run_at.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    let time_of_day = input.time_of_day.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if run_at.is_none() && time_of_day.is_none() {
        return Err(AppError::invalid("Set either a one-time date/time or a daily time"));
    }
    if let Some(t) = &time_of_day {
        let mut parts = t.split(':');
        let h: u32 = parts.next().and_then(|v| v.trim().parse().ok()).unwrap_or(99);
        let m: u32 = parts.next().and_then(|v| v.trim().parse().ok()).unwrap_or(99);
        if h >= 24 || m >= 60 || parts.next().is_some() {
            return Err(AppError::invalid("Time must use 24-hour HH:MM format"));
        }
    }
    if let Some(days) = input.days.as_deref().filter(|d| !d.trim().is_empty()) {
        for part in days.split(',') {
            match part.trim().parse::<u32>() {
                Ok(d) if d <= 6 => {}
                _ => return Err(AppError::invalid("Days must be weekday numbers 0–6 separated by commas")),
            }
        }
    }
    let url = input.url.map(|u| u.trim().to_string()).filter(|u| !u.is_empty());
    if action == "add_download" {
        let u = url.as_deref().ok_or_else(|| AppError::invalid("The add_download action needs a URL"))?;
        crate::security::validate_download_url(u, true)?;
    }
    let dest_dir = input.dest_dir.map(|d| d.trim().to_string()).filter(|d| !d.is_empty());
    if action == "set_bandwidth" {
        if input.down_kbps.unwrap_or(0) < 0 || input.up_kbps.unwrap_or(0) < 0 {
            return Err(AppError::invalid("Bandwidth limits cannot be negative"));
        }
    }
    let enabled = input.enabled.unwrap_or(true);
    let now = chrono::Utc::now().to_rfc3339();

    if let Some(id) = input.id.as_deref().filter(|i| !i.is_empty()) {
        let exists: Option<String> = sqlx::query_scalar("SELECT id FROM schedules WHERE id = ?")
            .bind(id)
            .fetch_optional(&state.db)
            .await?;
        if exists.is_none() {
            return Err(AppError::not_found("Schedule not found"));
        }
        sqlx::query(
            "UPDATE schedules SET name=?, enabled=?, action=?, run_at=?, time_of_day=?, days=?, download_id=?, \
             url=?, dest_dir=?, down_kbps=?, up_kbps=?, last_run=NULL WHERE id=?",
        )
        .bind(&name)
        .bind(enabled)
        .bind(&action)
        .bind(&run_at)
        .bind(&time_of_day)
        .bind(input.days.as_deref().map(str::trim).filter(|d| !d.is_empty()))
        .bind(input.download_id.as_deref().filter(|d| !d.is_empty()))
        .bind(&url)
        .bind(&dest_dir)
        .bind(input.down_kbps.filter(|v| *v >= 0))
        .bind(input.up_kbps.filter(|v| *v >= 0))
        .bind(id)
        .execute(&state.db)
        .await?;
        return get_schedule(&state, id).await;
    }

    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        "INSERT INTO schedules(id, name, enabled, action, run_at, time_of_day, days, download_id, url, dest_dir, \
         down_kbps, up_kbps, created_at) VALUES(?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(enabled)
    .bind(&action)
    .bind(&run_at)
    .bind(&time_of_day)
    .bind(input.days.as_deref().map(str::trim).filter(|d| !d.is_empty()))
    .bind(input.download_id.as_deref().filter(|d| !d.is_empty()))
    .bind(&url)
    .bind(&dest_dir)
    .bind(input.down_kbps.filter(|v| *v >= 0))
    .bind(input.up_kbps.filter(|v| *v >= 0))
    .bind(&now)
    .execute(&state.db)
    .await?;
    get_schedule(&state, &id).await
}

async fn get_schedule(state: &Arc<AppState>, id: &str) -> AppResult<Schedule> {
    sqlx::query_as::<_, Schedule>("SELECT * FROM schedules WHERE id = ?")
        .bind(id)
        .fetch_optional(&state.db)
        .await?
        .ok_or_else(|| AppError::not_found("Schedule not found"))
}

#[tauri::command]
pub async fn delete_schedule(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    let res = sqlx::query("DELETE FROM schedules WHERE id = ?")
        .bind(&id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found("Schedule not found"));
    }
    Ok(())
}

#[tauri::command]
pub async fn toggle_schedule(
    state: State<'_, Arc<AppState>>,
    id: String,
    enabled: bool,
) -> AppResult<Schedule> {
    let res = sqlx::query("UPDATE schedules SET enabled = ? WHERE id = ?")
        .bind(enabled)
        .bind(&id)
        .execute(&state.db)
        .await?;
    if res.rows_affected() == 0 {
        return Err(AppError::not_found("Schedule not found"));
    }
    get_schedule(&state, &id).await
}

// ───────────────────────────── Shutdown ─────────────────────────────

#[tauri::command]
pub async fn arm_auto_shutdown(state: State<'_, Arc<AppState>>, armed: bool) -> AppResult<bool> {
    state.shutdown_armed.store(armed, Ordering::Relaxed);
    state.shutdown_prompted.store(false, Ordering::Relaxed);
    *state.shutdown_deadline.lock() = None;
    let _ = state.app.emit("fm://shutdown-cancelled", ());
    Ok(armed)
}

#[tauri::command]
pub async fn confirm_shutdown(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    if !state.shutdown_armed.load(Ordering::Relaxed) {
        return Err(AppError::invalid("Auto-shutdown is not armed"));
    }
    let msg = crate::system::system_shutdown(60)?;
    state.shutdown_armed.store(false, Ordering::Relaxed);
    state.shutdown_prompted.store(false, Ordering::Relaxed);
    *state.shutdown_deadline.lock() = None;
    let _ = log_event(&state.db, None, None, "shutdown-scheduled", Some(&msg)).await;
    notify(&state.app, "info", "Shutdown scheduled", &msg, None);
    Ok(msg)
}

#[tauri::command]
pub async fn cancel_shutdown(state: State<'_, Arc<AppState>>) -> AppResult<String> {
    state.shutdown_armed.store(false, Ordering::Relaxed);
    state.shutdown_prompted.store(false, Ordering::Relaxed);
    *state.shutdown_deadline.lock() = None;
    let _ = state.app.emit("fm://shutdown-cancelled", ());
    match crate::system::cancel_shutdown() {
        Ok(msg) => Ok(msg),
        Err(_) => Ok("Auto-shutdown disarmed".into()),
    }
}

// ───────────────────────────── Browser bridge ─────────────────────────────

#[tauri::command]
pub async fn get_browser_config(state: State<'_, Arc<AppState>>) -> AppResult<BrowserConfig> {
    Ok(state.browser.config(&state))
}

#[tauri::command]
pub async fn rotate_browser_token(state: State<'_, Arc<AppState>>) -> AppResult<BrowserConfig> {
    let mut settings = state.settings.read().clone();
    settings.browser_token = generate_token();
    apply_settings(&state, &settings).await?;
    Ok(state.browser.config(&state))
}

#[tauri::command]
pub async fn restart_browser_bridge(state: State<'_, Arc<AppState>>) -> AppResult<BrowserConfig> {
    state.browser.start(state.inner().clone()).await?;
    Ok(state.browser.config(&state))
}

#[tauri::command]
pub async fn get_browser_events(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
) -> AppResult<Vec<BrowserEvent>> {
    let rows = sqlx::query_as::<_, BrowserEvent>(
        "SELECT * FROM browser_events ORDER BY id DESC LIMIT ?",
    )
    .bind(limit.unwrap_or(100).clamp(1, 500))
    .fetch_all(&state.db)
    .await?;
    Ok(rows)
}

// ───────────────────────────── Network ─────────────────────────────

#[tauri::command]
pub async fn get_network_history(
    state: State<'_, Arc<AppState>>,
    limit: Option<usize>,
) -> AppResult<Vec<NetSample>> {
    let history = state.monitor.history();
    let n = limit.unwrap_or(history.len()).min(history.len());
    Ok(history[history.len() - n..].to_vec())
}

#[tauri::command]
pub async fn clear_network_stats(state: State<'_, Arc<AppState>>) -> AppResult<u64> {
    let res = sqlx::query("DELETE FROM network_statistics")
        .execute(&state.db)
        .await?;
    Ok(res.rows_affected())
}

#[tauri::command]
pub async fn get_network_diagnostics(
    state: State<'_, Arc<AppState>>,
) -> AppResult<NetworkDiagnostics> {
    let settings = state.settings.read().clone();
    let mut diag = NetworkDiagnostics {
        dns_ok: false,
        dns_ms: 0,
        tcp_ok: false,
        tcp_ms: 0,
        proxy_configured: settings.proxy_mode != "off" && !settings.proxy_host.trim().is_empty(),
        proxy_reachable: None,
        ip_version: settings.ip_version.clone(),
        local_addresses: Vec::new(),
        public_ip: None,
        error: None,
    };

    // Local address (no packets are sent by connect on UDP).
    if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
        if sock.connect("8.8.8.8:80").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                diag.local_addresses.push(addr.ip().to_string());
            }
        }
    }
    if let Ok(sock) = std::net::UdpSocket::bind("[::]:0") {
        if sock.connect("[2001:4860:4860::8888]:53").is_ok() {
            if let Ok(addr) = sock.local_addr() {
                let ip = addr.ip().to_string();
                if !diag.local_addresses.contains(&ip) {
                    diag.local_addresses.push(ip);
                }
            }
        }
    }

    // DNS resolution timing.
    let t0 = Instant::now();
    match tokio::time::timeout(
        Duration::from_secs(6),
        tokio::net::lookup_host(("example.com", 443)),
    )
    .await
    {
        Ok(Ok(mut addrs)) => {
            diag.dns_ok = addrs.next().is_some();
            diag.dns_ms = t0.elapsed().as_millis() as u64;
        }
        Ok(Err(e)) => diag.error = Some(format!("DNS lookup failed: {e}")),
        Err(_) => diag.error = Some("DNS lookup timed out".into()),
    }

    // TCP reachability timing (Cloudflare 1.1.1.1:443).
    let t1 = Instant::now();
    match tokio::time::timeout(
        Duration::from_secs(6),
        tokio::net::TcpStream::connect("1.1.1.1:443"),
    )
    .await
    {
        Ok(Ok(_)) => {
            diag.tcp_ok = true;
            diag.tcp_ms = t1.elapsed().as_millis() as u64;
        }
        Ok(Err(e)) => {
            if diag.error.is_none() {
                diag.error = Some(format!("TCP connectivity test failed: {e}"));
            }
        }
        Err(_) => {
            if diag.error.is_none() {
                diag.error = Some("TCP connectivity test timed out".into());
            }
        }
    }

    // Proxy reachability.
    if diag.proxy_configured {
        let host = settings.proxy_host.trim().to_string();
        let port = settings.proxy_port;
        let ok = tokio::time::timeout(
            Duration::from_secs(5),
            tokio::net::TcpStream::connect((host.as_str(), port)),
        )
        .await
        .map(|r| r.is_ok())
        .unwrap_or(false);
        diag.proxy_reachable = Some(ok);
    }

    // Public IP through the configured client (proxy aware).
    let client = state.http.client.read().clone();
    if let Ok(res) = client
        .get("https://api.ipify.org?format=json")
        .timeout(Duration::from_secs(6))
        .send()
        .await
    {
        if let Ok(v) = res.json::<serde_json::Value>().await {
            diag.public_ip = v.get("ip").and_then(|i| i.as_str()).map(String::from);
        }
    }
    Ok(diag)
}

// ───────────────────────────── Snapshot / info ─────────────────────────────

#[tauri::command]
pub async fn get_snapshot(state: State<'_, Arc<AppState>>) -> AppResult<AppSnapshot> {
    Ok(build_snapshot(&state).await)
}

#[tauri::command]
pub async fn get_stats(state: State<'_, Arc<AppState>>) -> AppResult<StatsSummary> {
    Ok(build_snapshot(&state).await.stats)
}

#[tauri::command]
pub async fn get_app_info(state: State<'_, Arc<AppState>>) -> AppResult<AppInfo> {
    let s = state.settings.read().clone();
    let db_path = state.data_dir.join("fastmanager.db");
    let db_size = filesystem::file_size(&db_path);
    let listen_port = state.torrents.listen_port().await;
    Ok(AppInfo {
        name: "FastManager".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        tagline: "Desktop download manager.".into(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        database_path: db_path.to_string_lossy().to_string(),
        database_size: db_size,
        default_download_dir: s.default_download_dir.clone(),
        default_torrent_dir: s.default_torrent_dir.clone(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        browser_api_url: format!("http://127.0.0.1:{}", if state.browser.is_running() { state.browser.port() } else { s.browser_port }),
        browser_token: s.browser_token.clone(),
        browser_running: state.browser.is_running(),
        torrent_listen_port: listen_port,
        dht_enabled: s.enable_dht,
    })
}

// ───────────────────────────── Maintenance ─────────────────────────────

#[tauri::command]
pub async fn run_maintenance(
    state: State<'_, Arc<AppState>>,
    action: String,
) -> AppResult<MaintenanceReport> {
    let mut report = MaintenanceReport {
        action: action.clone(),
        detail: String::new(),
        freed_bytes: 0,
        removed_rows: 0,
    };
    match action.as_str() {
        "vacuum" => {
            let db_path = state.data_dir.join("fastmanager.db");
            let before = filesystem::file_size(&db_path);
            sqlx::query("VACUUM").execute(&state.db).await?;
            let after = filesystem::file_size(&db_path);
            report.freed_bytes = before.saturating_sub(after);
            report.detail = format!(
                "Database compacted: {} → {}",
                crate::engines::http::human_bytes(before),
                crate::engines::http::human_bytes(after)
            );
        }
        "prune_history" => {
            report.removed_rows = database::prune_history(&state.db, 2000).await?;
            report.detail = format!("Removed {} old history entries", report.removed_rows);
        }
        "clear_history" => {
            let res = sqlx::query("DELETE FROM download_history").execute(&state.db).await?;
            report.removed_rows = res.rows_affected();
            report.detail = format!("Cleared {} history entries", report.removed_rows);
        }
        "clear_completed" => {
            let ids: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM downloads WHERE status = 'completed'",
            )
            .fetch_all(&state.db)
            .await?;
            for id in &ids {
                let _ = state.http.delete(id, false).await;
            }
            let torrents = state.torrents.list_views().await.unwrap_or_default();
            let mut t_count = 0u64;
            for t in torrents {
                if t.torrent.completed_at.is_some() {
                    if state.torrents.remove(&t.torrent.id, false).await.is_ok() {
                        t_count += 1;
                    }
                }
            }
            report.removed_rows = ids.len() as u64 + t_count;
            report.detail = format!(
                "Removed {} completed download records and {} torrent entries (files kept)",
                ids.len(),
                t_count
            );
        }
        "clear_network_stats" => {
            let res = sqlx::query("DELETE FROM network_statistics").execute(&state.db).await?;
            report.removed_rows = res.rows_affected();
            report.detail = format!("Removed {} network statistic rows", report.removed_rows);
        }
        "clear_browser_events" => {
            let res = sqlx::query("DELETE FROM browser_events").execute(&state.db).await?;
            report.removed_rows = res.rows_affected();
            report.detail = format!("Removed {} browser event rows", report.removed_rows);
        }
        "clear_temp" => {
            let mut freed = 0u64;
            let mut removed = 0u64;
            let mut dirs: Vec<PathBuf> = vec![PathBuf::from(&state.settings.read().default_download_dir)];
            let temp_dir = state.settings.read().temp_dir.clone();
            if !temp_dir.trim().is_empty() {
                dirs.push(PathBuf::from(temp_dir));
            }
            for dir in dirs {
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for entry in rd.flatten() {
                        let p = entry.path();
                        if p.is_file() {
                            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            if name.ends_with(".part") && (name.starts_with(".fm-") || name.starts_with("fm-")) {
                                // Only remove parts that no running task owns.
                                let in_use = sqlx::query_scalar::<_, i64>(
                                    "SELECT COUNT(*) FROM downloads WHERE temp_path = ? AND status = 'downloading'",
                                )
                                .bind(p.to_string_lossy().to_string())
                                .fetch_one(&state.db)
                                .await
                                .unwrap_or(0)
                                    > 0;
                                if !in_use {
                                    freed += filesystem::remove_file_if_exists(&p);
                                    removed += 1;
                                }
                            }
                        }
                    }
                }
            }
            report.freed_bytes = freed;
            report.removed_rows = removed;
            report.detail = format!(
                "Removed {} temporary part file(s), freeing {}",
                removed,
                crate::engines::http::human_bytes(freed)
            );
        }
        other => return Err(AppError::invalid(format!("Unknown maintenance action '{other}'"))),
    }
    Ok(report)
}

/// Opens an http(s) URL in the system's default browser (for example a Google
/// Maps pin link generated from peer coordinates). Other schemes are rejected.
#[tauri::command]
pub async fn open_external_url(state: State<'_, Arc<AppState>>, url: String) -> AppResult<()> {
    let parsed = crate::security::validate_page_url(&url)?;
    state
        .app
        .opener()
        .open_url(parsed.to_string(), None::<&str>)
        .map_err(|e| AppError::msg(e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub async fn open_folder(state: State<'_, Arc<AppState>>, path: Option<String>) -> AppResult<()> {
    let target = match path.filter(|p| !p.trim().is_empty()) {
        Some(p) => PathBuf::from(p),
        None => PathBuf::from(&state.settings.read().default_download_dir),
    };
    let dir = if target.exists() {
        target
    } else if Path::new(&target.to_string_lossy().to_string()).exists() {
        target
    } else {
        return Err(AppError::not_found(format!("Folder does not exist: {}", target.display())));
    };
    std::fs::create_dir_all(&dir).ok();
    state
        .app
        .opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::msg(e.to_string()))?;
    Ok(())
}
