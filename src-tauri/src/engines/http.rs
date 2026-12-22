use crate::database::{category_folder, category_for_extension, log_event};
use crate::engines::ftp;
use crate::error::{AppError, AppResult};
use crate::events::Notifier;
use crate::filesystem::{
    self, disk_space, ensure_dir, file_size, move_file, resolve_final_path, OverwritePolicy,
};
use crate::models::{AddDownloadRequest, Download};
use crate::network::{Governor, NetworkMonitor, TaskPacer};
use crate::security::{
    extension_for_mime, file_extension, filename_from_content_disposition, parse_checksum,
    sanitize_filename, validate_download_url,
};
use crate::settings::Settings;
use futures::StreamExt;
use parking_lot::{Mutex, RwLock};
use reqwest::header::{
    ACCEPT_ENCODING, CONTENT_DISPOSITION, CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED, RANGE, REFERER,
};
use serde::{Deserialize, Serialize};
use sqlx::SqlitePool;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Mutex as AsyncMutex;
use tokio_util::sync::CancellationToken;

const MIN_SEGMENT_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Segment {
    pub start: u64,
    /// Exclusive end. 0 means "unknown length, read to EOF".
    pub end: u64,
    pub pos: u64,
}

pub struct SegState {
    pub ranges: Vec<(u64, u64)>,
    pub positions: Arc<Vec<AtomicU64>>,
}

/// Runtime state of one running worker. Lives in `HttpEngine::tasks`.
pub struct ActiveTask {
    pub cancel: CancellationToken,
    pub paused: AtomicBool,
    pub downloaded: AtomicU64,
    pub pacer: Arc<TaskPacer>,
    pub segs: Mutex<Option<Arc<SegState>>>,
    pub join: AsyncMutex<Option<tokio::task::JoinHandle<()>>>,
}

impl ActiveTask {
    pub fn segments_json(&self) -> Option<String> {
        let guard = self.segs.lock();
        let state = guard.as_ref()?;
        let mut out = Vec::with_capacity(state.ranges.len());
        for (i, (start, end)) in state.ranges.iter().enumerate() {
            let pos = state
                .positions
                .get(i)
                .map(|p| p.load(Ordering::Relaxed))
                .unwrap_or(*start);
            out.push(Segment {
                start: *start,
                end: *end,
                pos,
            });
        }
        serde_json::to_string(&out).ok()
    }
}

struct SpeedEntry {
    last_downloaded: u64,
    at: Instant,
}

pub struct HttpEngine {
    pub db: SqlitePool,
    pub settings: Arc<RwLock<Settings>>,
    pub governor: Arc<Governor>,
    pub monitor: Arc<NetworkMonitor>,
    pub notifier: Notifier,
    pub client: RwLock<reqwest::Client>,
    tasks: Mutex<HashMap<String, Arc<ActiveTask>>>,
    speeds: Mutex<HashMap<String, SpeedEntry>>,
    pump_lock: AsyncMutex<()>,
}

struct Probe {
    final_url: String,
    total_size: Option<u64>,
    resumable: bool,
    etag: Option<String>,
    last_modified: Option<String>,
    filename: Option<String>,
    mime: Option<String>,
}

enum StreamEnd {
    Done(u64),
    Cancelled,
}

impl HttpEngine {
    pub fn new(
        db: SqlitePool,
        settings: Arc<RwLock<Settings>>,
        governor: Arc<Governor>,
        monitor: Arc<NetworkMonitor>,
        notifier: Notifier,
        client: reqwest::Client,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            settings,
            governor,
            monitor,
            notifier,
            client: RwLock::new(client),
            tasks: Mutex::new(HashMap::new()),
            speeds: Mutex::new(HashMap::new()),
            pump_lock: AsyncMutex::new(()),
        })
    }

    pub fn rebuild_client(&self, settings: &Settings) -> AppResult<()> {
        let client = crate::network::build_client(settings)?;
        *self.client.write() = client;
        Ok(())
    }

    pub fn active_count(&self) -> usize {
        self.tasks.lock().len()
    }

    pub fn active_connections(&self) -> u32 {
        let mut n = 0u32;
        {
            let tasks = self.tasks.lock();
            for t in tasks.values() {
                let segs = t.segs.lock();
                if let Some(state) = segs.as_ref() {
                    for (i, (_start, end)) in state.ranges.iter().enumerate() {
                        let pos = state.positions[i].load(Ordering::Relaxed);
                        if *end == 0 || pos < *end {
                            n += 1;
                        }
                    }
                } else {
                    n += 1;
                }
            }
        }
        n.max(0)
    }

    // ───────────────────────────── Add ─────────────────────────────

    pub async fn add_download(self: &Arc<Self>, req: AddDownloadRequest) -> AppResult<Download> {
        let url = validate_download_url(&req.url, true)?;
        let s = self.settings.read().clone();
        let scheme = url.scheme().to_string();
        let client = self.client.read().clone();

        let mut probe: Option<Probe> = None;
        if scheme == "http" || scheme == "https" {
            let p = self.probe(&client, url.as_str(), req.referer.as_deref()).await?;
            probe = Some(p);
        }

        // Filename: explicit > Content-Disposition > URL path > fallback.
        let mut filename = if let Some(f) = req.filename.as_ref().filter(|f| !f.trim().is_empty()) {
            sanitize_filename(f)
        } else if let Some(f) = probe.as_ref().and_then(|p| p.filename.clone()) {
            f
        } else {
            let last = url
                .path_segments()
                .and_then(|mut segs| segs.next_back())
                .unwrap_or("");
            let decoded = percent_encoding::percent_decode_str(last)
                .decode_utf8_lossy()
                .to_string();
            if decoded.trim().is_empty() || decoded == "/" {
                "download".to_string()
            } else {
                sanitize_filename(&decoded)
            }
        };
        if filename == "download" {
            if let Some(mime) = probe.as_ref().and_then(|p| p.mime.clone()) {
                let ext = extension_for_mime(&mime);
                if !ext.is_empty() {
                    filename = format!("download.{ext}");
                }
            }
        }
        if filename == "download" {
            filename = "download.bin".to_string();
        }

        let ext = file_extension(&filename);
        let category = match req.category.as_ref().filter(|c| !c.trim().is_empty()) {
            Some(c) => c.trim().to_string(),
            None => {
                let c = category_for_extension(&self.db, &ext).await;
                if c == "other" {
                    if let Some(mime) = probe.as_ref().and_then(|p| p.mime.clone()) {
                        let mime_ext = extension_for_mime(&mime);
                        if !mime_ext.is_empty() {
                            let c2 = category_for_extension(&self.db, &mime_ext).await;
                            if c2 != "other" {
                                filename = format!("{filename}.{mime_ext}");
                                c2
                            } else {
                                c
                            }
                        } else {
                            c
                        }
                    } else {
                        c
                    }
                } else {
                    c
                }
            }
        };

        // Destination directory.
        let root = PathBuf::from(&s.default_download_dir);
        let dest_dir: PathBuf = match req.dest_dir.as_ref().filter(|d| !d.trim().is_empty()) {
            Some(d) => PathBuf::from(d.trim()),
            None => {
                if s.auto_organize {
                    match category_folder(&self.db, &category).await {
                        Some(folder) => root.join(folder),
                        None => root.clone(),
                    }
                } else {
                    root.clone()
                }
            }
        };
        if !dest_dir.is_absolute() {
            return Err(AppError::invalid("Destination folder must be an absolute path"));
        }
        ensure_dir(&dest_dir)?;

        // Disk-space sanity check when the size is known.
        if let Some(total) = probe.as_ref().and_then(|p| p.total_size) {
            let (free, _) = disk_space(&dest_dir);
            if free > 0 && total > free.saturating_add(16 * 1024 * 1024) {
                return Err(AppError::msg(format!(
                    "Not enough disk space: need {} but only {} is free",
                    human_bytes(total),
                    human_bytes(free)
                )));
            }
        }

        // Overwrite policy.
        let policy = s.overwrite();
        let resolved = resolve_final_path(&dest_dir, &filename, policy);
        if resolved.skipped {
            return Err(AppError::msg(format!(
                "{} already exists in {} (overwrite policy: skip)",
                filename,
                dest_dir.display()
            )));
        }
        let final_path = resolved.path;
        let final_name = final_path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| filename.clone());

        let id = uuid::Uuid::new_v4().to_string();
        let temp_path = temp_path_for(&s, &dest_dir, &id);
        if let Some(parent) = temp_path.parent() {
            ensure_dir(parent)?;
        }

        let checksum = match req.checksum.as_deref().filter(|c| !c.trim().is_empty()) {
            Some(c) => Some(parse_checksum(c)?),
            None => None,
        };

        let connections = req
            .connections
            .unwrap_or(s.max_connections_per_download as i64)
            .clamp(1, 32);
        let priority = req.priority.unwrap_or(s.default_priority).clamp(0, 2);
        let max_retries = req.max_retries.unwrap_or(s.retry_count as i64).clamp(0, 50);
        let retry_interval = req
            .retry_interval
            .unwrap_or(s.retry_interval as i64)
            .clamp(1, 600);
        let speed_limit = req.speed_limit.filter(|v| *v > 0);
        let now = chrono::Utc::now().to_rfc3339();

        let kind = if scheme == "ftp" { "ftp" } else { "http" };
        let status = if req.start.unwrap_or(true) { "queued" } else { "paused" };
        let total_size = probe.as_ref().and_then(|p| p.total_size).map(|v| v as i64);
        let resumable = if kind == "ftp" {
            true
        } else {
            probe.as_ref().map(|p| p.resumable).unwrap_or(false)
        };
        let final_url = probe.as_ref().map(|p| p.final_url.clone());
        let mime = probe.as_ref().and_then(|p| p.mime.clone());

        sqlx::query(
            "INSERT INTO downloads(id, url, final_url, filename, dest_dir, file_path, temp_path, kind, status, \
             total_size, downloaded, speed, priority, category, mime, resumable, connections, etag, last_modified, \
             checksum, error, retries, max_retries, retry_interval, speed_limit, created_at, updated_at, referer, source) \
             VALUES(?,?,?,?,?,?,?,?,?,?,0,0,?,?,?,?,?,?,?,?,NULL,0,?,?,?,?,?,?,?)",
        )
        .bind(&id)
        .bind(url.as_str())
        .bind(&final_url)
        .bind(&final_name)
        .bind(dest_dir.to_string_lossy().to_string())
        .bind(final_path.to_string_lossy().to_string())
        .bind(temp_path.to_string_lossy().to_string())
        .bind(kind)
        .bind(status)
        .bind(total_size)
        .bind(priority)
        .bind(&category)
        .bind(&mime)
        .bind(resumable)
        .bind(connections)
        .bind(probe.as_ref().and_then(|p| p.etag.clone()))
        .bind(probe.as_ref().and_then(|p| p.last_modified.clone()))
        .bind(&checksum)
        .bind(max_retries)
        .bind(retry_interval)
        .bind(speed_limit)
        .bind(&now)
        .bind(&now)
        .bind(&req.referer)
        .bind(req.source.as_deref().unwrap_or("app"))
        .execute(&self.db)
        .await?;

        log_event(&self.db, Some(&id), None, "added", Some(&format!("{} → {}", url, final_path.display()))).await?;

        self.pump().await;
        self.get_download(&id).await
    }

    pub async fn get_download(&self, id: &str) -> AppResult<Download> {
        sqlx::query_as::<_, Download>("SELECT * FROM downloads WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.db)
            .await?
            .ok_or_else(|| AppError::not_found("Download not found"))
    }

    async fn probe(&self, client: &reqwest::Client, url: &str, referer: Option<&str>) -> AppResult<Probe> {
        let mut req = client
            .get(url)
            .header(RANGE, "bytes=0-0")
            .header(ACCEPT_ENCODING, "identity")
            .timeout(Duration::from_secs(25));
        if let Some(r) = referer.filter(|r| !r.is_empty()) {
            req = req.header(REFERER, r);
        }
        let res = req.send().await.map_err(|e| {
            if e.is_timeout() {
                AppError::msg("Connection timed out while probing the URL")
            } else if e.is_connect() {
                AppError::msg(format!("Could not connect to the server: {e}"))
            } else {
                AppError::msg(format!("Request failed: {e}"))
            }
        })?;
        let status = res.status();
        let final_url = res.url().to_string();
        let headers = res.headers().clone();
        let etag = headers.get(ETAG).and_then(|v| v.to_str().ok()).map(String::from);
        let last_modified = headers
            .get(LAST_MODIFIED)
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let mime = headers
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|v| v.split(';').next().unwrap_or(v).trim().to_ascii_lowercase())
            .filter(|v| !v.is_empty());
        let filename = headers
            .get(CONTENT_DISPOSITION)
            .and_then(|v| v.to_str().ok())
            .and_then(filename_from_content_disposition);

        if status.as_u16() == 416 {
            // Empty file or unsatisfiable range: total comes from Content-Range: bytes */N
            let total = headers
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.trim().parse::<u64>().ok());
            return match total {
                Some(t) => Ok(Probe {
                    final_url,
                    total_size: Some(t),
                    resumable: t > 0,
                    etag,
                    last_modified,
                    filename,
                    mime,
                }),
                None => Err(AppError::msg("Server rejected the range request (HTTP 416)")),
            };
        }
        if status.is_client_error() || status.is_server_error() {
            return Err(AppError::msg(format!(
                "Server responded {} {}",
                status.as_u16(),
                status.canonical_reason().unwrap_or("")
            )));
        }

        let (total_size, resumable) = if status.as_u16() == 206 {
            let total = headers
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.trim().parse::<u64>().ok());
            match total {
                Some(t) => (Some(t), true),
                None => (headers.get(reqwest::header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()), false),
            }
        } else {
            // 200: server ignored Range. No segmented downloads, no resume.
            let len = headers
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            (len, false)
        };
        // Drain the tiny probe body non-blockingly so the connection can be reused.
        drop(res);
        Ok(Probe {
            final_url,
            total_size,
            resumable,
            etag,
            last_modified,
            filename,
            mime,
        })
    }

    // ───────────────────────────── Queue ─────────────────────────────

    pub async fn pump(self: &Arc<Self>) {
        let _guard = self.pump_lock.lock().await;
        loop {
            let active = self.tasks.lock().len();
            let s = self.settings.read().clone();
            let limit = if s.queue_mode == "sequential" {
                1
            } else {
                s.max_active_downloads.max(1) as usize
            };
            if active >= limit {
                break;
            }
            let next = sqlx::query_as::<_, Download>(
                "SELECT * FROM downloads WHERE status = 'queued' ORDER BY priority ASC, created_at ASC LIMIT 1",
            )
            .fetch_optional(&self.db)
            .await
            .ok()
            .flatten();
            let Some(row) = next else { break };
            if self.tasks.lock().contains_key(&row.id) {
                // Already running; avoid a spin if the DB status is stale.
                let _ = sqlx::query("UPDATE downloads SET status='downloading', updated_at=? WHERE id=?")
                    .bind(chrono::Utc::now().to_rfc3339())
                    .bind(&row.id)
                    .execute(&self.db)
                    .await;
                continue;
            }
            let now = chrono::Utc::now().to_rfc3339();
            let claimed = sqlx::query(
                "UPDATE downloads SET status='downloading', started_at = COALESCE(started_at, ?), error=NULL, updated_at=? \
                 WHERE id = ? AND status = 'queued'",
            )
            .bind(&now)
            .bind(&now)
            .bind(&row.id)
            .execute(&self.db)
            .await
            .map(|r| r.rows_affected())
            .unwrap_or(0);
            if claimed == 0 {
                continue;
            }
            self.spawn_task(&row.id, row.speed_limit.unwrap_or(0).max(0) as u64);
        }
    }

    fn spawn_task(self: &Arc<Self>, id: &str, limit_bps: u64) {
        let active = Arc::new(ActiveTask {
            cancel: CancellationToken::new(),
            paused: AtomicBool::new(false),
            downloaded: AtomicU64::new(0),
            pacer: Arc::new(TaskPacer::new(limit_bps)),
            segs: Mutex::new(None),
            join: AsyncMutex::new(None),
        });
        self.tasks.lock().insert(id.to_string(), active.clone());
        let engine = self.clone();
        let task_id = id.to_string();
        let active_for_task = active.clone();
        let handle = tokio::spawn(async move {
            run_task(engine, task_id, active_for_task).await;
        });
        // Store the join handle without blocking: the task may finish immediately.
        let slot = active.join.try_lock();
        if let Ok(mut guard) = slot {
            *guard = Some(handle);
        } else {
            let active2 = active.clone();
            tokio::spawn(async move {
                let mut guard = active2.join.lock().await;
                *guard = Some(handle);
            });
        }
    }

    pub async fn shutdown_all(&self) {
        let tasks: Vec<Arc<ActiveTask>> = self.tasks.lock().values().cloned().collect();
        for t in &tasks {
            t.paused.store(true, Ordering::Relaxed);
            t.cancel.cancel();
        }
        for t in tasks {
            let join = t.join.lock().await.take();
            if let Some(j) = join {
                let _ = j.await;
            }
        }
    }

    // ───────────────────────────── Controls ─────────────────────────────

    async fn interrupt(&self, id: &str, paused: bool) -> bool {
        let active = self.tasks.lock().get(id).cloned();
        if let Some(a) = active {
            a.paused.store(paused, Ordering::Relaxed);
            a.cancel.cancel();
            let join = a.join.lock().await.take();
            if let Some(j) = join {
                let _ = j.await;
            }
            true
        } else {
            false
        }
    }

    pub async fn pause(&self, id: &str) -> AppResult<()> {
        let had = self.interrupt(id, true).await;
        if !had {
            let now = chrono::Utc::now().to_rfc3339();
            let res = sqlx::query(
                "UPDATE downloads SET status='paused', speed=0, updated_at=? WHERE id=? AND status IN ('queued','downloading')",
            )
            .bind(&now)
            .bind(id)
            .execute(&self.db)
            .await?;
            if res.rows_affected() == 0 {
                let row = self.get_download(id).await?;
                if !matches!(row.status.as_str(), "paused") {
                    return Err(AppError::invalid(format!("Cannot pause a download in status '{}'", row.status)));
                }
            }
        }
        log_event(&self.db, Some(id), None, "paused", None).await?;
        Ok(())
    }

    pub async fn stop(self: &Arc<Self>, id: &str) -> AppResult<()> {
        let had = self.interrupt(id, false).await;
        if !had {
            let now = chrono::Utc::now().to_rfc3339();
            let res = sqlx::query(
                "UPDATE downloads SET status='stopped', speed=0, updated_at=? WHERE id=? AND status IN ('queued','downloading','paused')",
            )
            .bind(&now)
            .bind(id)
            .execute(&self.db)
            .await?;
            if res.rows_affected() == 0 {
                let row = self.get_download(id).await?;
                if row.status == "completed" {
                    return Err(AppError::invalid("Download is already completed"));
                }
            }
        }
        log_event(&self.db, Some(id), None, "stopped", None).await?;
        self.pump().await;
        Ok(())
    }

    pub async fn resume(self: &Arc<Self>, id: &str) -> AppResult<()> {
        let row = self.get_download(id).await?;
        if self.tasks.lock().contains_key(id) {
            return Ok(());
        }
        if row.status == "completed" {
            return Err(AppError::invalid("Download is already completed"));
        }
        if !matches!(row.status.as_str(), "paused" | "stopped" | "failed") {
            return Ok(());
        }
        let now = chrono::Utc::now().to_rfc3339();
        let mut sql = String::from("UPDATE downloads SET status='queued', error=NULL, speed=0, updated_at=? WHERE id=?");
        if row.error.as_deref().map(|e| e.contains("Checksum") || e.contains("size mismatch")).unwrap_or(false) {
            sql.push_str(", downloaded=0, segments_json=NULL");
        }
        sqlx::query(&sql).bind(&now).bind(id).execute(&self.db).await?;
        log_event(&self.db, Some(id), None, "resumed", None).await?;
        self.pump().await;
        Ok(())
    }

    pub async fn restart(self: &Arc<Self>, id: &str) -> AppResult<()> {
        let _ = self.interrupt(id, false).await;
        let row = self.get_download(id).await?;
        let _ = filesystem::remove_file_robust(Path::new(&row.temp_path));
        // Restarting a completed download replaces its own file instead of
        // producing a "name (1)" copy under the rename policy.
        if row.status == "completed" {
            let final_path = Path::new(&row.file_path);
            if final_path.is_file() {
                let _ = filesystem::remove_file_robust(final_path);
            }
        }
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE downloads SET status='queued', downloaded=0, speed=0, segments_json=NULL, error=NULL, sha256=NULL, \
             retries=0, started_at=NULL, completed_at=NULL, updated_at=? WHERE id=?",
        )
        .bind(&now)
        .bind(id)
        .execute(&self.db)
        .await?;
        log_event(&self.db, Some(id), None, "restarted", None).await?;
        self.pump().await;
        Ok(())
    }

    pub async fn delete(self: &Arc<Self>, id: &str, delete_file: bool) -> AppResult<()> {
        let _ = self.interrupt(id, false).await;
        let row = self.get_download(id).await?;
        let temp = Path::new(&row.temp_path);
        if temp.exists() {
            let _ = filesystem::remove_file_robust(temp);
        }
        if delete_file {
            let final_path = Path::new(&row.file_path);
            if final_path.exists() {
                let _ = filesystem::remove_file_robust(final_path);
            }
        }
        sqlx::query("DELETE FROM downloads WHERE id = ?")
            .bind(id)
            .execute(&self.db)
            .await?;
        log_event(&self.db, None, None, "deleted", Some(&format!("{} ({})", row.filename, id))).await?;
        self.pump().await;
        Ok(())
    }

    pub async fn set_speed_limit(&self, id: &str, bps: Option<u64>) -> AppResult<()> {
        let limit = bps.filter(|v| *v > 0);
        sqlx::query("UPDATE downloads SET speed_limit=?, updated_at=? WHERE id=?")
            .bind(limit.map(|v| v as i64))
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.db)
            .await?;
        if let Some(task) = self.tasks.lock().get(id).cloned() {
            task.pacer.set_limit(limit.unwrap_or(0));
        }
        Ok(())
    }

    pub async fn set_priority(self: &Arc<Self>, id: &str, priority: i64) -> AppResult<()> {
        sqlx::query("UPDATE downloads SET priority=?, updated_at=? WHERE id=?")
            .bind(priority.clamp(0, 2))
            .bind(chrono::Utc::now().to_rfc3339())
            .bind(id)
            .execute(&self.db)
            .await?;
        self.pump().await;
        Ok(())
    }

    pub async fn rename(&self, id: &str, new_name: &str) -> AppResult<Download> {
        if self.tasks.lock().contains_key(id) {
            return Err(AppError::invalid("Pause the download before renaming it"));
        }
        let row = self.get_download(id).await?;
        let safe = sanitize_filename(new_name);
        if safe.is_empty() {
            return Err(AppError::invalid("File name is empty"));
        }
        let dir = PathBuf::from(&row.dest_dir);
        let target = dir.join(&safe);
        if row.status == "completed" {
            let current = PathBuf::from(&row.file_path);
            if target != current {
                if target.exists() {
                    return Err(AppError::msg("A file with that name already exists in the destination folder"));
                }
                if current.exists() {
                    move_file(&current, &target).map_err(|e| AppError::msg(format!("Rename failed: {e}")))?;
                }
            }
        }
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query("UPDATE downloads SET filename=?, file_path=?, updated_at=? WHERE id=?")
            .bind(&safe)
            .bind(target.to_string_lossy().to_string())
            .bind(&now)
            .bind(id)
            .execute(&self.db)
            .await?;
        log_event(&self.db, Some(id), None, "renamed", Some(&safe)).await?;
        self.get_download(id).await
    }

    pub async fn change_destination(&self, id: &str, dest: &str) -> AppResult<Download> {
        if self.tasks.lock().contains_key(id) {
            return Err(AppError::invalid("Pause the download before changing its destination"));
        }
        if dest.trim().is_empty() {
            return Err(AppError::invalid("Destination folder is empty"));
        }
        let new_dir = PathBuf::from(dest.trim());
        if !new_dir.is_absolute() {
            return Err(AppError::invalid("Destination folder must be an absolute path"));
        }
        ensure_dir(&new_dir)?;
        let row = self.get_download(id).await?;
        let s = self.settings.read().clone();
        let resolved = resolve_final_path(&new_dir, &row.filename, s.overwrite());
        if resolved.skipped {
            return Err(AppError::msg("A file with that name already exists in the new folder"));
        }
        let new_final = resolved.path;
        let new_name = new_final.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or(row.filename.clone());
        let new_temp = temp_path_for(&s, &new_dir, id);

        if Path::new(&row.temp_path).exists() && row.temp_path != new_temp.to_string_lossy() {
            if let Some(p) = new_temp.parent() {
                ensure_dir(p)?;
            }
            move_file(Path::new(&row.temp_path), &new_temp)
                .map_err(|e| AppError::msg(format!("Could not move partial file: {e}")))?;
        }
        if row.status == "completed" && Path::new(&row.file_path).exists() {
            move_file(Path::new(&row.file_path), &new_final)
                .map_err(|e| AppError::msg(format!("Could not move file: {e}")))?;
        }
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "UPDATE downloads SET dest_dir=?, file_path=?, temp_path=?, filename=?, updated_at=? WHERE id=?",
        )
        .bind(new_dir.to_string_lossy().to_string())
        .bind(new_final.to_string_lossy().to_string())
        .bind(new_temp.to_string_lossy().to_string())
        .bind(&new_name)
        .bind(&now)
        .bind(id)
        .execute(&self.db)
        .await?;
        log_event(&self.db, Some(id), None, "moved", Some(&new_dir.to_string_lossy())).await?;
        self.get_download(id).await
    }

    // ───────────────────────────── Tick ─────────────────────────────

    /// Computes live speeds, persists progress for running tasks, and returns
    /// (id, downloaded, speed) tuples for the snapshot.
    pub async fn tick(&self) -> Vec<(String, u64, u64)> {
        let active: Vec<(String, Arc<ActiveTask>)> = self
            .tasks
            .lock()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let now = Instant::now();
        let now_iso = chrono::Utc::now().to_rfc3339();
        let mut out = Vec::with_capacity(active.len());
        let mut seen = std::collections::HashSet::new();
        for (id, task) in &active {
            seen.insert(id.clone());
            let downloaded = task.downloaded.load(Ordering::Relaxed);
            let speed = {
                let mut speeds = self.speeds.lock();
                let speed = match speeds.get(id) {
                    Some(prev) => {
                        let dt = now.duration_since(prev.at).as_secs_f64().max(0.05);
                        let delta = downloaded.saturating_sub(prev.last_downloaded) as f64;
                        (delta / dt) as u64
                    }
                    None => 0,
                };
                speeds.insert(
                    id.clone(),
                    SpeedEntry {
                        last_downloaded: downloaded,
                        at: now,
                    },
                );
                speed
            };
            let seg_json = task.segments_json();
            let _ = sqlx::query(
                "UPDATE downloads SET downloaded=?, speed=?, segments_json=COALESCE(?, segments_json), updated_at=? \
                 WHERE id=? AND status='downloading'",
            )
            .bind(downloaded as i64)
            .bind(speed as i64)
            .bind(seg_json)
            .bind(&now_iso)
            .bind(id)
            .execute(&self.db)
            .await;
            out.push((id.clone(), downloaded, speed));
        }
        // Drop speed entries for tasks that finished.
        self.speeds.lock().retain(|k, _| seen.contains(k));
        out
    }

    // ───────────────────────────── Shared helpers for FTP ─────────────────────────────

    /// Moves the finished temp file to its final location, verifies integrity,
    /// optionally extracts archives, and marks the row completed.
    pub(crate) async fn finalize_completed(
        self: &Arc<Self>,
        row: &Download,
        _active: &ActiveTask,
        downloaded: u64,
    ) -> AppResult<Download> {
        let s = self.settings.read().clone();
        let temp = PathBuf::from(&row.temp_path);
        if !temp.exists() {
            return Err(AppError::msg("Temporary file is missing; cannot finalize"));
        }
        let on_disk = file_size(&temp);
        let expected = row.total_size.map(|v| v as u64);
        let actual = downloaded.max(if expected.is_none() { on_disk } else { downloaded });
        if let Some(exp) = expected {
            if exp > 0 && actual != exp && on_disk != exp {
                return Err(AppError::msg(format!(
                    "size mismatch: expected {} bytes, got {} bytes",
                    exp, actual
                )));
            }
        }

        let digest = if s.verify_integrity || row.checksum.is_some() {
            Some(filesystem::sha256_file(temp.clone()).await?)
        } else {
            None
        };
        if let Some(expected_hash) = &row.checksum {
            let got = digest.clone().unwrap_or_default();
            if !got.eq_ignore_ascii_case(expected_hash) {
                return Err(AppError::msg(format!(
                    "Checksum mismatch: expected {expected_hash}, got {got}"
                )));
            }
        }

        // Resolve the final path again: a file may have appeared during download.
        let mut final_path = PathBuf::from(&row.file_path);
        let mut final_name = row.filename.clone();
        if final_path.exists() {
            match s.overwrite() {
                OverwritePolicy::Overwrite => {
                    let _ = filesystem::remove_file_robust(&final_path);
                }
                OverwritePolicy::Skip | OverwritePolicy::Rename => {
                    let dir = final_path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
                    let resolved = resolve_final_path(&dir, &final_name, OverwritePolicy::Rename);
                    final_path = resolved.path;
                    if let Some(n) = final_path.file_name() {
                        final_name = n.to_string_lossy().to_string();
                    }
                }
            }
        }
        if let Some(parent) = final_path.parent() {
            ensure_dir(parent)?;
        }
        move_file(&temp, &final_path).map_err(|e| AppError::msg(format!("Could not move file into place: {e}")))?;

        let now = chrono::Utc::now().to_rfc3339();
        let completed_at = row.completed_at.clone().unwrap_or_else(|| now.clone());
        sqlx::query(
            "UPDATE downloads SET status='completed', downloaded=?, total_size=?, speed=0, filename=?, file_path=?, \
             temp_path=?, sha256=?, error=NULL, completed_at=?, updated_at=?, segments_json=NULL WHERE id=?",
        )
        .bind(actual as i64)
        .bind(actual as i64)
        .bind(&final_name)
        .bind(final_path.to_string_lossy().to_string())
        .bind(&row.temp_path)
        .bind(&digest)
        .bind(&completed_at)
        .bind(&now)
        .bind(&row.id)
        .execute(&self.db)
        .await?;

        log_event(&self.db, Some(&row.id), None, "completed", Some(&format!("{} ({} bytes)", final_name, actual))).await?;

        if s.notifications {
            self.notifier.send("success",
                "Download complete",
                &format!("{final_name} — {}", human_bytes(actual)),
                Some(&row.id),
            );
        }

        if s.auto_extract {
            let ext = file_extension(&final_name);
            if matches!(ext.as_str(), "zip" | "tar" | "gz" | "tgz") {
                match filesystem::extract_archive(final_path.clone(), None).await {
                    Ok(dir) => {
                        let _ = log_event(&self.db, Some(&row.id), None, "extracted", Some(&dir.to_string_lossy())).await;
                    }
                    Err(e) => {
                        let _ = log_event(&self.db, Some(&row.id), None, "extract-failed", Some(&e.to_string())).await;
                    }
                }
            }
        }

        self.get_download(&row.id).await
    }

    /// Persists a non-completed terminal state (paused/stopped/failed) with the
    /// latest progress snapshot.
    pub(crate) async fn persist_interrupted(
        &self,
        row: &Download,
        active: &ActiveTask,
        error: Option<&str>,
    ) -> AppResult<()> {
        let now = chrono::Utc::now().to_rfc3339();
        let downloaded = active.downloaded.load(Ordering::Relaxed);
        let seg_json = active.segments_json();
        let cancelled = active.cancel.is_cancelled();
        let paused = active.paused.load(Ordering::Relaxed);
        let s = self.settings.read().clone();

        let (status, err_text, event) = if let Some(err) = error {
            ("failed", Some(err.to_string()), "failed")
        } else if cancelled && paused {
            ("paused", None, "paused")
        } else if cancelled {
            ("stopped", None, "stopped")
        } else {
            ("failed", Some("Transfer ended unexpectedly".to_string()), "failed")
        };

        let keep_temp = status != "failed" || s.keep_temp_on_failure || row.resumable;
        if !keep_temp {
            let _ = filesystem::remove_file_robust(Path::new(&row.temp_path));
        }

        sqlx::query(
            "UPDATE downloads SET status=?, downloaded=?, speed=0, segments_json=COALESCE(?, segments_json), \
             error=?, updated_at=? WHERE id=?",
        )
        .bind(status)
        .bind(downloaded as i64)
        .bind(seg_json)
        .bind(&err_text)
        .bind(&now)
        .bind(&row.id)
        .execute(&self.db)
        .await?;

        log_event(&self.db, Some(&row.id), None, event, err_text.as_deref()).await?;

        if status == "failed" && s.notifications {
            self.notifier.send("error",
                "Download failed",
                &format!("{} — {}", row.filename, err_text.unwrap_or_default()),
                Some(&row.id),
            );
        }
        Ok(())
    }
}

pub fn human_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

fn temp_path_for(s: &Settings, dest_dir: &Path, id: &str) -> PathBuf {
    if !s.temp_dir.trim().is_empty() {
        PathBuf::from(s.temp_dir.trim()).join(format!("fm-{id}.part"))
    } else {
        dest_dir.join(format!(".fm-{id}.part"))
    }
}

fn build_plan(total: Option<u64>, resumable: bool, connections: u32) -> Vec<Segment> {
    let Some(total) = total else {
        return vec![Segment { start: 0, end: 0, pos: 0 }];
    };
    if total == 0 {
        return vec![Segment { start: 0, end: 0, pos: 0 }];
    }
    if !resumable {
        return vec![Segment { start: 0, end: total, pos: 0 }];
    }
    let max_segs = (total / MIN_SEGMENT_BYTES).max(1).min(32) as u32;
    let n = connections.clamp(1, 32).min(max_segs).max(1) as u64;
    if n <= 1 {
        return vec![Segment { start: 0, end: total, pos: 0 }];
    }
    let chunk = total / n;
    let mut segs = Vec::with_capacity(n as usize);
    for i in 0..n {
        let start = i * chunk;
        let end = if i == n - 1 { total } else { (i + 1) * chunk };
        if end > start {
            segs.push(Segment { start, end, pos: start });
        }
    }
    segs
}

async fn run_task(engine: Arc<HttpEngine>, id: String, active: Arc<ActiveTask>) {
    let result = run_task_inner(&engine, &id, &active).await;
    if let Err(e) = result {
        // Inner already persisted state; this is a last-resort log.
        tracing::debug!("download task {id} ended with error: {e}");
    }
    engine.tasks.lock().remove(&id);
    engine.speeds.lock().remove(&id);
    engine.pump().await;
}

async fn run_task_inner(engine: &Arc<HttpEngine>, id: &str, active: &Arc<ActiveTask>) -> AppResult<()> {
    let row = match engine.get_download(id).await {
        Ok(r) => r,
        Err(_) => return Ok(()),
    };
    let cancel = active.cancel.clone();
    active.pacer.set_limit(row.speed_limit.unwrap_or(0).max(0) as u64);

    if row.kind == "ftp" || row.url.starts_with("ftp://") {
        return ftp::run_ftp(engine, row, active.clone()).await;
    }

    let client = engine.client.read().clone();
    let total = row.total_size.map(|v| v.max(0) as u64);

    // Build or restore the segment plan. Non-resumable tasks always restart from 0,
    // and a missing temp file invalidates any saved positions.
    let temp_exists = Path::new(&row.temp_path).exists();
    let resuming = row.resumable && row.segments_json.is_some() && temp_exists;
    let mut segs: Vec<Segment> = if resuming {
        row.segments_json
            .as_deref()
            .and_then(|j| serde_json::from_str::<Vec<Segment>>(j).ok())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| build_plan(total, row.resumable, row.connections as u32))
    } else {
        build_plan(total, row.resumable, row.connections as u32)
    };
    for seg in &mut segs {
        if seg.pos < seg.start {
            seg.pos = seg.start;
        }
        if seg.end > 0 && seg.pos > seg.end {
            seg.pos = seg.start;
        }
    }

    // Open the temp file. Fresh starts truncate; resumes keep existing bytes.
    if let Some(parent) = Path::new(&row.temp_path).parent() {
        ensure_dir(parent)?;
    }
    let std_file = std::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(&row.temp_path)?;
    if !resuming {
        std_file.set_len(0)?;
    }
    if row.resumable {
        if let Some(t) = total {
            let _ = std_file.set_len(t);
        }
    }
    let file = Arc::new(AsyncMutex::new(tokio::fs::File::from_std(std_file)));

    // Shared positions for live progress and resume snapshots.
    let positions: Arc<Vec<AtomicU64>> = Arc::new(segs.iter().map(|s| AtomicU64::new(s.pos)).collect());
    let seg_state = Arc::new(SegState {
        ranges: segs.iter().map(|s| (s.start, s.end)).collect(),
        positions: positions.clone(),
    });
    *active.segs.lock() = Some(seg_state);
    // Only bytes already fetched count as progress: each segment's cursor starts at its range start.
    let initial: u64 = segs
        .iter()
        .map(|s| s.pos.saturating_sub(s.start))
        .sum();
    active.downloaded.store(initial, Ordering::Relaxed);
    // Bytes already on disk from a previous run must not be counted as current speed.

    let error_slot: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let mut handles = Vec::new();
    for (idx, seg) in segs.iter().enumerate() {
        if seg.end > 0 && seg.pos >= seg.end {
            continue;
        }
        let engine_c = engine.clone();
        let row_c = row.clone();
        let seg_c = *seg;
        let file_c = file.clone();
        let positions_c = positions.clone();
        let active_c = active.clone();
        let client_c = client.clone();
        let error_c = error_slot.clone();
        handles.push(tokio::spawn(async move {
            let result = run_segment(
                engine_c,
                row_c,
                seg_c,
                idx,
                file_c,
                positions_c,
                active_c.clone(),
                client_c,
            )
            .await;
            if let Err(e) = result {
                // A hard failure stops sibling workers; the message is preserved.
                let mut slot = error_c.lock();
                if slot.is_none() {
                    *slot = Some(e.to_string());
                }
                drop(slot);
                active_c.cancel.cancel();
            }
        }));
    }

    // Wait for every segment worker to stop before touching the file.
    for h in handles {
        let _ = h.await;
    }
    let first_err: Option<String> = error_slot.lock().clone();

    // Flush and close before rename (required on Windows).
    {
        let mut f = file.lock().await;
        let _ = f.flush().await;
        let _ = f.sync_all().await;
    }
    drop(file);

    if let Some(err) = first_err {
        engine.persist_interrupted(&row, active, Some(&err)).await?;
        return Ok(());
    }

    if cancel.is_cancelled() {
        return engine.persist_interrupted(&row, active, None).await;
    }

    // All segments done. Verify every byte landed.
    let downloaded = active.downloaded.load(Ordering::Relaxed);
    if let Some(t) = total {
        if t > 0 && downloaded < t {
            let msg = format!("Incomplete transfer: {} of {} bytes received", downloaded, t);
            engine.persist_interrupted(&row, active, Some(&msg)).await?;
            return Ok(());
        }
    }

    match engine.finalize_completed(&row, active, downloaded).await {
        Ok(_) => Ok(()),
        Err(e) => {
            engine.persist_interrupted(&row, active, Some(&e.to_string())).await?;
            Ok(())
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_segment(
    engine: Arc<HttpEngine>,
    row: Download,
    seg: Segment,
    idx: usize,
    file: Arc<AsyncMutex<tokio::fs::File>>,
    positions: Arc<Vec<AtomicU64>>,
    active: Arc<ActiveTask>,
    client: reqwest::Client,
) -> AppResult<()> {
    let cancel = active.cancel.clone();
    let end_opt = if seg.end > 0 { Some(seg.end) } else { None };
    let auto_reconnect = engine.settings.read().auto_reconnect;
    let max_attempts = if auto_reconnect {
        row.max_retries.max(0) as u32 + 1
    } else {
        1
    };
    let retry_wait = Duration::from_secs(row.retry_interval.max(1) as u64);
    let mut attempt = 0u32;
    let mut single_segment = false;
    {
        let guard = active.segs.lock();
        if let Some(st) = guard.as_ref() {
            single_segment = st.ranges.len() == 1;
        }
    }

    loop {
        if cancel.is_cancelled() {
            return Ok(());
        }
        let mut pos = positions[idx].load(Ordering::Relaxed);
        if let Some(e) = end_opt {
            if pos >= e {
                return Ok(());
            }
        }
        attempt += 1;
        let outcome = stream_once(
            &engine,
            &row,
            &client,
            pos,
            end_opt,
            single_segment,
            &file,
            &positions[idx],
            &active,
            &cancel,
        )
        .await;
        match outcome {
            Ok(StreamEnd::Cancelled) => return Ok(()),
            Ok(StreamEnd::Done(new_pos)) => {
                pos = new_pos;
                positions[idx].store(pos, Ordering::Relaxed);
                if end_opt.is_none() {
                    return Ok(());
                }
                match end_opt {
                    Some(e) if pos >= e => return Ok(()),
                    _ => {
                        // Connection closed early without an explicit error.
                        if attempt >= max_attempts {
                            return Err(AppError::msg("Connection closed before the transfer completed"));
                        }
                    }
                }
            }
            Err(e) => {
                if cancel.is_cancelled() {
                    return Ok(());
                }
                if attempt >= max_attempts {
                    return Err(e);
                }
                tracing::debug!(
                    "retrying segment {} of {} (attempt {}/{}): {}",
                    idx,
                    row.filename,
                    attempt,
                    max_attempts,
                    e
                );
            }
        }
        tokio::select! {
            _ = tokio::time::sleep(retry_wait) => {}
            _ = cancel.cancelled() => return Ok(()),
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn stream_once(
    engine: &Arc<HttpEngine>,
    row: &Download,
    client: &reqwest::Client,
    start_pos: u64,
    end: Option<u64>,
    single_segment: bool,
    file: &Arc<AsyncMutex<tokio::fs::File>>,
    position: &AtomicU64,
    active: &Arc<ActiveTask>,
    cancel: &CancellationToken,
) -> AppResult<StreamEnd> {
    let mut req = client
        .get(&row.url)
        .header(ACCEPT_ENCODING, "identity");
    if let Some(referer) = row.referer.as_deref().filter(|r| !r.is_empty()) {
        req = req.header(REFERER, referer);
    }
    let sends_range = end.is_some() || start_pos > 0;
    if sends_range {
        let range = match end {
            Some(e) => format!("bytes={}-{}", start_pos, e.saturating_sub(1)),
            None => format!("bytes={start_pos}-"),
        };
        req = req.header(RANGE, range);
        if start_pos > 0 {
            if let Some(etag) = row.etag.as_deref().filter(|v| !v.is_empty()) {
                req = req.header(IF_RANGE, etag);
            } else if let Some(lm) = row.last_modified.as_deref().filter(|v| !v.is_empty()) {
                req = req.header(IF_RANGE, lm);
            }
        }
    }

    let res = tokio::select! {
        r = req.send() => r.map_err(|e| AppError::msg(if e.is_timeout() { "Request timed out".to_string() } else { format!("Request failed: {e}") }))?,
        _ = cancel.cancelled() => return Ok(StreamEnd::Cancelled),
    };
    let status = res.status();
    if status.as_u16() == 416 {
        if let Some(e) = end {
            if start_pos >= e {
                return Ok(StreamEnd::Done(start_pos));
            }
        }
        return Err(AppError::msg("Server rejected the range request (HTTP 416)"));
    }
    if status.as_u16() == 206 {
        if let Some(cr) = res.headers().get(CONTENT_RANGE).and_then(|v| v.to_str().ok()) {
            if let Some(first) = cr.trim_start_matches("bytes ").split('-').next() {
                if let Ok(got_start) = first.parse::<u64>() {
                    if got_start != start_pos {
                        return Err(AppError::msg(format!(
                            "Server returned a mismatched range (asked {start_pos}, got {got_start})"
                        )));
                    }
                }
            }
        }
    } else if status.as_u16() == 200 {
        // A 200 to a Range request means the server ignored the range.
        if start_pos > 0 || (end.is_some() && !single_segment) {
            return Err(AppError::msg("Server does not support resuming this download (Range ignored)"));
        }
    } else if status.is_client_error() || status.is_server_error() {
        return Err(AppError::msg(format!(
            "Server responded {} {}",
            status.as_u16(),
            status.canonical_reason().unwrap_or("")
        )));
    }

    let mut stream = res.bytes_stream();
    let mut pos = start_pos;
    loop {
        let chunk = tokio::select! {
            next = stream.next() => next,
            _ = cancel.cancelled() => return Ok(StreamEnd::Cancelled),
        };
        let Some(chunk) = chunk else { break };
        let chunk = chunk.map_err(|e| AppError::msg(format!("Transfer interrupted: {e}")))?;
        let mut len = chunk.len();
        if len == 0 {
            continue;
        }
        if let Some(e) = end {
            let remaining = e.saturating_sub(pos);
            if remaining == 0 {
                break;
            }
            if (len as u64) > remaining {
                len = remaining as usize;
            }
        }
        if !engine.governor.acquire(len as u64, cancel).await {
            return Ok(StreamEnd::Cancelled);
        }
        if !active.pacer.acquire(len as u64, cancel).await {
            return Ok(StreamEnd::Cancelled);
        }
        {
            let mut f = file.lock().await;
            f.seek(std::io::SeekFrom::Start(pos)).await?;
            f.write_all(&chunk[..len]).await?;
        }
        pos += len as u64;
        position.store(pos, Ordering::Relaxed);
        active.downloaded.fetch_add(len as u64, Ordering::Relaxed);
        engine.monitor.add_rx(len as u64);
        if let Some(e) = end {
            if pos >= e {
                break;
            }
        }
    }
    Ok(StreamEnd::Done(pos))
}
