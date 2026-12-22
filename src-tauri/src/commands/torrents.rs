use crate::error::{AppError, AppResult};
use crate::models::{AddTorrentRequest, PeerInfo, Torrent, TorrentFile, TorrentView};
use crate::state::AppState;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

#[tauri::command]
pub async fn add_torrent(
    state: State<'_, Arc<AppState>>,
    req: AddTorrentRequest,
) -> AppResult<Torrent> {
    state.torrents.add_torrent(req).await
}

#[tauri::command]
pub async fn list_torrents(state: State<'_, Arc<AppState>>) -> AppResult<Vec<TorrentView>> {
    state.torrents.list_views().await
}

#[tauri::command]
pub async fn get_torrent(state: State<'_, Arc<AppState>>, id: String) -> AppResult<TorrentView> {
    state
        .torrents
        .list_views()
        .await?
        .into_iter()
        .find(|t| t.torrent.id == id)
        .ok_or_else(|| AppError::not_found("Torrent not found"))
}

#[tauri::command]
pub async fn pause_torrent(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.torrents.pause(&id).await
}

#[tauri::command]
pub async fn resume_torrent(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.torrents.resume(&id).await
}

/// Re-adds a torrent that previously failed (network error, existing/locked files…).
#[tauri::command]
pub async fn retry_torrent(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.torrents.retry(&id).await
}

#[tauri::command]
pub async fn remove_torrent(
    state: State<'_, Arc<AppState>>,
    id: String,
    delete_files: Option<bool>,
) -> AppResult<()> {
    state.torrents.remove(&id, delete_files.unwrap_or(false)).await
}

#[tauri::command]
pub async fn set_torrent_files(
    state: State<'_, Arc<AppState>>,
    id: String,
    files: Vec<usize>,
) -> AppResult<Torrent> {
    state.torrents.set_files(&id, files).await
}

#[tauri::command]
pub async fn verify_torrent(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.torrents.verify(&id).await
}

/// Geolocates the live peer IPs of a torrent (country, region, city, ISP).
/// Private addresses are reported as "Local network" without any lookup.
#[tauri::command]
pub async fn lookup_torrent_peers(
    state: State<'_, Arc<AppState>>,
    id: String,
    refresh: Option<bool>,
) -> AppResult<Vec<PeerInfo>> {
    let client = state.http.client.read().clone();
    state.torrents.lookup_peers(&id, &client, refresh.unwrap_or(false)).await
}

#[tauri::command]
pub async fn get_torrent_files(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<Vec<TorrentFile>> {
    let row = state.torrents.get_torrent_row(&id).await?;
    Ok(row
        .files_json
        .as_deref()
        .and_then(|j| serde_json::from_str(j).ok())
        .unwrap_or_default())
}

#[tauri::command]
pub async fn open_torrent_location(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<()> {
    let view = state
        .torrents
        .list_views()
        .await?
        .into_iter()
        .find(|t| t.torrent.id == id)
        .ok_or_else(|| AppError::not_found("Torrent not found"))?;
    let folder = PathBuf::from(&view.output_folder);
    let dir = if folder.is_dir() {
        folder
    } else {
        PathBuf::from(&view.torrent.dest_dir)
    };
    if !dir.exists() {
        return Err(AppError::not_found("Torrent download folder does not exist yet"));
    }
    state
        .app
        .opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::msg(e.to_string()))?;
    Ok(())
}
