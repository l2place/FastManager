use crate::error::{AppError, AppResult};
use crate::security::{file_extension, resolve_within, sanitize_filename};
use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

pub const MAX_EXTRACT_FILES: usize = 50_000;
pub const MAX_EXTRACT_BYTES: u64 = 32 * 1024 * 1024 * 1024;

/// Built-in category definitions: id, display name, folder, icon, extensions.
pub const BUILTIN_CATEGORIES: &[(&str, &str, &str, &str, &[&str])] = &[
    (
        "videos", "Videos", "Videos", "video",
        &["mp4", "mkv", "avi", "mov", "wmv", "webm", "flv", "m4v", "mpg", "mpeg", "ts", "3gp", "m2ts", "ogv"],
    ),
    (
        "music", "Music", "Music", "music",
        &["mp3", "flac", "wav", "aac", "ogg", "m4a", "wma", "opus", "aiff", "alac", "mid", "midi"],
    ),
    (
        "documents", "Documents", "Documents", "document",
        &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "rtf", "odt", "ods", "odp", "epub", "csv", "md", "mobi", "pages", "numbers", "key"],
    ),
    (
        "archives", "Archives", "Archives", "archive",
        &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "tgz", "iso", "cab", "zst", "lz4", "lzma"],
    ),
    (
        "software", "Software", "Software", "package",
        &["exe", "msi", "msix", "appx", "apk", "dmg", "pkg", "deb", "rpm", "appimage", "bat", "cmd", "jar", "bin"],
    ),
    (
        "images", "Images", "Images", "image",
        &["jpg", "jpeg", "png", "gif", "bmp", "webp", "svg", "tiff", "tif", "ico", "heic", "avif", "raw", "psd"],
    ),
];

/// Classifies a filename into a built-in category id.
pub fn classify_extension(ext: &str) -> &'static str {
    let e = ext.to_ascii_lowercase();
    for (id, _, _, _, exts) in BUILTIN_CATEGORIES {
        if exts.contains(&e.as_str()) {
            return id;
        }
    }
    if e == "torrent" {
        return "torrents";
    }
    "other"
}

pub fn category_for_filename(name: &str) -> String {
    classify_extension(&file_extension(name)).to_string()
}

pub fn category_display_name(id: &str) -> &'static str {
    match id {
        "videos" => "Videos",
        "music" => "Music",
        "documents" => "Documents",
        "archives" => "Archives",
        "software" => "Software",
        "images" => "Images",
        "torrents" => "Torrents",
        _ => "Other",
    }
}

/// Describes how a destination filename is resolved against existing files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverwritePolicy {
    Rename,
    Overwrite,
    Skip,
}

impl OverwritePolicy {
    pub fn parse(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "overwrite" => Self::Overwrite,
            "skip" => Self::Skip,
            _ => Self::Rename,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedPath {
    pub path: PathBuf,
    pub skipped: bool,
}

/// Picks the final on-disk path for `filename` inside `dir` following the
/// overwrite policy. "rename" appends " (n)" until a free name is found.
pub fn resolve_final_path(dir: &Path, filename: &str, policy: OverwritePolicy) -> ResolvedPath {
    let safe = sanitize_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return ResolvedPath { path: candidate, skipped: false };
    }
    match policy {
        OverwritePolicy::Overwrite => ResolvedPath { path: candidate, skipped: false },
        OverwritePolicy::Skip => ResolvedPath { path: candidate, skipped: true },
        OverwritePolicy::Rename => {
            let ext = file_extension(&safe);
            let stem = if ext.is_empty() {
                safe.clone()
            } else {
                safe[..safe.len() - ext.len() - 1].to_string()
            };
            for n in 1..10_000u32 {
                let name = if ext.is_empty() {
                    format!("{stem} ({n})")
                } else {
                    format!("{stem} ({n}).{ext}")
                };
                let p = dir.join(&name);
                if !p.exists() {
                    return ResolvedPath { path: p, skipped: false };
                }
            }
            ResolvedPath { path: dir.join(format!("{stem} ({})", uuid::Uuid::new_v4())), skipped: false }
        }
    }
}

pub fn ensure_dir(path: &Path) -> AppResult<()> {
    fs::create_dir_all(path).map_err(|e| AppError::msg(format!("Cannot create {}: {e}", path.display())))
}

pub fn disk_space(path: &Path) -> (u64, u64) {
    let mut probe = path.to_path_buf();
    while !probe.exists() {
        match probe.parent() {
            Some(p) if p != probe => probe = p.to_path_buf(),
            _ => break,
        }
    }
    let free = fs2::available_space(&probe).unwrap_or(0);
    let total = fs2::total_space(&probe).unwrap_or(0);
    (free, total)
}

pub fn file_size(path: &Path) -> u64 {
    fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

pub fn remove_file_if_exists(path: &Path) -> u64 {
    let size = file_size(path);
    if path.is_file() {
        let _ = remove_file_robust(path);
        size
    } else {
        0
    }
}

/// Windows can briefly lock a just-closed file. Retry a few times before giving up.
pub fn remove_file_robust(path: &Path) -> io::Result<()> {
    let mut last = None;
    for i in 0..6 {
        match fs::remove_file(path) {
            Ok(()) => return Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(40 * (i + 1)));
            }
        }
    }
    Err(last.unwrap_or_else(|| io::Error::other("remove failed")))
}

/// Renames `from` to `to`, falling back to copy+delete across filesystems.
pub fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(_) => {
            fs::copy(from, to)?;
            fs::remove_file(from)?;
            Ok(())
        }
    }
}

/// Streams a file through SHA-256 on a blocking thread.
pub async fn sha256_file(path: PathBuf) -> AppResult<String> {
    tokio::task::spawn_blocking(move || -> AppResult<String> {
        let mut file = File::open(&path)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; 256 * 1024];
        loop {
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
        }
        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|e| AppError::msg(format!("checksum task failed: {e}")))?
}

/// Extracts an archive into `<parent>/<archive-stem>/` with path traversal
/// protection and expansion limits. Returns the extraction directory.
pub async fn extract_archive(archive: PathBuf, dest_root: Option<PathBuf>) -> AppResult<PathBuf> {
    tokio::task::spawn_blocking(move || extract_archive_blocking(&archive, dest_root))
        .await
        .map_err(|e| AppError::msg(format!("extract task failed: {e}")))?
}

fn extract_archive_blocking(archive: &Path, dest_root: Option<PathBuf>) -> AppResult<PathBuf> {
    if !archive.is_file() {
        return Err(AppError::not_found("Archive file does not exist"));
    }
    let name = archive
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    let parent = archive
        .parent()
        .ok_or_else(|| AppError::invalid("Archive has no parent folder"))?
        .to_path_buf();
    let out_root = dest_root.unwrap_or(parent);
    ensure_dir(&out_root)?;

    if lower.ends_with(".zip") {
        let stem = &name[..name.len() - 4];
        let out_dir = resolve_final_path(&out_root, stem, OverwritePolicy::Rename).path;
        ensure_dir(&out_dir)?;
        let file = File::open(archive)?;
        let mut zip = zip::ZipArchive::new(file)
            .map_err(|e| AppError::msg(format!("Invalid zip archive: {e}")))?;
        let mut total_written: u64 = 0;
        if zip.len() > MAX_EXTRACT_FILES {
            return Err(AppError::invalid("Archive contains too many entries"));
        }
        for i in 0..zip.len() {
            let mut entry = zip
                .by_index(i)
                .map_err(|e| AppError::msg(format!("Corrupt zip entry: {e}")))?;
            if entry.is_dir() {
                continue;
            }
            if entry.size() > MAX_EXTRACT_BYTES {
                return Err(AppError::invalid("Archive entry exceeds extraction size limit"));
            }
            let enclosed = entry
                .enclosed_name()
                .ok_or_else(|| AppError::invalid("Archive contains an unsafe path"))?;
            let rel = strip_common_root(&enclosed);
            let target = resolve_within(&out_dir, &rel)?;
            if let Some(p) = target.parent() {
                ensure_dir(p)?;
            }
            let mut out = File::create(&target)?;
            let mut buf = [0u8; 64 * 1024];
            loop {
                let n = entry.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                total_written += n as u64;
                if total_written > MAX_EXTRACT_BYTES {
                    return Err(AppError::invalid("Archive exceeds extraction size limit"));
                }
                out.write_all(&buf[..n])?;
            }
        }
        Ok(out_dir)
    } else if lower.ends_with(".tar.gz") || lower.ends_with(".tgz") {
        let stem = if let Some(s) = name.strip_suffix(".tar.gz") {
            s.to_string()
        } else {
            name[..name.len() - 4].to_string()
        };
        let out_dir = resolve_final_path(&out_root, &stem, OverwritePolicy::Rename).path;
        ensure_dir(&out_dir)?;
        let file = File::open(archive)?;
        let mut tar = tar::Archive::new(GzDecoder::new(file));
        let mut total_written: u64 = 0;
        let mut count = 0usize;
        for entry in tar.entries().map_err(|e| AppError::msg(format!("Invalid tar archive: {e}")))? {
            let entry = entry.map_err(|e| AppError::msg(format!("Corrupt tar entry: {e}")))?;
            count += 1;
            if count > MAX_EXTRACT_FILES {
                return Err(AppError::invalid("Archive contains too many entries"));
            }
            let entry_type = entry.header().entry_type();
            if !entry_type.is_file() {
                continue;
            }
            let path = entry
                .path()
                .map_err(|e| AppError::msg(format!("Corrupt tar path: {e}")))?
                .to_path_buf();
            let rel = strip_common_root(&path);
            let target = resolve_within(&out_dir, &rel)?;
            if let Some(p) = target.parent() {
                ensure_dir(p)?;
            }
            let mut out = File::create(&target)?;
            let mut limited = entry.take(MAX_EXTRACT_BYTES - total_written + 1);
            let copied = io::copy(&mut limited, &mut out)?;
            total_written += copied;
            if total_written > MAX_EXTRACT_BYTES {
                return Err(AppError::invalid("Archive exceeds extraction size limit"));
            }
        }
        Ok(out_dir)
    } else if lower.ends_with(".tar") {
        let stem = &name[..name.len() - 4];
        let out_dir = resolve_final_path(&out_root, stem, OverwritePolicy::Rename).path;
        ensure_dir(&out_dir)?;
        let file = File::open(archive)?;
        let mut tar = tar::Archive::new(file);
        let mut total_written: u64 = 0;
        let mut count = 0usize;
        for entry in tar.entries().map_err(|e| AppError::msg(format!("Invalid tar archive: {e}")))? {
            let entry = entry.map_err(|e| AppError::msg(format!("Corrupt tar entry: {e}")))?;
            count += 1;
            if count > MAX_EXTRACT_FILES {
                return Err(AppError::invalid("Archive contains too many entries"));
            }
            if !entry.header().entry_type().is_file() {
                continue;
            }
            let path = entry
                .path()
                .map_err(|e| AppError::msg(format!("Corrupt tar path: {e}")))?
                .to_path_buf();
            let rel = strip_common_root(&path);
            let target = resolve_within(&out_dir, &rel)?;
            if let Some(p) = target.parent() {
                ensure_dir(p)?;
            }
            let mut out = File::create(&target)?;
            let mut limited = entry.take(MAX_EXTRACT_BYTES - total_written + 1);
            let copied = io::copy(&mut limited, &mut out)?;
            total_written += copied;
            if total_written > MAX_EXTRACT_BYTES {
                return Err(AppError::invalid("Archive exceeds extraction size limit"));
            }
        }
        Ok(out_dir)
    } else {
        Err(AppError::invalid(
            "Unsupported archive format. Supported: .zip, .tar, .tar.gz, .tgz",
        ))
    }
}

fn strip_common_root(path: &Path) -> PathBuf {
    let comps: Vec<_> = path
        .components()
        .filter(|c| matches!(c, std::path::Component::Normal(_)))
        .collect();
    let mut out = PathBuf::new();
    // Drop a single wrapping directory if present (common for archives).
    let skip = if comps.len() > 1 { 1 } else { 0 };
    for c in comps.into_iter().skip(skip) {
        out.push(c.as_os_str());
    }
    out
}

/// Recursively measures a directory (bytes, files).
pub fn dir_stats(path: &Path) -> (u64, u64) {
    fn walk(p: &Path, bytes: &mut u64, files: &mut u64) {
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path, bytes, files);
                } else if let Ok(m) = e.metadata() {
                    *bytes += m.len();
                    *files += 1;
                }
            }
        }
    }
    let mut b = 0;
    let mut f = 0;
    if path.is_dir() {
        walk(path, &mut b, &mut f);
    }
    (b, f)
}
