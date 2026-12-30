//! Handles files and URLs passed to FastManager by the shell.
//!
//! Windows launches the app as `fastmanager.exe "C:\path\file.torrent"` or
//! `fastmanager.exe "magnet:?xt=..."`; a second launch while FastManager is
//! already running arrives through the single-instance plugin with the same
//! argument list.

use crate::events;
use crate::models::AddTorrentRequest;
use crate::state::AppState;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};

pub fn focus_main(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn request(source: String, kind: &str) -> AddTorrentRequest {
    AddTorrentRequest {
        source,
        kind: kind.to_string(),
        dest_dir: None,
        only_files: None,
        paused: None,
        initial_peers: None,
    }
}

fn requests_from_path(path: &Path, out: &mut Vec<AddTorrentRequest>) {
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

fn resolve_arg(raw: &str, cwd: Option<&str>) -> Option<PathBuf> {
    let cleaned = raw.trim().trim_matches('"');
    if cleaned.starts_with("file://") {
        return url::Url::parse(cleaned).ok().and_then(|url| url.to_file_path().ok());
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

/// Turns command-line arguments into torrent-add requests.
/// Unknown arguments, flags and paths without a supported watched extension are ignored.
pub fn requests_from_args(args: &[String], cwd: Option<&str>) -> Vec<AddTorrentRequest> {
    let mut out = Vec::new();
    for raw in args {
        let cleaned = raw.trim().trim_matches('"');
        if cleaned.is_empty() || cleaned.starts_with('-') {
            continue;
        }
        let lower = cleaned.to_ascii_lowercase();
        if lower.starts_with("magnet:") {
            if !out.iter().any(|r: &AddTorrentRequest| r.source == cleaned) {
                out.push(request(cleaned.to_string(), "magnet"));
            }
            continue;
        }
        if lower.starts_with("http://") || lower.starts_with("https://") {
            let path_part = lower.split(['?', '#']).next().unwrap_or("");
            if path_part.ends_with(".torrent") && !out.iter().any(|r| r.source == cleaned) {
                out.push(request(cleaned.to_string(), "url"));
            }
            continue;
        }
        if let Some(path) = resolve_arg(cleaned, cwd) {
            let before = out.len();
            requests_from_path(&path, &mut out);
            if out.len() == before {
                continue;
            }
        }
    }
    out
}

/// Adds every torrent/magnet passed to the process and reports the result.
pub fn handle_args(app: &AppHandle, args: &[String], cwd: Option<&str>) {
    let requests = requests_from_args(args, cwd);
    if requests.is_empty() {
        return;
    }
    let Some(state) = app.try_state::<Arc<AppState>>().map(|s| s.inner().clone()) else {
        return;
    };
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        for req in requests {
            let opened_magnet = req.kind == "magnet";
            match state.torrents.add_torrent(req).await {
                Ok(torrent) => {
                    let title = if opened_magnet { "Magnet opened" } else { "Torrent opened" };
                    events::notify(&handle, "success", title, &torrent.name, Some(&torrent.id));
                    let _ = handle.emit("fm://incoming-torrent", &torrent.id);
                }
                Err(err) => {
                    events::notify(&handle, "error", "Could not open torrent", &err.to_string(), None);
                }
            }
        }
    });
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
            s("magnet:?xt=urn:btih:0123456789abcdef0123456789abcdef01234567"),
        ];
        let reqs = requests_from_args(&args, None);
        assert_eq!(reqs.len(), 1);
        assert_eq!(reqs[0].kind, "magnet");
        assert!(reqs[0].source.starts_with("magnet:?"));
    }

    #[test]
    fn parses_torrent_path_and_url() {
        let dir = std::env::temp_dir().join(format!("fm-incoming-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("sample.torrent");
        std::fs::write(&file, b"d4:infod4:name1:xee").unwrap();
        let reqs = requests_from_args(
            &[s(&file.to_string_lossy()), s("https://example.com/a.torrent?x=1")],
            None,
        );
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[0].kind, "file");
        assert_eq!(reqs[1].kind, "url");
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
