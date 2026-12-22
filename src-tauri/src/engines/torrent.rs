use crate::database::log_event;
use crate::error::{AppError, AppResult};
use crate::events::Notifier;
use crate::filesystem::ensure_dir;
use crate::models::{AddTorrentRequest, PeerInfo, Torrent, TorrentFile, TorrentView};
use crate::network::NetworkMonitor;
use crate::security::{validate_download_url, validate_magnet};
use crate::settings::Settings;
use bytes::Bytes;
use librqbit::api::TorrentIdOrHash;
use librqbit::limits::LimitsConfig;
use librqbit::{
    AddTorrent, AddTorrentOptions, AddTorrentResponse, DhtSessionConfig, ListenerOptions,
    ManagedTorrent, Session, SessionOptions, TorrentStatsState,
};
use parking_lot::{Mutex, RwLock};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::RwLock as AsyncRwLock;
use url::Url;

const MAX_TORRENT_FILE_BYTES: u64 = 32 * 1024 * 1024;

enum AddSource {
    Magnet(String),
    Bytes(Vec<u8>),
}

struct TorrentUpdate {
    id: String,
    name: String,
    info_hash: String,
    status: String,
    paused: bool,
    total_size: i64,
    downloaded: i64,
    uploaded: i64,
    progress: f64,
    ratio: f64,
    files_json: Option<String>,
    trackers_json: Option<String>,
    just_completed: Option<String>,
    seeding_since: Option<String>,
    error: Option<String>,
    torrent_file_path: Option<String>,
}

pub struct TorrentEngine {
    pub db: SqlitePool,
    pub settings: Arc<RwLock<Settings>>,
    pub monitor: Arc<NetworkMonitor>,
    pub notifier: Notifier,
    pub torrents_dir: PathBuf,
    session: AsyncRwLock<Option<Arc<Session>>>,
    handles: Mutex<HashMap<String, Arc<ManagedTorrent>>>,
    last: Mutex<HashMap<String, (u64, u64)>>,
    seed_stop: Mutex<HashSet<String>>,
    runtime: Mutex<HashMap<String, RuntimeStats>>,
    /// IP -> geolocation cache for public peer addresses (from ip-api.com).
    geo: Mutex<HashMap<String, PeerInfo>>,
}

#[derive(Debug, Clone, Default)]
struct RuntimeStats {
    download_speed: i64,
    upload_speed: i64,
    seeders: i64,
    peers: i64,
    connections: i64,
    eta: Option<i64>,
    tracker_status: String,
    output_folder: String,
    session_id: Option<usize>,
    connected_peers: Vec<PeerInfo>,
}

fn nz(v: u64) -> Option<NonZeroU32> {
    NonZeroU32::new(v.min(u32::MAX as u64) as u32)
}

fn limits_from_settings(s: &Settings) -> LimitsConfig {
    LimitsConfig {
        upload_bps: nz(s.global_up_bps()),
        download_bps: nz(s.effective_torrent_down_bps()),
    }
}

impl TorrentEngine {
    pub fn new(
        db: SqlitePool,
        settings: Arc<RwLock<Settings>>,
        monitor: Arc<NetworkMonitor>,
        notifier: Notifier,
        torrents_dir: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            db,
            settings,
            monitor,
            notifier,
            torrents_dir,
            session: AsyncRwLock::new(None),
            handles: Mutex::new(HashMap::new()),
            last: Mutex::new(HashMap::new()),
            seed_stop: Mutex::new(HashSet::new()),
            runtime: Mutex::new(HashMap::new()),
            geo: Mutex::new(HashMap::new()),
        })
    }

    fn build_session_options(&self) -> SessionOptions {
        let s = self.settings.read().clone();
        let mut opts = SessionOptions::default();
        opts.dht = if s.enable_dht {
            Some(DhtSessionConfig {
                bootstrap_addrs: None,
                port: None,
                persistence: None,
            })
        } else {
            None
        };
        opts.fastresume = true;
        opts.persistence = None;
        opts.peer_limit = Some(s.max_peers_per_torrent.clamp(10, 2000) as usize);
        opts.ipv4_only = s.ip_version == "ipv4";
        opts.client_name_and_version = Some(format!("FastManager {}", env!("CARGO_PKG_VERSION")));
        // HTTP and UDP trackers are enabled/disabled together by the library.
        opts.disable_trackers = !(s.enable_http_trackers || s.enable_udp_trackers);
        let mut listen = ListenerOptions::default();
        if s.torrent_port != 0 {
            listen.listen_addr.set_port(s.torrent_port);
        }
        listen.ipv4_only = s.ip_version == "ipv4";
        opts.listen = Some(listen);
        opts.ratelimits = limits_from_settings(&s);
        opts
    }

    pub async fn ensure_session(&self) -> AppResult<Arc<Session>> {
        if let Some(s) = self.session.read().await.clone() {
            return Ok(s);
        }
        let mut guard = self.session.write().await;
        if let Some(s) = guard.clone() {
            return Ok(s);
        }
        let folder = PathBuf::from(self.settings.read().default_torrent_dir.clone());
        ensure_dir(&folder)?;
        ensure_dir(&self.torrents_dir)?;
        let opts = self.build_session_options();
        let session = Session::new_with_opts(folder, opts)
            .await
            .map_err(|e| AppError::msg(format!("Could not start torrent session: {e}")))?;
        *guard = Some(session.clone());
        Ok(session)
    }

    pub async fn listen_port(&self) -> Option<u16> {
        let s = self.session.read().await.clone()?;
        s.listen_addr().map(|a| a.port())
    }

    pub fn dht_enabled(&self) -> bool {
        self.settings.read().enable_dht
    }

    /// Stops the running session and restores every torrent with the new options.
    pub async fn rebuild_session(self: &Arc<Self>) -> AppResult<()> {
        let old = self.session.write().await.take();
        self.handles.lock().clear();
        self.last.lock().clear();
        self.seed_stop.lock().clear();
        self.runtime.lock().clear();
        if let Some(s) = old {
            s.stop().await;
        }
        let _ = self.ensure_session().await?;
        self.restore_all().await;
        Ok(())
    }

    pub fn apply_limits(&self, s: &Settings) {
        if let Ok(guard) = self.session.try_read() {
            if let Some(session) = guard.as_ref() {
                let limits = limits_from_settings(s);
                session.ratelimits.set_upload_bps(limits.upload_bps);
                session.ratelimits.set_download_bps(limits.download_bps);
            }
        }
    }

    pub async fn shutdown(&self) {
        let old = self.session.write().await.take();
        self.handles.lock().clear();
        if let Some(s) = old {
            s.stop().await;
        }
    }

    // ───────────────────────────── Add ─────────────────────────────

    pub async fn add_torrent(self: &Arc<Self>, req: AddTorrentRequest) -> AppResult<Torrent> {
        let s = self.settings.read().clone();
        let source = req.source.trim().to_string();
        if source.is_empty() {
            return Err(AppError::invalid("Magnet link, .torrent path or URL is required"));
        }
        let dest_dir = match req.dest_dir.as_ref().filter(|d| !d.trim().is_empty()) {
            Some(d) => PathBuf::from(d.trim()),
            None => PathBuf::from(&s.default_torrent_dir),
        };
        if !dest_dir.is_absolute() {
            return Err(AppError::invalid("Destination folder must be an absolute path"));
        }
        ensure_dir(&dest_dir)?;
        ensure_dir(&self.torrents_dir)?;

        let mut kind = req.kind.to_ascii_lowercase();
        if kind == "auto" || kind.is_empty() {
            if source.to_ascii_lowercase().starts_with("magnet:") {
                kind = "magnet".into();
            } else if Path::new(&source).is_file() {
                kind = "file".into();
            } else if source.starts_with("http://") || source.starts_with("https://") {
                kind = "url".into();
            } else {
                return Err(AppError::invalid(
                    "Provide a magnet link, a path to a .torrent file, or a URL to a .torrent file",
                ));
            }
        }

        if let Some(files) = &req.only_files {
            if files.is_empty() {
                return Err(AppError::invalid("Select at least one file"));
            }
        }

        let mut initial_peers: Option<Vec<std::net::SocketAddr>> = None;
        if let Some(list) = &req.initial_peers {
            let mut parsed = Vec::new();
            for raw in list {
                let addr = raw
                    .trim()
                    .parse::<std::net::SocketAddr>()
                    .map_err(|_| AppError::invalid(format!("Invalid peer address '{raw}' (expected ip:port)")))?;
                parsed.push(addr);
            }
            if !parsed.is_empty() {
                initial_peers = Some(parsed);
            }
        }

        let id = uuid::Uuid::new_v4().to_string();
        let (magnet, saved_path, add_source, initial_name) = match kind.as_str() {
            "magnet" => {
                let m = validate_magnet(&source)?;
                let name = Url::parse(&m)
                    .ok()
                    .and_then(|u| {
                        u.query_pairs()
                            .find(|(k, _)| k == "dn")
                            .map(|(_, v)| v.to_string())
                    })
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or_else(|| "Resolving torrent metadata…".to_string());
                (Some(m.clone()), None, AddSource::Magnet(m), name)
            }
            "file" => {
                let p = PathBuf::from(&source);
                let meta = std::fs::metadata(&p)
                    .map_err(|_| AppError::invalid(format!("Torrent file not found: {}", p.display())))?;
                if !meta.is_file() {
                    return Err(AppError::invalid("Torrent path is not a file"));
                }
                if meta.len() == 0 || meta.len() > MAX_TORRENT_FILE_BYTES {
                    return Err(AppError::invalid(
                        "Torrent file is empty or larger than 32 MiB",
                    ));
                }
                let bytes = std::fs::read(&p)?;
                let dest = self.torrents_dir.join(format!("{id}.torrent"));
                std::fs::write(&dest, &bytes)?;
                let name = p
                    .file_stem()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Torrent".into());
                (
                    None,
                    Some(dest.to_string_lossy().to_string()),
                    AddSource::Bytes(bytes),
                    name,
                )
            }
            "url" => {
                let url = validate_download_url(&source, false)?;
                let client = crate::network::build_client(&s)?;
                let res = client
                    .get(url.as_str())
                    .timeout(std::time::Duration::from_secs(30))
                    .send()
                    .await
                    .map_err(|e| AppError::msg(format!("Could not download .torrent: {e}")))?;
                if !res.status().is_success() {
                    return Err(AppError::msg(format!(
                        "Server responded {} while fetching the .torrent",
                        res.status().as_u16()
                    )));
                }
                if let Some(len) = res.content_length() {
                    if len > MAX_TORRENT_FILE_BYTES {
                        return Err(AppError::invalid("Remote .torrent file is too large"));
                    }
                }
                let bytes = res
                    .bytes()
                    .await
                    .map_err(|e| AppError::msg(format!("Could not read .torrent: {e}")))?;
                if bytes.is_empty() || bytes.len() as u64 > MAX_TORRENT_FILE_BYTES {
                    return Err(AppError::invalid("Remote .torrent file is empty or too large"));
                }
                let dest = self.torrents_dir.join(format!("{id}.torrent"));
                std::fs::write(&dest, &bytes)?;
                let name = url
                    .path_segments()
                    .and_then(|mut segs| segs.next_back())
                    .map(|n| n.trim_end_matches(".torrent").to_string())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| "Torrent".into());
                (
                    None,
                    Some(dest.to_string_lossy().to_string()),
                    AddSource::Bytes(bytes.to_vec()),
                    name,
                )
            }
            other => {
                return Err(AppError::invalid(format!("Unknown torrent source kind '{other}'")));
            }
        };

        let paused = req.paused.unwrap_or(false);
        let only_json = req
            .only_files
            .as_ref()
            .and_then(|v| serde_json::to_string(v).ok());
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO torrents(id, name, info_hash, magnet, torrent_file_path, dest_dir, status, paused, \
             total_size, downloaded, uploaded, progress, ratio, only_files, added_at, source) \
             VALUES(?, ?, '', ?, ?, ?, 'metadata', ?, 0, 0, 0, 0, 0, ?, ?, ?)",
        )
        .bind(&id)
        .bind(&initial_name)
        .bind(&magnet)
        .bind(&saved_path)
        .bind(dest_dir.to_string_lossy().to_string())
        .bind(paused)
        .bind(&only_json)
        .bind(&now)
        .bind(kind.as_str())
        .execute(&self.db)
        .await?;

        log_event(&self.db, None, Some(&id), "torrent-added", Some(&initial_name)).await?;

        let engine = self.clone();
        let id_c = id.clone();
        let only_files = req.only_files.clone();
        tokio::spawn(async move {
            resolve_and_add(engine, id_c, add_source, dest_dir, only_files, paused, initial_peers).await;
        });

        self.get_torrent_row(&id).await
    }

    pub async fn get_torrent_row(&self, id: &str) -> AppResult<Torrent> {
        sqlx::query_as::<_, Torrent>("SELECT * FROM torrents WHERE id = ?")
            .bind(id)
            .fetch_optional(&self.db)
            .await?
            .ok_or_else(|| AppError::not_found("Torrent not found"))
    }

    // ───────────────────────────── Restore ─────────────────────────────

    pub async fn restore_all(self: &Arc<Self>) {
        let rows: Vec<Torrent> = sqlx::query_as::<_, Torrent>(
            "SELECT * FROM torrents ORDER BY added_at ASC",
        )
        .fetch_all(&self.db)
        .await
        .unwrap_or_default();
        for row in rows {
            if let Err(e) = self.restore_one(&row).await {
                tracing::warn!("could not restore torrent {}: {e}", row.id);
                let _ = sqlx::query("UPDATE torrents SET status='error', error=? WHERE id=?")
                    .bind(e.to_string())
                    .bind(&row.id)
                    .execute(&self.db)
                    .await;
            }
        }
    }

    async fn restore_one(self: &Arc<Self>, row: &Torrent) -> AppResult<()> {
        let session = self.ensure_session().await?;
        let only_files: Option<Vec<usize>> = row
            .only_files
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok());
        let saved_bytes = row
            .torrent_file_path
            .as_ref()
            .and_then(|p| std::fs::read(p).ok())
            .filter(|b| !b.is_empty());
        let add = if let Some(bytes) = saved_bytes {
            AddTorrent::from_bytes(Bytes::from(bytes))
        } else if let Some(m) = row.magnet.as_ref() {
            AddTorrent::from_url(m.clone())
        } else {
            return Err(AppError::msg("No magnet link or saved .torrent metadata available"));
        };
        let paused = row.paused || row.status == "paused";
        let opts = AddTorrentOptions {
            output_folder: Some(row.dest_dir.clone()),
            paused,
            only_files: only_files.clone(),
            overwrite: true,
            disable_trackers: !(self.settings.read().enable_http_trackers
                || self.settings.read().enable_udp_trackers),
            ..Default::default()
        };
        let resp = session
            .add_torrent(add, Some(opts))
            .await
            .map_err(|e| AppError::msg(format!("restore failed: {e}")))?;
        if let Some(handle) = resp.into_handle() {
            self.handles.lock().insert(row.id.clone(), handle.clone());
            let name = handle.name().filter(|n| !n.trim().is_empty());
            let info_hash = handle.info_hash().as_string();
            let files = files_from_handle(&handle, only_files.as_ref());
            let total: i64 = files
                .iter()
                .filter(|f| f.selected)
                .map(|f| f.size as i64)
                .sum();
            let files_json = serde_json::to_string(&files).ok();
            let trackers = trackers_of(&handle);
            let trackers_json = serde_json::to_string(&trackers).ok();
            sqlx::query(
                "UPDATE torrents SET name=COALESCE(?, name), info_hash=?, total_size=?, files_json=?, \
                 trackers_json=?, error=NULL WHERE id=?",
            )
            .bind(name)
            .bind(&info_hash)
            .bind(total)
            .bind(&files_json)
            .bind(&trackers_json)
            .bind(&row.id)
            .execute(&self.db)
            .await?;
            replace_download_files(&self.db, &row.id, &files).await?;
        }
        Ok(())
    }

    // ───────────────────────────── Controls ─────────────────────────────

    fn handle(&self, id: &str) -> AppResult<Arc<ManagedTorrent>> {
        self.handles
            .lock()
            .get(id)
            .cloned()
            .ok_or_else(|| AppError::invalid("Torrent is still resolving or is not running"))
    }

    pub async fn pause(&self, id: &str) -> AppResult<()> {
        let handle = self.handle(id)?;
        let session = self.ensure_session().await?;
        session
            .pause(&handle)
            .await
            .map_err(|e| AppError::msg(format!("Pause failed: {e}")))?;
        let now = chrono::Utc::now().to_rfc3339();
        sqlx::query("UPDATE torrents SET paused=1, status='paused' WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await?;
        log_event(&self.db, None, Some(id), "torrent-paused", Some(&now)).await?;
        Ok(())
    }

    pub async fn resume(&self, id: &str) -> AppResult<()> {
        let handle = self.handle(id)?;
        let session = self.ensure_session().await?;
        session
            .unpause(&handle)
            .await
            .map_err(|e| AppError::msg(format!("Resume failed: {e}")))?;
        self.seed_stop.lock().remove(id);
        let stats = handle.stats();
        let status = if stats.finished { "seeding" } else { "downloading" };
        sqlx::query("UPDATE torrents SET paused=0, status=? WHERE id=?")
            .bind(status)
            .bind(id)
            .execute(&self.db)
            .await?;
        log_event(&self.db, None, Some(id), "torrent-resumed", None).await?;
        Ok(())
    }

    /// Re-attempts a torrent that failed to add (for example because files were
    /// locked or the network was down). Uses the saved .torrent metadata when
    /// available, falling back to the magnet link, and resumes from existing
    /// files on disk.
    pub async fn retry(self: &Arc<Self>, id: &str) -> AppResult<()> {
        let row = self.get_torrent_row(id).await?;
        if self.handles.lock().contains_key(id) {
            return Err(AppError::invalid("Torrent is already running"));
        }
        let add_source = if let Some(path) = row
            .torrent_file_path
            .as_deref()
            .filter(|p| Path::new(p).is_file())
        {
            let bytes = std::fs::read(path)?;
            if bytes.is_empty() {
                return Err(AppError::invalid("Saved .torrent metadata is empty"));
            }
            AddSource::Bytes(bytes)
        } else if let Some(m) = row.magnet.clone().filter(|m| !m.trim().is_empty()) {
            AddSource::Magnet(m)
        } else {
            return Err(AppError::invalid(
                "No saved .torrent file or magnet link to retry with",
            ));
        };
        let only_files: Option<Vec<usize>> = row
            .only_files
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok());
        sqlx::query("UPDATE torrents SET status='metadata', error=NULL WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await?;
        log_event(&self.db, None, Some(id), "torrent-retry", Some(&row.name)).await?;
        let engine = self.clone();
        let id_c = id.to_string();
        let dest_dir = PathBuf::from(&row.dest_dir);
        let paused = row.paused;
        tokio::spawn(async move {
            resolve_and_add(engine, id_c, add_source, dest_dir, only_files, paused, None).await;
        });
        Ok(())
    }

    pub async fn remove(self: &Arc<Self>, id: &str, delete_files: bool) -> AppResult<()> {
        let handle = self.handles.lock().remove(id);
        let row = self.get_torrent_row(id).await.ok();
        if let Some(handle) = handle {
            if let Ok(session) = self.ensure_session().await {
                let _ = session
                    .delete(TorrentIdOrHash::Id(handle.id()), delete_files)
                    .await;
            }
        }
        if let Some(row) = &row {
            if let Some(p) = &row.torrent_file_path {
                let _ = std::fs::remove_file(Path::new(p));
            }
        }
        sqlx::query("DELETE FROM download_files WHERE torrent_id=?")
            .bind(id)
            .execute(&self.db)
            .await?;
        sqlx::query("DELETE FROM torrents WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await?;
        self.last.lock().remove(id);
        self.seed_stop.lock().remove(id);
        self.runtime.lock().remove(id);
        let detail = row.map(|r| r.name).unwrap_or_else(|| id.to_string());
        log_event(
            &self.db,
            None,
            None,
            "torrent-removed",
            Some(&format!("{detail}{}", if delete_files { " (files deleted)" } else { "" })),
        )
        .await?;
        Ok(())
    }

    pub async fn set_files(self: &Arc<Self>, id: &str, indices: Vec<usize>) -> AppResult<Torrent> {
        let handle = self.handle(id)?;
        let session = self.ensure_session().await?;
        let row = self.get_torrent_row(id).await?;
        let existing: Vec<TorrentFile> = row
            .files_json
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok())
            .unwrap_or_default();
        if existing.is_empty() {
            return Err(AppError::invalid("Torrent metadata is not ready yet"));
        }
        let mut set = HashSet::new();
        for i in indices {
            if i >= existing.len() {
                return Err(AppError::invalid("File index out of range"));
            }
            set.insert(i);
        }
        if set.is_empty() {
            return Err(AppError::invalid("Select at least one file"));
        }
        let all_selected = set.len() == existing.len();
        session
            .update_only_files(&handle, &set)
            .await
            .map_err(|e| AppError::msg(format!("Could not change file selection: {e}")))?;
        let only_json = if all_selected {
            None
        } else {
            let mut v: Vec<usize> = set.iter().copied().collect();
            v.sort_unstable();
            serde_json::to_string(&v).ok()
        };
        let mut files = existing;
        for f in &mut files {
            f.selected = set.contains(&f.index);
        }
        let files_json = serde_json::to_string(&files).ok();
        let total: i64 = files
            .iter()
            .filter(|f| f.selected)
            .map(|f| f.size as i64)
            .sum();
        sqlx::query(
            "UPDATE torrents SET only_files=?, files_json=?, total_size=? WHERE id=?",
        )
        .bind(&only_json)
        .bind(&files_json)
        .bind(total)
        .bind(id)
        .execute(&self.db)
        .await?;
        replace_download_files(&self.db, id, &files).await?;
        log_event(
            &self.db,
            None,
            Some(id),
            "torrent-files-changed",
            Some(&format!("{} of {} files selected", files.iter().filter(|f| f.selected).count(), files.len())),
        )
        .await?;
        self.get_torrent_row(id).await
    }

    /// Forces piece re-verification by re-adding the torrent with the same
    /// files and overwrite enabled.
    pub async fn verify(self: &Arc<Self>, id: &str) -> AppResult<()> {
        let row = self.get_torrent_row(id).await?;
        let Some(path) = row.torrent_file_path.as_ref().filter(|p| Path::new(p).is_file()) else {
            return Err(AppError::invalid(
                "Torrent metadata has not been saved yet; try again once metadata is resolved",
            ));
        };
        let bytes = std::fs::read(path)?;
        let only_files: Option<Vec<usize>> = row
            .only_files
            .as_deref()
            .and_then(|j| serde_json::from_str(j).ok());
        let session = self.ensure_session().await?;
        let existing_handle = self.handles.lock().get(id).cloned();
        if let Some(handle) = existing_handle {
            let _ = session.delete(TorrentIdOrHash::Id(handle.id()), false).await;
        }
        self.handles.lock().remove(id);
        self.last.lock().remove(id);
        self.seed_stop.lock().remove(id);
        sqlx::query("UPDATE torrents SET status='checking', error=NULL WHERE id=?")
            .bind(id)
            .execute(&self.db)
            .await?;
        let opts = AddTorrentOptions {
            output_folder: Some(row.dest_dir.clone()),
            paused: row.paused,
            only_files,
            overwrite: true,
            disable_trackers: !(self.settings.read().enable_http_trackers
                || self.settings.read().enable_udp_trackers),
            ..Default::default()
        };
        let resp = session
            .add_torrent(AddTorrent::from_bytes(Bytes::from(bytes)), Some(opts))
            .await
            .map_err(|e| AppError::msg(format!("Verification failed to start: {e}")))?;
        if let Some(handle) = resp.into_handle() {
            self.handles.lock().insert(id.to_string(), handle);
        }
        log_event(&self.db, None, Some(id), "torrent-verify", Some("piece verification started")).await?;
        Ok(())
    }

    // ───────────────────────────── Tick ─────────────────────────────

    pub async fn tick(&self) {
        let session = match self.session.read().await.clone() {
            Some(s) => s,
            None => return,
        };
        let rows: Vec<Torrent> = match sqlx::query_as::<_, Torrent>("SELECT * FROM torrents").fetch_all(&self.db).await {
            Ok(r) => r,
            Err(_) => return,
        };
        let handles: Vec<(String, Arc<ManagedTorrent>)> = self
            .handles
            .lock()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        let s = self.settings.read().clone();
        let now = chrono::Utc::now();
        let now_iso = now.to_rfc3339();
        let mut updates: Vec<TorrentUpdate> = Vec::new();
        let mut runtime: HashMap<String, RuntimeStats> = HashMap::new();

        for (id, handle) in &handles {
            let Some(row) = rows.iter().find(|r| r.id == *id) else {
                continue;
            };
            let stats = handle.stats();
            let (prev_in, prev_out) = {
                let mut last = self.last.lock();
                let prev = last.get(id).copied().unwrap_or((0, 0));
                last.insert(id.clone(), (stats.progress_bytes, stats.uploaded_bytes));
                prev
            };
            self.monitor.add_rx(stats.progress_bytes.saturating_sub(prev_in));
            self.monitor.add_tx(stats.uploaded_bytes.saturating_sub(prev_out));

            let live = stats.live.as_ref();
            let down_speed = live
                .map(|l| (l.download_speed.mbps.max(0.0) * 1024.0 * 1024.0) as u64)
                .unwrap_or(0);
            let up_speed = live
                .map(|l| (l.upload_speed.mbps.max(0.0) * 1024.0 * 1024.0) as u64)
                .unwrap_or(0);
            let (seeders, connections, seen) = match live {
                Some(l) => (
                    l.snapshot.peer_stats.live_seeders as i64,
                    l.snapshot.peer_stats.live as i64,
                    l.snapshot.peer_stats.seen as i64,
                ),
                None => (0, 0, 0),
            };
            let progress = if stats.total_bytes > 0 {
                (stats.progress_bytes as f64 / stats.total_bytes as f64).clamp(0.0, 1.0)
            } else if stats.finished {
                1.0
            } else {
                0.0
            };
            let ratio = if stats.progress_bytes > 0 {
                stats.uploaded_bytes as f64 / stats.progress_bytes as f64
            } else if stats.uploaded_bytes > 0 {
                stats.uploaded_bytes as f64 / stats.total_bytes.max(1) as f64
            } else {
                0.0
            };
            let eta = if !stats.finished && down_speed > 0 {
                Some(((stats.total_bytes.saturating_sub(stats.progress_bytes)) / down_speed) as i64)
            } else {
                None
            };

            // Seeding policy: stop when the ratio or time limit is reached, or
            // when seeding after completion is disabled.
            let seed_hit = if stats.finished && !handle.is_paused() {
                let ratio_hit = s.seed_ratio_limit > 0.0 && ratio >= s.seed_ratio_limit;
                let time_hit = s.seed_time_limit_minutes > 0
                    && row
                        .seeding_since
                        .as_deref()
                        .and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok())
                        .map(|t| {
                            (now.signed_duration_since(t.with_timezone(&chrono::Utc))).num_minutes().max(0) as u64
                                >= s.seed_time_limit_minutes
                        })
                        .unwrap_or(false);
                !s.seed_after_complete || ratio_hit || time_hit
            } else {
                false
            };
            if seed_hit && !self.seed_stop.lock().contains(id) {
                self.seed_stop.lock().insert(id.clone());
                let _ = session.pause(handle).await;
                let _ = log_event(
                    &self.db,
                    None,
                    Some(id),
                    "torrent-seeding-stopped",
                    Some(if !s.seed_after_complete {
                        "seeding after completion is disabled"
                    } else if s.seed_ratio_limit > 0.0 && ratio >= s.seed_ratio_limit {
                        "ratio limit reached"
                    } else {
                        "seeding time limit reached"
                    }),
                )
                .await;
            }
            let auto_stopped = self.seed_stop.lock().contains(id);
            let paused_now = handle.is_paused();

            let status = if stats.error.is_some() {
                "error"
            } else if stats.finished {
                if paused_now {
                    if auto_stopped || !s.seed_after_complete {
                        "completed"
                    } else {
                        "paused"
                    }
                } else if s.seed_after_complete && !auto_stopped {
                    "seeding"
                } else {
                    "completed"
                }
            } else if paused_now {
                "paused"
            } else {
                match stats.state {
                    TorrentStatsState::Initializing { .. } => "checking",
                    TorrentStatsState::Live => "downloading",
                    TorrentStatsState::Paused => "paused",
                    TorrentStatsState::Error => "error",
                }
            };
            let status = match (row.status.as_str(), status) {
                ("paused", "checking") if row.paused => "paused",
                (_, st) => st,
            };

            let only: Option<Vec<usize>> = row
                .only_files
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok());
            let only_set: Option<HashSet<usize>> = only.as_ref().map(|v| v.iter().copied().collect());
            let files = files_from_handle_progress(handle, only_set.as_ref(), &stats.file_progress);
            let files_json = if files.is_empty() {
                row.files_json.clone()
            } else {
                serde_json::to_string(&files).ok()
            };
            let trackers = trackers_of(handle);
            let trackers_json = serde_json::to_string(&trackers).ok();
            let tracker_status = if !trackers.is_empty() && connections > 0 {
                format!("{} tracker(s) · {} live connection(s)", trackers.len(), connections)
            } else if !trackers.is_empty() {
                format!("{} tracker(s) · discovering peers", trackers.len())
            } else if s.enable_dht {
                "DHT peer discovery".to_string()
            } else {
                "No trackers".to_string()
            };
            let name = handle.name().unwrap_or_else(|| row.name.clone());
            let info_hash = handle.info_hash().as_string();
            let just_completed = if stats.finished && row.completed_at.is_none() {
                Some(now_iso.clone())
            } else {
                None
            };
            let seeding_since = if stats.finished && row.seeding_since.is_none() && status == "seeding" {
                Some(now_iso.clone())
            } else {
                None
            };
            let torrent_file_path = if row.torrent_file_path.is_none() || !row.torrent_file_path.as_ref().map(|p| Path::new(p).is_file()).unwrap_or(false) {
                if let Ok(bytes) = handle.with_metadata(|m| m.torrent_bytes.clone()) {
                    let p = self.torrents_dir.join(format!("{id}.torrent"));
                    if std::fs::write(&p, &bytes).is_ok() {
                        Some(p.to_string_lossy().to_string())
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };
            let total_size = if stats.total_bytes > 0 {
                stats.total_bytes as i64
            } else {
                files.iter().filter(|f| f.selected).map(|f| f.size as i64).sum()
            };

            runtime.insert(
                id.clone(),
                RuntimeStats {
                    download_speed: down_speed as i64,
                    upload_speed: up_speed as i64,
                    seeders,
                    peers: seen.saturating_sub(seeders).max(0),
                    connections,
                    eta,
                    tracker_status,
                    output_folder: handle.output_folder().to_string_lossy().to_string(),
                    session_id: Some(handle.id()),
                    connected_peers: collect_peers(handle, &self.geo),
                },
            );

            updates.push(TorrentUpdate {
                id: id.clone(),
                name,
                info_hash,
                status: status.to_string(),
                paused: paused_now,
                total_size,
                downloaded: stats.progress_bytes as i64,
                uploaded: stats.uploaded_bytes as i64,
                progress,
                ratio,
                files_json,
                trackers_json,
                just_completed,
                seeding_since,
                error: stats.error.clone(),
                torrent_file_path,
            });
        }

        *self.runtime.lock() = runtime;

        for u in updates {
            let _ = sqlx::query(
                "UPDATE torrents SET name=?, info_hash=?, status=?, paused=?, total_size=?, downloaded=?, uploaded=?, \
                 progress=?, ratio=?, files_json=COALESCE(?, files_json), trackers_json=COALESCE(?, trackers_json), \
                 completed_at=COALESCE(completed_at, ?), seeding_since=COALESCE(seeding_since, ?), error=?, \
                 torrent_file_path=COALESCE(?, torrent_file_path) WHERE id=?",
            )
            .bind(&u.name)
            .bind(&u.info_hash)
            .bind(&u.status)
            .bind(u.paused)
            .bind(u.total_size)
            .bind(u.downloaded)
            .bind(u.uploaded)
            .bind(u.progress)
            .bind(u.ratio)
            .bind(&u.files_json)
            .bind(&u.trackers_json)
            .bind(&u.just_completed)
            .bind(&u.seeding_since)
            .bind(&u.error)
            .bind(&u.torrent_file_path)
            .bind(&u.id)
            .execute(&self.db)
            .await;

            if let Some(ts) = &u.just_completed {
                let _ = log_event(&self.db, None, Some(&u.id), "torrent-completed", Some(&u.name)).await;
                if self.settings.read().notifications {
                    self.notifier.send("success",
                        "Torrent complete",
                        &format!("{} — {}", u.name, if u.status == "seeding" { "seeding" } else { "ready" }),
                        Some(&u.id),
                    );
                }
                let _ = ts;
            }
            // Keep the per-file table in sync at completion and on selection change.
            if u.just_completed.is_some() {
                if let Some(files_json) = &u.files_json {
                    if let Ok(files) = serde_json::from_str::<Vec<TorrentFile>>(files_json) {
                        let _ = replace_download_files(&self.db, &u.id, &files).await;
                    }
                }
            }
        }
        // Remove runtime entries for torrents without handles.
        let live_ids: HashSet<String> = handles.iter().map(|(k, _)| k.clone()).collect();
        self.runtime.lock().retain(|k, _| live_ids.contains(k));
    }

    // ───────────────────────────── Views ─────────────────────────────

    pub async fn list_views(&self) -> AppResult<Vec<TorrentView>> {
        let rows: Vec<Torrent> = sqlx::query_as::<_, Torrent>(
            "SELECT * FROM torrents ORDER BY added_at DESC",
        )
        .fetch_all(&self.db)
        .await?;
        let runtime = self.runtime.lock().clone();
        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let rt = runtime.get(&row.id).cloned().unwrap_or_default();
            let files: Vec<TorrentFile> = row
                .files_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_default();
            let trackers: Vec<String> = row
                .trackers_json
                .as_deref()
                .and_then(|j| serde_json::from_str(j).ok())
                .unwrap_or_default();
            let output_folder = if rt.output_folder.is_empty() {
                row.dest_dir.clone()
            } else {
                rt.output_folder.clone()
            };
            let tracker_status = if rt.tracker_status.is_empty() {
                if row.status == "metadata" {
                    "Resolving metadata".to_string()
                } else if trackers.is_empty() {
                    "No trackers".to_string()
                } else {
                    format!("{} tracker(s)", trackers.len())
                }
            } else {
                rt.tracker_status.clone()
            };
            out.push(TorrentView {
                torrent: row,
                download_speed: rt.download_speed,
                upload_speed: rt.upload_speed,
                seeders: rt.seeders,
                peers: rt.peers,
                connections: rt.connections,
                eta: rt.eta,
                tracker_status,
                trackers,
                files,
                output_folder,
                session_id: rt.session_id,
                connected_peers: rt.connected_peers.clone(),
            });
        }
        Ok(out)
    }

    /// Geolocates the public IPs of live peer connections via ip-api.com's batch
    /// endpoint (max 100 addresses per request). Results are cached per IP and
    /// merged into the runtime peer list so the next snapshot carries them.
    pub async fn lookup_peers(
        &self,
        id: &str,
        client: &reqwest::Client,
        refresh: bool,
    ) -> AppResult<Vec<PeerInfo>> {
        let current: Vec<PeerInfo> = {
            let rt = self.runtime.lock();
            rt.get(id).map(|r| r.connected_peers.clone()).unwrap_or_default()
        };
        let mut to_lookup: Vec<String> = Vec::new();
        {
            let cache = self.geo.lock();
            for p in &current {
                if p.private || p.ip.is_empty() {
                    continue;
                }
                if (refresh || !cache.contains_key(&p.ip)) && !to_lookup.contains(&p.ip) {
                    to_lookup.push(p.ip.clone());
                }
            }
        }
        for chunk in to_lookup.chunks(100) {
            let body: Vec<serde_json::Value> = chunk
                .iter()
                .map(|ip| serde_json::json!({ "query": ip }))
                .collect();
            let res = client
                .post("http://ip-api.com/batch?fields=status,message,country,countryCode,regionName,city,isp,lat,lon,query")
                .json(&body)
                .timeout(std::time::Duration::from_secs(15))
                .send()
                .await
                .map_err(|e| AppError::msg(format!("Peer location lookup failed: {e}")))?;
            if !res.status().is_success() {
                return Err(AppError::msg(format!(
                    "Peer location lookup failed: HTTP {}",
                    res.status().as_u16()
                )));
            }
            let items: Vec<serde_json::Value> = res
                .json()
                .await
                .map_err(|e| AppError::msg(format!("Peer location lookup returned invalid data: {e}")))?;
            let mut cache = self.geo.lock();
            for item in items {
                let ip = item
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if ip.is_empty() {
                    continue;
                }
                let ok = item.get("status").and_then(|v| v.as_str()) == Some("success");
                let text = |key: &str| -> Option<String> {
                    if !ok {
                        return None;
                    }
                    item.get(key)
                        .and_then(|v| v.as_str())
                        .map(String::from)
                        .filter(|v| !v.trim().is_empty())
                };
                let number = |key: &str| -> Option<f64> {
                    if !ok {
                        return None;
                    }
                    item.get(key).and_then(|v| v.as_f64())
                };
                cache.insert(
                    ip.clone(),
                    PeerInfo {
                        ip,
                        located: true,
                        country: text("country"),
                        country_code: text("countryCode"),
                        region: text("regionName"),
                        city: text("city"),
                        isp: text("isp"),
                        lat: number("lat"),
                        lon: number("lon"),
                        ..Default::default()
                    },
                );
            }
        }
        let mut out: Vec<PeerInfo> = Vec::new();
        {
            let cache = self.geo.lock();
            let mut rt = self.runtime.lock();
            if let Some(stats) = rt.get_mut(id) {
                for p in stats.connected_peers.iter_mut() {
                    if !p.private {
                        if let Some(g) = cache.get(&p.ip) {
                            p.located = true;
                            p.country = g.country.clone();
                            p.country_code = g.country_code.clone();
                            p.region = g.region.clone();
                            p.city = g.city.clone();
                            p.isp = g.isp.clone();
                            p.lat = g.lat;
                            p.lon = g.lon;
                        }
                    }
                    out.push(p.clone());
                }
            }
        }
        if out.is_empty() {
            out = current;
        }
        Ok(out)
    }

    pub fn torrent_totals(&self) -> (u64, u64, i64, i64) {
        // (down speed, up speed, seeders, peers) across active torrents
        let rt = self.runtime.lock();
        let mut down = 0u64;
        let mut up = 0u64;
        let mut seeders = 0i64;
        let mut peers = 0i64;
        for r in rt.values() {
            down += r.download_speed.max(0) as u64;
            up += r.upload_speed.max(0) as u64;
            seeders += r.seeders.max(0);
            peers += r.peers.max(0);
        }
        (down, up, seeders, peers)
    }

    pub fn torrent_connections(&self) -> u32 {
        self.runtime
            .lock()
            .values()
            .map(|r| r.connections.max(0) as u32)
            .sum()
    }
}

// ───────────────────────────── Free functions ─────────────────────────────

#[allow(clippy::too_many_arguments)]
async fn resolve_and_add(
    engine: Arc<TorrentEngine>,
    id: String,
    source: AddSource,
    dest_dir: PathBuf,
    only_files: Option<Vec<usize>>,
    paused: bool,
    initial_peers: Option<Vec<std::net::SocketAddr>>,
) {
    let result = async {
        let session = engine.ensure_session().await?;
        let s = engine.settings.read().clone();
        let opts = AddTorrentOptions {
            output_folder: Some(dest_dir.to_string_lossy().to_string()),
            paused,
            only_files: only_files.clone(),
            // Torrent files live in a torrent-managed folder and are re-checked
            // piece by piece. Opening existing files lets a re-added torrent or
            // leftover partial data verify/resume instead of failing with
            // "error creating a new file (because allow_overwrite = false)".
            overwrite: true,
            disable_trackers: !(s.enable_http_trackers || s.enable_udp_trackers),
            peer_limit: Some(s.max_peers_per_torrent.clamp(10, 2000) as usize),
            initial_peers,
            ..Default::default()
        };
        let add = match source {
            AddSource::Magnet(m) => AddTorrent::from_url(m),
            AddSource::Bytes(b) => AddTorrent::from_bytes(Bytes::from(b)),
        };
        let resp: AddTorrentResponse = session
            .add_torrent(add, Some(opts))
            .await
            .map_err(|e| AppError::msg(format!("Failed to add torrent: {e}")))?;
        let handle = resp
            .into_handle()
            .ok_or_else(|| AppError::msg("Torrent handle unavailable"))?;
        Ok::<_, AppError>(handle)
    }
    .await;

    match result {
        Ok(handle) => {
            let name = handle
                .name()
                .filter(|n| !n.trim().is_empty())
                .unwrap_or_else(|| "Torrent".to_string());
            let info_hash = handle.info_hash().as_string();
            let only_set: Option<HashSet<usize>> = only_files
                .as_ref()
                .map(|v| v.iter().copied().collect());
            let files = files_from_handle_progress(&handle, only_set.as_ref(), &[]);
            let total: i64 = files
                .iter()
                .filter(|f| only_set.as_ref().map(|s| s.contains(&f.index)).unwrap_or(true))
                .map(|f| f.size as i64)
                .sum();
            let files_json = serde_json::to_string(&files).ok();
            let trackers = trackers_of(&handle);
            let trackers_json = serde_json::to_string(&trackers).ok();
            let mut saved = None;
            if let Ok(bytes) = handle.with_metadata(|m| m.torrent_bytes.clone()) {
                let _ = ensure_dir(&engine.torrents_dir);
                let p = engine.torrents_dir.join(format!("{id}.torrent"));
                if std::fs::write(&p, &bytes).is_ok() {
                    saved = Some(p.to_string_lossy().to_string());
                }
            }
            let status = if paused { "paused" } else { "downloading" };
            let res = sqlx::query(
                "UPDATE torrents SET name=?, info_hash=?, torrent_file_path=COALESCE(?, torrent_file_path), \
                 total_size=?, files_json=?, trackers_json=?, status=?, error=NULL WHERE id=?",
            )
            .bind(&name)
            .bind(&info_hash)
            .bind(&saved)
            .bind(total)
            .bind(&files_json)
            .bind(&trackers_json)
            .bind(status)
            .bind(&id)
            .execute(&engine.db)
            .await;
            if res.is_ok() {
                engine.handles.lock().insert(id.clone(), handle);
                let _ = replace_download_files(&engine.db, &id, &files).await;
                let _ = log_event(&engine.db, None, Some(&id), "torrent-resolved", Some(&format!("{name} ({info_hash})"))).await;
            }
        }
        Err(e) => {
            let _ = sqlx::query("UPDATE torrents SET status='error', error=? WHERE id=?")
                .bind(e.to_string())
                .bind(&id)
                .execute(&engine.db)
                .await;
            let _ = log_event(&engine.db, None, Some(&id), "torrent-error", Some(&e.to_string())).await;
            if engine.settings.read().notifications {
                engine.notifier.send("error",
                    "Torrent failed",
                    &e.to_string(),
                    Some(&id),
                );
            }
        }
    }
}

fn files_from_handle(handle: &Arc<ManagedTorrent>, only: Option<&Vec<usize>>) -> Vec<TorrentFile> {
    let set: Option<HashSet<usize>> = only.map(|v| v.iter().copied().collect());
    files_from_handle_progress(handle, set.as_ref(), &[])
}

fn files_from_handle_progress(
    handle: &Arc<ManagedTorrent>,
    only: Option<&HashSet<usize>>,
    progress: &[u64],
) -> Vec<TorrentFile> {
    let mut out = Vec::new();
    let _ = handle.with_metadata(|m| {
        for (i, fi) in m.file_infos.iter().enumerate() {
            let selected = only.map(|s| s.contains(&i)).unwrap_or(true);
            out.push(TorrentFile {
                index: i,
                path: fi.relative_filename.to_string_lossy().replace('\\', "/"),
                size: fi.len,
                selected,
                progress: if selected { progress.get(i).copied().unwrap_or(0) } else { 0 },
            });
        }
    });
    out
}

fn trackers_of(handle: &Arc<ManagedTorrent>) -> Vec<String> {
    let mut v: Vec<String> = handle
        .shared
        .trackers
        .iter()
        .map(|u| u.to_string())
        .collect();
    v.sort();
    v
}

async fn replace_download_files(db: &SqlitePool, torrent_id: &str, files: &[TorrentFile]) -> AppResult<()> {
    let mut tx = db.begin().await?;
    sqlx::query("DELETE FROM download_files WHERE torrent_id=?")
        .bind(torrent_id)
        .execute(&mut *tx)
        .await?;
    for f in files {
        sqlx::query(
            "INSERT INTO download_files(torrent_id, file_index, path, size, selected) VALUES(?, ?, ?, ?, ?)",
        )
        .bind(torrent_id)
        .bind(f.index as i64)
        .bind(&f.path)
        .bind(f.size as i64)
        .bind(f.selected)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}


fn split_socket_addr(addr: &str) -> (String, u16) {
    if let Some(stripped) = addr.strip_prefix('[') {
        if let Some((host, rest)) = stripped.split_once("]:") {
            return (host.to_string(), rest.parse().unwrap_or(0));
        }
    }
    match addr.rsplit_once(':') {
        Some((host, port)) => (
            host.trim_matches(['[', ']']).to_string(),
            port.parse().unwrap_or(0),
        ),
        None => (addr.to_string(), 0),
    }
}

/// Canonical text form of an IP address; IPv4-mapped IPv6 (as reported by
/// dual-stack sockets) is folded back to plain IPv4.
fn normalize_ip(raw: &str) -> String {
    match raw.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V6(v6)) => match v6.to_ipv4_mapped() {
            Some(v4) => v4.to_string(),
            None => v6.to_string(),
        },
        Ok(other) => other.to_string(),
        Err(_) => raw.to_string(),
    }
}

/// True for loopback, RFC1918, CGNAT, link-local, multicast, unspecified,
/// IPv6 unique-local and IPv4-mapped private addresses.
pub fn is_private_ip(ip: &str) -> bool {
    match ip.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(v4)) => {
            let o = v4.octets();
            v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || (o[0] == 100 && (64..=127).contains(&o[1]))
        }
        Ok(std::net::IpAddr::V6(v6)) => {
            let seg = v6.segments();
            v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || (seg[0] & 0xfe00) == 0xfc00
                || (seg[0] & 0xffc0) == 0xfe80
                || v6
                    .to_ipv4_mapped()
                    .map(|v4| v4.is_loopback() || v4.is_private() || v4.is_link_local())
                    .unwrap_or(false)
        }
        Err(_) => true,
    }
}

/// Builds the live peer list for a torrent from the engine's per-peer stats and
/// merges any cached geographic information.
fn collect_peers(handle: &Arc<ManagedTorrent>, geo: &Mutex<HashMap<String, PeerInfo>>) -> Vec<PeerInfo> {
    let mut list: Vec<PeerInfo> = Vec::new();
    if let Some(live) = handle.live() {
        let snapshot = live.per_peer_stats_snapshot(Default::default());
        let cache = geo.lock();
        for (addr, ps) in snapshot.peers {
            let (ip, port) = split_socket_addr(&addr);
            let ip = normalize_ip(&ip);
            let private = is_private_ip(&ip);
            let incoming = ps.counters.incoming_connections > 0;
            let mut info = PeerInfo {
                address: addr,
                ip: ip.clone(),
                port,
                client: ps.client_name.clone().filter(|c| !c.trim().is_empty()),
                connection: ps.conn_kind.map(|k| format!("{k:?}").to_lowercase()),
                direction: Some(if incoming {
                    "incoming".to_string()
                } else {
                    "outgoing".to_string()
                }),
                private,
                located: private,
                country: if private { Some("Local network".to_string()) } else { None },
                country_code: if private { Some("LAN".to_string()) } else { None },
                region: None,
                city: None,
                isp: None,
                lat: None,
                lon: None,
            };
            if !private {
                if let Some(g) = cache.get(&ip) {
                    info.located = g.located;
                    info.country = g.country.clone();
                    info.country_code = g.country_code.clone();
                    info.region = g.region.clone();
                    info.city = g.city.clone();
                    info.isp = g.isp.clone();
                    info.lat = g.lat;
                    info.lon = g.lon;
                }
            }
            list.push(info);
        }
    }
    list.sort_by(|a, b| a.ip.cmp(&b.ip).then(a.port.cmp(&b.port)));
    list
}
