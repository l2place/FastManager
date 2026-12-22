use crate::engines::http::{ActiveTask, HttpEngine};
use crate::error::{AppError, AppResult};
use crate::filesystem::{ensure_dir, file_size};
use crate::models::Download;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;
use suppaftp::tokio::AsyncFtpStream;
use suppaftp::types::FileType;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio_util::sync::CancellationToken;
use url::Url;

enum FtpOutcome {
    Completed,
    Cancelled,
}

struct FtpTarget {
    host: String,
    port: u16,
    user: String,
    pass: String,
    path: String,
}

fn parse_ftp_url(raw: &str) -> AppResult<FtpTarget> {
    let url = Url::parse(raw).map_err(|e| AppError::invalid(format!("Invalid FTP URL: {e}")))?;
    if url.scheme() != "ftp" {
        return Err(AppError::invalid("Not an ftp:// URL"));
    }
    let host = url
        .host_str()
        .ok_or_else(|| AppError::invalid("FTP URL has no host"))?
        .to_string();
    let port = url.port().unwrap_or(21);
    let user = if url.username().is_empty() {
        "anonymous".to_string()
    } else {
        percent_encoding::percent_decode_str(url.username())
            .decode_utf8_lossy()
            .to_string()
    };
    let pass = match url.password() {
        Some(p) => percent_encoding::percent_decode_str(p)
            .decode_utf8_lossy()
            .to_string(),
        None => {
            if user == "anonymous" {
                "anonymous@fastmanager".to_string()
            } else {
                String::new()
            }
        }
    };
    let path = percent_encoding::percent_decode_str(url.path())
        .decode_utf8_lossy()
        .to_string();
    let path = if path.is_empty() { "/".to_string() } else { path };
    Ok(FtpTarget { host, port, user, pass, path })
}

/// Runs a single-stream FTP download with REST-based resume, retries and
/// throttling. Completion is handed to the shared finalizer.
pub async fn run_ftp(engine: &Arc<HttpEngine>, row: Download, active: Arc<ActiveTask>) -> AppResult<()> {
    let cancel = active.cancel.clone();
    let target = match parse_ftp_url(&row.url) {
        Ok(t) => t,
        Err(e) => {
            engine.persist_interrupted(&row, &active, Some(&e.to_string())).await?;
            return Ok(());
        }
    };

    let temp = PathBuf::from(&row.temp_path);
    if let Some(parent) = temp.parent() {
        ensure_dir(parent)?;
    }
    let resuming = row.downloaded > 0 && temp.exists();
    if !resuming {
        let f = std::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .open(&temp)?;
        drop(f);
        active.downloaded.store(0, Ordering::Relaxed);
    } else {
        active.downloaded.store(file_size(&temp), Ordering::Relaxed);
    }

    let auto_reconnect = engine.settings.read().auto_reconnect;
    let max_attempts = if auto_reconnect {
        row.max_retries.max(0) as u32 + 1
    } else {
        1
    };
    let retry_wait = Duration::from_secs(row.retry_interval.max(1) as u64);
    let mut attempt = 0u32;

    loop {
        if cancel.is_cancelled() {
            return engine.persist_interrupted(&row, &active, None).await;
        }
        attempt += 1;
        match ftp_attempt(engine, &row, &active, &target, &temp, &cancel).await {
            Ok(FtpOutcome::Completed) => {
                let downloaded = active.downloaded.load(Ordering::Relaxed);
                return match engine.finalize_completed(&row, &active, downloaded).await {
                    Ok(_) => Ok(()),
                    Err(e) => {
                        engine.persist_interrupted(&row, &active, Some(&e.to_string())).await?;
                        Ok(())
                    }
                };
            }
            Ok(FtpOutcome::Cancelled) => {
                return engine.persist_interrupted(&row, &active, None).await;
            }
            Err(e) => {
                if cancel.is_cancelled() {
                    return engine.persist_interrupted(&row, &active, None).await;
                }
                if attempt >= max_attempts {
                    engine.persist_interrupted(&row, &active, Some(&e.to_string())).await?;
                    return Ok(());
                }
                tracing::debug!("FTP retry {attempt}/{max_attempts} for {}: {e}", row.filename);
                tokio::select! {
                    _ = tokio::time::sleep(retry_wait) => {}
                    _ = cancel.cancelled() => return engine.persist_interrupted(&row, &active, None).await,
                }
            }
        }
    }
}

async fn connect(target: &FtpTarget, timeout: Duration) -> Result<AsyncFtpStream, String> {
    let addrs: Vec<std::net::SocketAddr> = tokio::net::lookup_host((target.host.as_str(), target.port))
        .await
        .map_err(|e| format!("FTP host lookup failed: {e}"))?
        .collect();
    if addrs.is_empty() {
        return Err("FTP host did not resolve to any address".to_string());
    }
    let mut last_err = String::new();
    for addr in addrs {
        match AsyncFtpStream::connect_timeout(addr, timeout).await {
            Ok(mut stream) => {
                stream
                    .login(&target.user, &target.pass)
                    .await
                    .map_err(|e| format!("FTP login failed: {e}"))?;
                stream
                    .transfer_type(FileType::Binary)
                    .await
                    .map_err(|e| format!("FTP TYPE I failed: {e}"))?;
                return Ok(stream);
            }
            Err(e) => last_err = format!("FTP connect failed: {e}"),
        }
    }
    Err(last_err)
}

async fn ftp_attempt(
    engine: &Arc<HttpEngine>,
    row: &Download,
    active: &Arc<ActiveTask>,
    target: &FtpTarget,
    temp: &Path,
    cancel: &CancellationToken,
) -> Result<FtpOutcome, AppError> {
    let timeout = Duration::from_secs(engine.settings.read().connection_timeout.clamp(3, 300));
    let mut ftp = connect(target, timeout)
        .await
        .map_err(AppError::msg)?;

    // Remote file size (optional depending on server).
    let mut total = row.total_size.map(|v| v.max(0) as u64);
    if total.is_none() {
        if let Ok(sz) = ftp.size(&target.path).await {
            let sz = sz as u64;
            total = Some(sz);
            let _ = sqlx::query("UPDATE downloads SET total_size=? WHERE id=?")
                .bind(sz as i64)
                .bind(&row.id)
                .execute(&engine.db)
                .await;
        }
    }

    // Resume from whatever is already on disk for this task.
    let mut offset = file_size(temp);
    if offset > 0 {
        if let Some(t) = total {
            if offset >= t {
                // Already complete on disk (previous run died just before finalizing).
                let _ = ftp.quit().await;
                active.downloaded.store(offset, Ordering::Relaxed);
                return Ok(FtpOutcome::Completed);
            }
        }
        if let Err(e) = ftp.resume_transfer(offset as usize).await {
            tracing::debug!("FTP server rejected REST ({e}); restarting from zero");
            let f = std::fs::OpenOptions::new().create(true).write(true).truncate(true).open(temp)?;
            drop(f);
            offset = 0;
            active.downloaded.store(0, Ordering::Relaxed);
        }
    }

    let mut stream = match ftp.retr_as_stream(&target.path).await {
        Ok(s) => s,
        Err(e) => {
            let _ = ftp.quit().await;
            return Err(AppError::msg(format!("FTP RETR failed: {e}")));
        }
    };

    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .open(temp)
        .await?;
    file.seek(std::io::SeekFrom::Start(offset)).await?;

    let mut buf = vec![0u8; 64 * 1024];
    let mut written_since_flush: u64 = 0;
    loop {
        let n = tokio::select! {
            r = stream.read(&mut buf) => r.map_err(|e| AppError::msg(format!("FTP read failed: {e}")))?,
            _ = cancel.cancelled() => {
                let _ = file.flush().await;
                drop(stream);
                let _ = ftp.quit().await;
                return Ok(FtpOutcome::Cancelled);
            }
        };
        if n == 0 {
            break;
        }
        if !engine.governor.acquire(n as u64, cancel).await {
            let _ = file.flush().await;
            drop(stream);
            let _ = ftp.quit().await;
            return Ok(FtpOutcome::Cancelled);
        }
        if !active.pacer.acquire(n as u64, cancel).await {
            let _ = file.flush().await;
            drop(stream);
            let _ = ftp.quit().await;
            return Ok(FtpOutcome::Cancelled);
        }
        if let Err(e) = file.write_all(&buf[..n]).await {
            let _ = file.flush().await;
            return Err(AppError::Io(e));
        }
        active.downloaded.fetch_add(n as u64, Ordering::Relaxed);
        engine.monitor.add_rx(n as u64);
        written_since_flush += n as u64;
        if written_since_flush >= 512 * 1024 {
            file.flush().await?;
            written_since_flush = 0;
        }
    }
    file.flush().await?;
    file.sync_all().await?;
    drop(file);

    // Read the final 226 reply; the stream must be finished before another command.
    if let Err(e) = stream.finish().await {
        let _ = ftp.quit().await;
        return Err(AppError::msg(format!("FTP transfer did not finish cleanly: {e}")));
    }
    let _ = ftp.quit().await;

    let written = active.downloaded.load(Ordering::Relaxed);
    if let Some(t) = total {
        if written < t {
            return Err(AppError::msg(format!(
                "FTP transfer ended early: {written} of {t} bytes received"
            )));
        }
    }
    Ok(FtpOutcome::Completed)
}
