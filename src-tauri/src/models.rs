use serde::{Deserialize, Serialize};

// ───────────────────────────── Direct downloads ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Download {
    pub id: String,
    pub url: String,
    pub final_url: Option<String>,
    pub filename: String,
    pub dest_dir: String,
    pub file_path: String,
    pub temp_path: String,
    pub kind: String,
    pub status: String,
    pub total_size: Option<i64>,
    pub downloaded: i64,
    pub speed: i64,
    pub priority: i64,
    pub category: String,
    pub mime: Option<String>,
    pub resumable: bool,
    pub connections: i64,
    pub segments_json: Option<String>,
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    pub checksum: Option<String>,
    pub sha256: Option<String>,
    pub error: Option<String>,
    pub retries: i64,
    pub max_retries: i64,
    pub retry_interval: i64,
    pub speed_limit: Option<i64>,
    pub created_at: String,
    pub started_at: Option<String>,
    pub completed_at: Option<String>,
    pub updated_at: String,
    pub referer: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AddDownloadRequest {
    pub url: String,
    pub dest_dir: Option<String>,
    pub filename: Option<String>,
    pub priority: Option<i64>,
    pub category: Option<String>,
    pub checksum: Option<String>,
    pub max_retries: Option<i64>,
    pub retry_interval: Option<i64>,
    pub speed_limit: Option<i64>,
    pub connections: Option<i64>,
    pub referer: Option<String>,
    pub source: Option<String>,
    /// Start immediately (subject to queue limits). Defaults to true.
    pub start: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DuplicateInfo {
    pub duplicate: bool,
    pub download_id: Option<String>,
    pub status: Option<String>,
    pub file_exists: bool,
}

// ─────────────────────────────── Torrents ───────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Torrent {
    pub id: String,
    pub name: String,
    pub info_hash: String,
    pub magnet: Option<String>,
    pub torrent_file_path: Option<String>,
    pub dest_dir: String,
    pub status: String,
    pub paused: bool,
    pub total_size: i64,
    pub downloaded: i64,
    pub uploaded: i64,
    pub progress: f64,
    pub ratio: f64,
    pub files_json: Option<String>,
    pub only_files: Option<String>,
    pub trackers_json: Option<String>,
    pub added_at: String,
    pub completed_at: Option<String>,
    pub seeding_since: Option<String>,
    pub error: Option<String>,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentFile {
    pub index: usize,
    pub path: String,
    pub size: u64,
    pub selected: bool,
    #[serde(default)]
    pub progress: u64,
}

/// One live BitTorrent peer connection with optional IP geolocation.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PeerInfo {
    /// Remote socket address ("1.2.3.4:6881" or "[2001:db8::1]:6881").
    pub address: String,
    pub ip: String,
    pub port: u16,
    /// Client name from the BitTorrent handshake, when sent.
    pub client: Option<String>,
    /// "tcp" | "utp" | "socks"
    pub connection: Option<String>,
    /// "incoming" (they connected to us) or "outgoing" (we dialled them).
    pub direction: Option<String>,
    /// True for loopback, LAN, link-local and other non-public addresses.
    pub private: bool,
    /// True once a location lookup ran (or the address is private).
    pub located: bool,
    pub country: Option<String>,
    pub country_code: Option<String>,
    pub region: Option<String>,
    pub city: Option<String>,
    pub isp: Option<String>,
    /// Approximate coordinates from the geolocation provider, used for map links.
    pub lat: Option<f64>,
    pub lon: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TorrentView {
    #[serde(flatten)]
    pub torrent: Torrent,
    pub download_speed: i64,
    pub upload_speed: i64,
    pub seeders: i64,
    pub peers: i64,
    pub connections: i64,
    pub eta: Option<i64>,
    pub tracker_status: String,
    pub trackers: Vec<String>,
    pub files: Vec<TorrentFile>,
    pub output_folder: String,
    pub session_id: Option<usize>,
    /// Live peer connections with IP addresses and (after a lookup) approximate region.
    pub connected_peers: Vec<PeerInfo>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddTorrentRequest {
    /// Magnet URI, local .torrent path, or (for `source_url`) a URL to a .torrent file.
    pub source: String,
    /// "magnet" | "file" | "url"
    pub kind: String,
    pub dest_dir: Option<String>,
    pub only_files: Option<Vec<usize>>,
    pub paused: Option<bool>,
    /// Optional direct peer addresses ("ip:port"), useful for LAN transfers and tests.
    #[serde(default)]
    pub initial_peers: Option<Vec<String>>,
}

// ───────────────────────────── Website extractor ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedLink {
    pub url: String,
    pub filename: String,
    pub ext: String,
    pub kind: String,
    pub size: Option<u64>,
    pub content_type: Option<String>,
    pub source: String,
    pub category: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractResult {
    pub page_url: String,
    pub page_title: String,
    pub links: Vec<ExtractedLink>,
    pub total_candidates: usize,
    pub duplicates_removed: usize,
    pub probed: bool,
}

// ───────────────────────────── Categories ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Category {
    pub id: String,
    pub name: String,
    pub extensions: Vec<String>,
    pub folder: String,
    pub icon: String,
    pub is_builtin: bool,
    pub sort_order: i64,
    pub count: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryInput {
    pub id: Option<String>,
    pub name: String,
    pub extensions: Vec<String>,
    pub folder: String,
    pub icon: Option<String>,
}

// ───────────────────────────── Scheduler ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// start_queue | pause_queue | add_download | set_bandwidth | shutdown
    pub action: String,
    /// One-shot ISO-8601 local datetime for the next run.
    pub run_at: Option<String>,
    /// "HH:MM" daily/selected-days trigger.
    pub time_of_day: Option<String>,
    /// Comma-separated weekday numbers 0=Sun..6=Sat, empty = every day.
    pub days: Option<String>,
    pub download_id: Option<String>,
    pub url: Option<String>,
    pub dest_dir: Option<String>,
    pub down_kbps: Option<i64>,
    pub up_kbps: Option<i64>,
    pub last_run: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleInput {
    pub id: Option<String>,
    pub name: String,
    pub enabled: Option<bool>,
    pub action: String,
    pub run_at: Option<String>,
    pub time_of_day: Option<String>,
    pub days: Option<String>,
    pub download_id: Option<String>,
    pub url: Option<String>,
    pub dest_dir: Option<String>,
    pub down_kbps: Option<i64>,
    pub up_kbps: Option<i64>,
}

// ───────────────────────────── Network ─────────────────────────────

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct NetSample {
    /// Unix epoch milliseconds.
    pub ts: i64,
    pub down_speed: u64,
    pub up_speed: u64,
    pub active_connections: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct BrowserEvent {
    pub id: i64,
    pub ts: String,
    pub source: String,
    pub action: String,
    pub url: Option<String>,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEvent {
    pub id: i64,
    pub download_id: Option<String>,
    pub torrent_id: Option<String>,
    pub event: String,
    pub detail: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkDiagnostics {
    pub dns_ok: bool,
    pub dns_ms: u64,
    pub tcp_ok: bool,
    pub tcp_ms: u64,
    pub proxy_configured: bool,
    pub proxy_reachable: Option<bool>,
    pub ip_version: String,
    pub local_addresses: Vec<String>,
    pub public_ip: Option<String>,
    pub error: Option<String>,
}

// ───────────────────────────── Snapshot ─────────────────────────────

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct StatsSummary {
    pub active_downloads: i64,
    pub queued_downloads: i64,
    pub completed_downloads: i64,
    pub paused_downloads: i64,
    pub failed_downloads: i64,
    pub total_downloaded: u64,
    pub total_uploaded: u64,
    pub download_speed: u64,
    pub upload_speed: u64,
    pub active_connections: u32,
    pub torrent_active: i64,
    pub torrent_seeding: i64,
    pub torrent_completed: i64,
    pub torrent_total_size: u64,
    pub torrent_downloaded: u64,
    pub torrent_seeders: i64,
    pub torrent_peers: i64,
    pub torrent_download_speed: u64,
    pub torrent_upload_speed: u64,
    pub free_disk_bytes: u64,
    pub total_disk_bytes: u64,
    pub shutdown_armed: bool,
    pub browser_running: bool,
    pub browser_port: u16,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AppSnapshot {
    pub downloads: Vec<Download>,
    pub torrents: Vec<TorrentView>,
    pub history: Vec<NetSample>,
    pub stats: StatsSummary,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tagline: String,
    pub data_dir: String,
    pub database_path: String,
    pub database_size: u64,
    pub default_download_dir: String,
    pub default_torrent_dir: String,
    pub os: String,
    pub arch: String,
    pub browser_api_url: String,
    pub browser_token: String,
    pub browser_running: bool,
    pub torrent_listen_port: Option<u16>,
    pub dht_enabled: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserConfig {
    pub port: u16,
    pub token: String,
    pub running: bool,
    pub url: String,
    pub intercept_enabled: bool,
    pub supported_extensions: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MaintenanceReport {
    pub action: String,
    pub detail: String,
    pub freed_bytes: u64,
    pub removed_rows: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationPayload {
    pub kind: String,
    pub title: String,
    pub body: String,
    pub entity_id: Option<String>,
    pub ts: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkResult {
    pub succeeded: Vec<String>,
    pub failed: Vec<(String, String)>,
}
