use crate::browser::BrowserBridge;
use crate::engines::http::HttpEngine;
use crate::engines::torrent::TorrentEngine;
use crate::network::{Governor, NetworkMonitor};
use crate::scheduler::Scheduler;
use crate::settings::Settings;
use parking_lot::RwLock;
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Instant;
use tauri::AppHandle;

pub struct AppState {
    pub app: AppHandle,
    pub db: SqlitePool,
    pub data_dir: PathBuf,
    pub settings: Arc<RwLock<Settings>>,
    pub http: Arc<HttpEngine>,
    pub torrents: Arc<TorrentEngine>,
    pub governor: Arc<Governor>,
    pub monitor: Arc<NetworkMonitor>,
    pub browser: Arc<BrowserBridge>,
    pub scheduler: Arc<Scheduler>,
    /// User armed "shut down when all downloads finish".
    pub shutdown_armed: AtomicBool,
    /// A shutdown prompt is currently shown; holds its deadline.
    pub shutdown_deadline: parking_lot::Mutex<Option<Instant>>,
    /// Guard so the shutdown prompt is emitted once per arming.
    pub shutdown_prompted: AtomicBool,
}
