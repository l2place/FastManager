//! Handles files and URLs passed to FastManager by the shell.
//!
//! Windows launches the app as `fastmanager.exe "C:\path\file.torrent"` or
//! `fastmanager.exe "magnet:?xt=..."`; a second launch while FastManager is
//! already running arrives through the single-instance plugin with the same
//! argument list. The request is queued for the UI so the user confirms it in
//! the Add torrent dialog instead of starting a download immediately.

use parking_lot::Mutex;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomingTorrent {
    pub source: String,
    /// "file" | "magnet"
    pub kind: String,
    /// Human readable hint for the confirmation dialog.
    pub label: String,
}

static PENDING: Mutex<Option<IncomingTorrent>> = Mutex::new(None);

pub fn focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn label_for(source: &str, kind: &str) -> String {
    if kind == "magnet" {
        if let Ok(url) = url::Url::parse(source) {
            if let Some((_, name)) = url.query_pairs().find(|(k, _)| k == "dn") {
                let name = name.trim();
                if !name.is_empty() {
                    return name.to_string();
                }
            }
        }
        return "Magnet link".to_string();
    }
    Path::new(source)
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.trim().is_empty())
        .unwrap_or("Torrent file")
        .to_string()
}

fn request(source: String, kind: &str) -> IncomingTorrent {
    IncomingTorrent {
        label: label_for(&source, kind),
        source,
        kind: kind.to_string(),
    }
}

fn requests_from_path(path: &Path, out: &mut Vec<IncomingTorrent>) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "torrent" => {
            if path.is_file() {
                out.push(request(path.to_string_lossy().to_string(), "file"));
            }
        }
        "magnet" => {
            if let Ok(text) = std::fs::read_to_string(path) {
                if let Some(uri) = text
                    .lines()
                    .map(str::trim)
                    .find(|line| line.to_ascii_lowercase().starts_with("magnet:?"))
                {
                    out.push(request(uri.to_string(), "magnet"));
                }
            }
        }
        _ => {}
    }
}

fn resolve_path(raw: &str, cwd: Option<&str>) -> Option<PathBuf> {
    let cleaned = raw.trim().trim_matches('"');
    if cleaned.starts_with("file://") {
        return url::Url::parse(cleaned)
            .ok()
            .and_then(|url| url.to_file_path().ok());
    }
    let path = PathBuf::from(cleaned);
    if path.is_absolute() {
        Some(path)
    } else if let Some(cwd) = cwd {
        Some(Path::new(cwd).join(path))
    } else {
        Some(path)
    }
}

/// Turns command-line arguments into pending open requests.
/// Flags, the executable path and unknown files are ignored.
pub fn requests_from_args(args: &[String], cwd: Option<&str>) -> Vec<IncomingTorrent> {
    let mut out: Vec<IncomingTorrent> = Vec::new();
    for raw in args {
        let cleaned = raw.trim().trim_matches('"');
        if cleaned.is_empty() || cleaned.starts_with('-') {
            continue;
        }
        if cleaned.to_ascii_lowercase().starts_with("magnet:") {
            if !out.iter().any(|r| r.source == cleaned) {
                out.push(request(cleaned.to_string(), "magnet"));
            }
            continue;
        }
        if let Some(path) = resolve_path(cleaned, cwd) {
            requests_from_path(&path, &mut out);
        }
    }
    out
}

/// Queues the first torrent/magnet passed to the process and asks the UI to
/// open its Add torrent confirmation dialog. If no window exists yet, the
/// frontend picks the request up with `take_pending_torrent` after loading.
pub fn handle_args(app: &AppHandle, args: &[String], cwd: Option<&str>) {
    let Some(req) = requests_from_args(args, cwd).into_iter().next() else {
        return;
    };
    *PENDING.lock() = Some(req.clone());
    let _ = app.emit("fm://open-torrent", &req);
}

pub fn take_pending() -> Option<IncomingTorrent> {
    PENDING.lock().take()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> String {
        v.to_string()
    }

    #[test]
    fn parses_magnet_and_skips_flags() {
        let args = vec![
            s(r"C:\Program Files\FastManager\fastmanager.exe"),
            s("--minimized"),
            s("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567&dn=Magnet+Test"),
        ];
        let reqs = requests_from_args(&args, None);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].kind, "magnet");
        assert_eq!(reqs[0].label, "Magnet Test");
        assert!(reqs[0].source.starts_with("magnet:?"));
    }

    #[test]
    fn parses_torrent_path() {
        let dir = std::env::temp_dir().join(format!("fm-incoming-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.torrent");
        std::fs::write(&file, b"d4:infod4:name1:xee").unwrap();
        let reqs = requests_from_args(&[s(&file.to_string_lossy()), s("https://example.com/a.torrent")], None);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].kind, "file");
        assert_eq!(reqs[0].label, "sample.torrent");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_magnet_file_contents() {
        let dir = std::env::temp_dir().join(format!("fm-incoming-m-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("link.magnet");
        std::fs::write(&file, "  magnet:?xt=urn:btih:abc  \n").unwrap();
        let reqs = requests_from_args(&[s(&file.to_string_lossy())], None);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].kind, "magnet");
        assert_eq!(reqs[0].source, "magnet:?xt=urn:btih:abc");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
