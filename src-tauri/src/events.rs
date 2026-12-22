use crate::filesystem::disk_space;
use crate::models::{AppSnapshot, Download, NotificationPayload, StatsSummary};
use crate::network::NetworkMonitor;
use crate::state::AppState;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub const EVENT_TICK: &str = "fm://tick";
pub const EVENT_NOTIFICATION: &str = "fm://notification";
pub const EVENT_SHUTDOWN_PROMPT: &str = "fm://shutdown-prompt";
pub const EVENT_SHUTDOWN_CANCELLED: &str = "fm://shutdown-cancelled";

pub fn notify(app: &AppHandle, kind: &str, title: &str, body: &str, entity_id: Option<&str>) {
    let payload = NotificationPayload {
        kind: kind.to_string(),
        title: title.to_string(),
        body: body.to_string(),
        entity_id: entity_id.map(String::from),
        ts: chrono::Utc::now().timestamp_millis(),
    };
    let _ = app.emit(EVENT_NOTIFICATION, payload);
}

/// Decouples the engines from Tauri so they can run (and be tested) headlessly.
#[derive(Clone)]
pub struct Notifier {
    sink: Arc<dyn Fn(&str, &str, &str, Option<&str>) + Send + Sync>,
}

impl Notifier {
    pub fn from_app(app: AppHandle) -> Self {
        Self {
            sink: Arc::new(move |kind, title, body, entity| {
                notify(&app, kind, title, body, entity);
            }),
        }
    }

    pub fn from_fn<F>(f: F) -> Self
    where
        F: Fn(&str, &str, &str, Option<&str>) + Send + Sync + 'static,
    {
        Self { sink: Arc::new(f) }
    }

    pub fn noop() -> Self {
        Self {
            sink: Arc::new(|_, _, _, _| {}),
        }
    }

    pub fn send(&self, kind: &str, title: &str, body: &str, entity_id: Option<&str>) {
        (self.sink)(kind, title, body, entity_id);
    }
}

/// Builds the complete UI snapshot from the database and in-memory monitors.
pub async fn build_snapshot(state: &Arc<AppState>) -> AppSnapshot {
    let downloads: Vec<Download> = sqlx::query_as::<_, Download>(
        "SELECT * FROM downloads ORDER BY created_at DESC LIMIT 5000",
    )
    .fetch_all(&state.db)
    .await
    .unwrap_or_default();
    let torrents = state.torrents.list_views().await.unwrap_or_default();
    let history = state.monitor.history();

    let mut stats = StatsSummary::default();
    let mut http_down_speed: u64 = 0;
    for d in &downloads {
        match d.status.as_str() {
            "downloading" => {
                stats.active_downloads += 1;
                http_down_speed += d.speed.max(0) as u64;
            }
            "queued" => stats.queued_downloads += 1,
            "completed" => stats.completed_downloads += 1,
            "paused" | "stopped" => stats.paused_downloads += 1,
            "failed" => stats.failed_downloads += 1,
            _ => {}
        }
    }
    stats.total_downloaded = downloads
        .iter()
        .map(|d| d.downloaded.max(0) as u64)
        .sum::<u64>()
        + torrents
            .iter()
            .map(|t| t.torrent.downloaded.max(0) as u64)
            .sum::<u64>();
    stats.total_uploaded = torrents
        .iter()
        .map(|t| t.torrent.uploaded.max(0) as u64)
        .sum();
    let (t_down, t_up, t_seeders, t_peers) = state.torrents.torrent_totals();
    stats.download_speed = http_down_speed + t_down;
    // Upload speed comes from live torrent stats; direct downloads never upload.
    stats.upload_speed = t_up;
    stats.active_connections = state.monitor.connections();
    for t in &torrents {
        stats.torrent_total_size += t.torrent.total_size.max(0) as u64;
        stats.torrent_downloaded += t.torrent.downloaded.max(0) as u64;
        if t.torrent.completed_at.is_some() {
            stats.torrent_completed += 1;
        }
        if !t.torrent.paused
            && matches!(
                t.torrent.status.as_str(),
                "downloading" | "checking" | "metadata" | "seeding"
            )
        {
            stats.torrent_active += 1;
        }
        if t.torrent.status == "seeding" {
            stats.torrent_seeding += 1;
        }
    }
    stats.torrent_seeders = t_seeders;
    stats.torrent_peers = t_peers;
    stats.torrent_download_speed = t_down;
    stats.torrent_upload_speed = t_up;

    let dir = PathBuf::from(&state.settings.read().default_download_dir);
    let (free, total) = disk_space(&dir);
    stats.free_disk_bytes = free;
    stats.total_disk_bytes = total;
    stats.shutdown_armed = state.shutdown_armed.load(Ordering::Relaxed);
    stats.browser_running = state.browser.is_running();
    stats.browser_port = state.browser.port();
    stats.updated_at = chrono::Utc::now().timestamp_millis();

    AppSnapshot {
        downloads,
        torrents,
        history,
        stats,
    }
}

/// One-second housekeeping loop: engine ticks, rate samples, scheduler,
/// auto-shutdown orchestration and the UI snapshot event.
pub fn spawn_ticker(state: Arc<AppState>) {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut tick_no: u64 = 0;
        loop {
            interval.tick().await;
            tick_no += 1;

            let _ = state.http.tick().await;
            state.torrents.tick().await;

            let connections =
                state.http.active_connections() + state.torrents.torrent_connections();
            let sample = state.monitor.tick(connections);

            state.scheduler.tick(&state).await;

            let snapshot = build_snapshot(&state).await;

            if tick_no % 10 == 0 {
                let _ = NetworkMonitor::persist_sample(
                    &state.db,
                    &sample,
                    snapshot.stats.total_downloaded,
                    snapshot.stats.total_uploaded,
                )
                .await;
                if tick_no % 600 == 0 {
                    let _ = NetworkMonitor::prune(&state.db).await;
                }
            }

            // Auto-shutdown: once armed, prompt when every download has settled.
            // Seeding uploads do not block the prompt — only unfinished downloads do.
            if state.shutdown_armed.load(Ordering::Relaxed) {
                let downloading_torrents = (snapshot.stats.torrent_active
                    - snapshot.stats.torrent_seeding)
                    .max(0);
                let active = snapshot.stats.active_downloads
                    + snapshot.stats.queued_downloads
                    + downloading_torrents;
                let finished = snapshot.stats.completed_downloads + snapshot.stats.torrent_completed;
                if active == 0 && finished > 0 {
                    let deadline = *state.shutdown_deadline.lock();
                    match deadline {
                        None => {
                            if !state.shutdown_prompted.swap(true, Ordering::Relaxed) {
                                *state.shutdown_deadline.lock() =
                                    Some(Instant::now() + Duration::from_secs(60));
                                let _ = state.app.emit(
                                    EVENT_SHUTDOWN_PROMPT,
                                    serde_json::json!({
                                        "deadlineMs": chrono::Utc::now().timestamp_millis() + 60_000,
                                        "completed": finished
                                    }),
                                );
                            }
                        }
                        Some(dl) if Instant::now() >= dl => {
                            *state.shutdown_deadline.lock() = None;
                            state.shutdown_prompted.store(false, Ordering::Relaxed);
                            state.shutdown_armed.store(false, Ordering::Relaxed);
                            let _ = state.app.emit(EVENT_SHUTDOWN_CANCELLED, ());
                        }
                        _ => {}
                    }
                } else if active > 0 && state.shutdown_prompted.load(Ordering::Relaxed) {
                    *state.shutdown_deadline.lock() = None;
                    state.shutdown_prompted.store(false, Ordering::Relaxed);
                    let _ = state.app.emit(EVENT_SHUTDOWN_CANCELLED, ());
                }
            }

            let _ = state.app.emit(EVENT_TICK, &snapshot);
        }
    });
}
