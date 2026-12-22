use crate::database::log_event;
use crate::error::{AppError, AppResult};
use crate::filesystem;
use crate::models::{
    AddDownloadRequest, BulkResult, Download, DuplicateInfo, ExtractResult, HistoryEvent,
};
use crate::state::AppState;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::State;
use tauri_plugin_opener::OpenerExt;

const MAX_BULK: usize = 300;

#[tauri::command]
pub async fn add_download(
    state: State<'_, Arc<AppState>>,
    req: AddDownloadRequest,
) -> AppResult<Download> {
    state.http.add_download(req).await
}

#[tauri::command]
pub async fn list_downloads(state: State<'_, Arc<AppState>>) -> AppResult<Vec<Download>> {
    let rows = sqlx::query_as::<_, Download>(
        "SELECT * FROM downloads ORDER BY created_at DESC LIMIT 5000",
    )
    .fetch_all(&state.db)
    .await?;
    Ok(rows)
}

#[tauri::command]
pub async fn get_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<Download> {
    state.http.get_download(&id).await
}

#[tauri::command]
pub async fn get_download_logs(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<Vec<HistoryEvent>> {
    let rows = sqlx::query_as::<_, HistoryEvent>(
        "SELECT * FROM download_history WHERE download_id = ? ORDER BY id DESC LIMIT 400",
    )
    .bind(&id)
    .fetch_all(&state.db)
    .await?;
    Ok(rows)
}

#[tauri::command]
pub async fn get_recent_events(
    state: State<'_, Arc<AppState>>,
    limit: Option<i64>,
) -> AppResult<Vec<HistoryEvent>> {
    let rows = sqlx::query_as::<_, HistoryEvent>(
        "SELECT * FROM download_history ORDER BY id DESC LIMIT ?",
    )
    .bind(limit.unwrap_or(60).clamp(1, 500))
    .fetch_all(&state.db)
    .await?;
    Ok(rows)
}

#[tauri::command]
pub async fn pause_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.http.pause(&id).await
}

#[tauri::command]
pub async fn resume_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.http.resume(&id).await
}

#[tauri::command]
pub async fn stop_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.http.stop(&id).await
}

#[tauri::command]
pub async fn restart_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<()> {
    state.http.restart(&id).await
}

#[tauri::command]
pub async fn delete_download(
    state: State<'_, Arc<AppState>>,
    id: String,
    delete_file: Option<bool>,
) -> AppResult<()> {
    state.http.delete(&id, delete_file.unwrap_or(false)).await
}

#[tauri::command]
pub async fn set_download_priority(
    state: State<'_, Arc<AppState>>,
    id: String,
    priority: i64,
) -> AppResult<()> {
    state.http.set_priority(&id, priority).await
}

#[tauri::command]
pub async fn set_download_speed_limit(
    state: State<'_, Arc<AppState>>,
    id: String,
    limit_bps: Option<u64>,
) -> AppResult<Download> {
    state.http.set_speed_limit(&id, limit_bps).await?;
    state.http.get_download(&id).await
}

#[tauri::command]
pub async fn rename_download(
    state: State<'_, Arc<AppState>>,
    id: String,
    new_name: String,
) -> AppResult<Download> {
    state.http.rename(&id, &new_name).await
}

#[tauri::command]
pub async fn change_download_destination(
    state: State<'_, Arc<AppState>>,
    id: String,
    dest_dir: String,
) -> AppResult<Download> {
    state.http.change_destination(&id, &dest_dir).await
}

#[tauri::command]
pub async fn verify_download(state: State<'_, Arc<AppState>>, id: String) -> AppResult<Download> {
    let row = state.http.get_download(&id).await?;
    if row.status != "completed" {
        return Err(AppError::invalid("Only completed downloads can be verified"));
    }
    let path = PathBuf::from(&row.file_path);
    if !path.is_file() {
        return Err(AppError::msg("The downloaded file no longer exists on disk"));
    }
    let digest = filesystem::sha256_file(path).await?;
    if let Some(expected) = &row.checksum {
        if !digest.eq_ignore_ascii_case(expected) {
            let msg = format!("Checksum mismatch: expected {expected}, got {digest}");
            log_event(&state.db, Some(&id), None, "verify-failed", Some(&msg)).await?;
            return Err(AppError::msg(msg));
        }
    }
    sqlx::query("UPDATE downloads SET sha256=?, updated_at=? WHERE id=?")
        .bind(&digest)
        .bind(chrono::Utc::now().to_rfc3339())
        .bind(&id)
        .execute(&state.db)
        .await?;
    log_event(&state.db, Some(&id), None, "verified", Some(&digest)).await?;
    state.http.get_download(&id).await
}

#[tauri::command]
pub async fn check_duplicate(
    state: State<'_, Arc<AppState>>,
    url: String,
) -> AppResult<DuplicateInfo> {
    let trimmed = url.trim().to_string();
    if trimmed.is_empty() {
        return Ok(DuplicateInfo {
            duplicate: false,
            download_id: None,
            status: None,
            file_exists: false,
        });
    }
    let row: Option<(String, String, String)> = sqlx::query_as(
        "SELECT id, status, file_path FROM downloads WHERE url = ? OR final_url = ? ORDER BY created_at DESC LIMIT 1",
    )
    .bind(&trimmed)
    .bind(&trimmed)
    .fetch_optional(&state.db)
    .await?;
    match row {
        Some((id, status, file_path)) => {
            let file_exists = Path::new(&file_path).is_file();
            Ok(DuplicateInfo {
                duplicate: true,
                download_id: Some(id),
                status: Some(status),
                file_exists,
            })
        }
        None => Ok(DuplicateInfo {
            duplicate: false,
            download_id: None,
            status: None,
            file_exists: false,
        }),
    }
}

#[tauri::command]
pub async fn bulk_download_action(
    state: State<'_, Arc<AppState>>,
    ids: Vec<String>,
    action: String,
) -> AppResult<BulkResult> {
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();
    for id in ids.into_iter().take(MAX_BULK) {
        let result: AppResult<()> = match action.as_str() {
            "pause" => state.http.pause(&id).await,
            "resume" => state.http.resume(&id).await,
            "stop" => state.http.stop(&id).await,
            "restart" => state.http.restart(&id).await,
            "delete" => state.http.delete(&id, false).await,
            "delete_with_file" => state.http.delete(&id, true).await,
            other => Err(AppError::invalid(format!("Unknown bulk action '{other}'"))),
        };
        match result {
            Ok(()) => succeeded.push(id),
            Err(e) => failed.push((id, e.to_string())),
        }
    }
    Ok(BulkResult { succeeded, failed })
}

#[tauri::command]
pub async fn extract_website_links(
    state: State<'_, Arc<AppState>>,
    url: String,
    probe: Option<bool>,
) -> AppResult<ExtractResult> {
    let client = state.http.client.read().clone();
    crate::engines::website::extract_links(&client, &url, probe.unwrap_or(true)).await
}

#[tauri::command]
pub async fn download_extracted_links(
    state: State<'_, Arc<AppState>>,
    page_url: String,
    urls: Vec<String>,
    dest_dir: Option<String>,
) -> AppResult<BulkResult> {
    if urls.is_empty() {
        return Err(AppError::invalid("No files selected"));
    }
    let mut succeeded = Vec::new();
    let mut failed = Vec::new();
    for url in urls.into_iter().take(MAX_BULK) {
        let req = AddDownloadRequest {
            url,
            dest_dir: dest_dir.clone(),
            referer: Some(page_url.clone()),
            source: Some("website".into()),
            ..Default::default()
        };
        match state.http.add_download(req).await {
            Ok(d) => succeeded.push(d.id),
            Err(e) => failed.push((String::new(), e.to_string())),
        }
    }
    Ok(BulkResult { succeeded, failed })
}

#[tauri::command]
pub async fn extract_archive(
    state: State<'_, Arc<AppState>>,
    path: String,
    dest_dir: Option<String>,
) -> AppResult<String> {
    let src = PathBuf::from(&path);
    let out = filesystem::extract_archive(src, dest_dir.map(PathBuf::from)).await?;
    log_event(
        &state.db,
        None,
        None,
        "extracted",
        Some(&format!("{path} → {}", out.display())),
    )
    .await?;
    Ok(out.to_string_lossy().to_string())
}

fn parent_or_self(path: &Path) -> PathBuf {
    path.parent().map(|p| p.to_path_buf()).unwrap_or_else(|| path.to_path_buf())
}

#[tauri::command]
pub async fn open_containing_folder(
    state: State<'_, Arc<AppState>>,
    id: Option<String>,
    path: Option<String>,
) -> AppResult<()> {
    let target: PathBuf = if let Some(id) = id {
        let row = state.http.get_download(&id).await?;
        let file = PathBuf::from(&row.file_path);
        if file.is_file() {
            state
                .app
                .opener()
                .reveal_item_in_dir(&file)
                .map_err(|e| AppError::msg(e.to_string()))?;
            return Ok(());
        }
        PathBuf::from(row.dest_dir)
    } else if let Some(p) = path {
        PathBuf::from(p)
    } else {
        return Err(AppError::invalid("Nothing to open"));
    };
    let dir = if target.is_dir() { target } else { parent_or_self(&target) };
    if !dir.exists() {
        return Err(AppError::not_found(format!("Folder does not exist: {}", dir.display())));
    }
    state
        .app
        .opener()
        .open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::msg(e.to_string()))?;
    Ok(())
}

#[tauri::command]
pub async fn open_download_file(
    state: State<'_, Arc<AppState>>,
    id: String,
) -> AppResult<()> {
    let row = state.http.get_download(&id).await?;
    let file = PathBuf::from(&row.file_path);
    if !file.is_file() {
        return Err(AppError::not_found("The file no longer exists on disk"));
    }
    state
        .app
        .opener()
        .open_path(file.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| AppError::msg(e.to_string()))?;
    Ok(())
}
