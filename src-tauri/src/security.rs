use crate::error::{AppError, AppResult};
use base64::Engine;
use std::path::{Component, Path, PathBuf};
use url::Url;

const RESERVED_WINDOWS: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Validates a user-supplied URL and returns the parsed form.
/// Only http(s) and (when `allow_ftp`) ftp are accepted for direct downloads.
pub fn validate_download_url(raw: &str, allow_ftp: bool) -> AppResult<Url> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(AppError::invalid("URL is empty"));
    }
    if trimmed.len() > 8192 {
        return Err(AppError::invalid("URL is too long"));
    }
    let url = Url::parse(trimmed).map_err(|e| AppError::invalid(format!("Invalid URL: {e}")))?;
    match url.scheme() {
        "http" | "https" => {}
        "ftp" if allow_ftp => {}
        other => {
            return Err(AppError::invalid(format!(
                "Unsupported URL scheme '{other}'. Use http, https{}.",
                if allow_ftp { " or ftp" } else { "" }
            )));
        }
    }
    let host = url
        .host_str()
        .ok_or_else(|| AppError::invalid("URL has no host"))?;
    if host.is_empty() {
        return Err(AppError::invalid("URL has no host"));
    }
    if url.username().len() > 256 || url.password().map(|p| p.len()).unwrap_or(0) > 256 {
        return Err(AppError::invalid("URL credentials are too long"));
    }
    Ok(url)
}

pub fn validate_magnet(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim();
    if !trimmed.to_ascii_lowercase().starts_with("magnet:?") {
        return Err(AppError::invalid("Magnet URI must start with magnet:?"));
    }
    if !trimmed.to_ascii_lowercase().contains("xt=urn:btih:")
        && !trimmed.to_ascii_lowercase().contains("xt=urn:btmh:")
    {
        return Err(AppError::invalid("Magnet URI is missing an info hash (xt=urn:btih:)"));
    }
    if trimmed.len() > 16384 {
        return Err(AppError::invalid("Magnet URI is too long"));
    }
    Ok(trimmed.to_string())
}

pub fn validate_page_url(raw: &str) -> AppResult<Url> {
    let url = validate_download_url(raw, false)?;
    Ok(url)
}

/// Makes a filename safe on every supported OS. Never returns an empty string
/// or a path separator; strips control characters, reserved device names,
/// trailing dots/spaces and clamps UTF-8 byte length.
pub fn sanitize_filename(input: &str) -> String {
    let base = input
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(input)
        .trim();
    let mut out = String::with_capacity(base.len().min(200));
    for ch in base.chars() {
        let bad = matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '/')
            || ch == '\\'
            || (ch as u32) < 0x20
            || ch == '\u{7f}';
        if bad {
            out.push('_');
        } else {
            out.push(ch);
        }
    }
    let mut out = out.trim().trim_end_matches(['.', ' ']).trim_start().to_string();
    if out.is_empty() || out == "." || out == ".." {
        return "download".to_string();
    }
    // Windows reserved device names (also reserved with any extension).
    let stem = out.split('.').next().unwrap_or("").to_ascii_uppercase();
    if RESERVED_WINDOWS.contains(&stem.as_str()) {
        out = format!("_{out}");
    }
    // Clamp to 180 bytes while preserving the extension when possible.
    if out.len() > 180 {
        let ext = file_extension(&out);
        let keep_ext = if ext.is_empty() { String::new() } else { format!(".{ext}") };
        let mut stem: String = out
            .chars()
            .take(180usize.saturating_sub(keep_ext.len()))
            .collect();
        while !stem.is_char_boundary(stem.len()) {
            stem.pop();
        }
        stem = stem.trim_end_matches(['.', ' ']).to_string();
        out = format!("{stem}{keep_ext}");
    }
    if out.is_empty() {
        "download".to_string()
    } else {
        out
    }
}

/// Lowercase extension without the dot, or "".
pub fn file_extension(name: &str) -> String {
    let trimmed = name.trim_end_matches(['.', ' ']);
    match trimmed.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 16 => {
            ext.to_ascii_lowercase()
        }
        _ => String::new(),
    }
}

pub fn extension_for_mime(mime: &str) -> String {
    let m = mime.split(';').next().unwrap_or("").trim().to_ascii_lowercase();
    match m.as_str() {
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "application/x-rar-compressed" | "application/vnd.rar" => "rar",
        "application/x-7z-compressed" => "7z",
        "application/x-tar" => "tar",
        "application/gzip" | "application/x-gzip" => "gz",
        "application/x-msdownload" | "application/x-msdos-program" | "application/vnd.microsoft.portable-executable" => "exe",
        "application/vnd.ms-excel" => "xls",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => "xlsx",
        "application/msword" => "doc",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => "docx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation" => "pptx",
        "application/x-msi" | "application/x-ms-installer" => "msi",
        "application/vnd.android.package-archive" => "apk",
        "application/x-debian-package" => "deb",
        "application/x-rpm" => "rpm",
        "application/x-apple-diskimage" => "dmg",
        "application/x-iso9660-image" => "iso",
        "application/epub+zip" => "epub",
        "application/json" => "json",
        "application/octet-stream" => "",
        "text/plain" => "txt",
        "text/html" => "html",
        "text/csv" => "csv",
        "video/mp4" => "mp4",
        "video/x-matroska" => "mkv",
        "video/webm" => "webm",
        "video/quicktime" => "mov",
        "video/x-msvideo" => "avi",
        "audio/mpeg" => "mp3",
        "audio/flac" | "audio/x-flac" => "flac",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/aac" => "aac",
        "audio/ogg" => "ogg",
        "audio/mp4" | "audio/x-m4a" => "m4a",
        "audio/opus" => "opus",
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/svg+xml" => "svg",
        "image/bmp" => "bmp",
        "image/tiff" => "tiff",
        "image/avif" => "avif",
        _ => mime_guess::get_mime_extensions_str(&m)
            .and_then(|exts| exts.first().copied())
            .unwrap_or(""),
    }
    .to_string()
}

/// Parses a Content-Disposition header and returns the suggested filename.
pub fn filename_from_content_disposition(header: &str) -> Option<String> {
    // RFC 5987 filename*=UTF-8''... takes precedence.
    for part in header.split(';').skip(1) {
        let part = part.trim();
        let lower = part.to_ascii_lowercase();
        if lower.starts_with("filename*=") {
            let value = part[10..].trim().trim_matches('"');
            let value = value.splitn(3, '\'').nth(2).unwrap_or(value);
            let decoded = percent_encoding::percent_decode_str(value)
                .decode_utf8_lossy()
                .to_string();
            if !decoded.trim().is_empty() {
                return Some(sanitize_filename(&decoded));
            }
        }
    }
    for part in header.split(';').skip(1) {
        let part = part.trim();
        if part.to_ascii_lowercase().starts_with("filename=") {
            let value = part[9..].trim().trim_matches('"').trim_matches('\'');
            if !value.is_empty() {
                return Some(sanitize_filename(value));
            }
        }
    }
    None
}

/// Resolves `rel` under `base` and rejects any path that would escape `base`.
/// Used by archive extraction and any user-supplied relative path.
pub fn resolve_within(base: &Path, rel: &Path) -> AppResult<PathBuf> {
    if rel.is_absolute() {
        return Err(AppError::invalid("Absolute path is not allowed here"));
    }
    let mut out = PathBuf::from(base);
    let mut depth = 0usize;
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => {
                let s = part.to_string_lossy();
                let bad = s.is_empty()
                    || s == "."
                    || s == ".."
                    || s.contains('\0')
                    || s.contains('/')
                    || s.contains('\\')
                    || s.contains(':');
                if bad {
                    return Err(AppError::invalid(format!(
                        "Unsafe path component in archive: {s}"
                    )));
                }
                out.push(sanitize_filename(&s));
                depth += 1;
            }
            Component::CurDir => {}
            _ => return Err(AppError::invalid("Path traversal is not allowed")),
        }
    }
    if depth == 0 {
        return Err(AppError::invalid("Empty path"));
    }
    Ok(out)
}

/// Validates a checksum spec ("sha256:<hex>" or bare 64-char hex). Returns the hex digest.
pub fn parse_checksum(spec: &str) -> AppResult<String> {
    let s = spec.trim();
    let s = s
        .strip_prefix("sha256:")
        .or_else(|| s.strip_prefix("SHA256:"))
        .unwrap_or(s);
    let s = s.trim().to_ascii_lowercase();
    if s.len() != 64 || !s.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AppError::invalid(
            "Checksum must be a SHA-256 hex digest (64 hex characters)",
        ));
    }
    Ok(s)
}

// ───────────────────────── Credential protection ─────────────────────────

use base64::engine::general_purpose::STANDARD as B64;

#[cfg(windows)]
pub fn protect_secret(plain: &str) -> String {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptProtectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    if plain.is_empty() {
        return String::new();
    }
    unsafe {
        let mut data = plain.as_bytes().to_vec();
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptProtectData(
            &in_blob,
            std::ptr::null(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        );
        if ok == 0 || out_blob.pbData.is_null() {
            return format!("plain:{}", B64.encode(plain.as_bytes()));
        }
        let bytes =
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        format!("dpapi:{}", B64.encode(bytes))
    }
}

#[cfg(windows)]
pub fn unprotect_secret(token: &str) -> String {
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Cryptography::{
        CryptUnprotectData, CRYPTPROTECT_UI_FORBIDDEN, CRYPT_INTEGER_BLOB,
    };
    if token.is_empty() {
        return String::new();
    }
    if let Some(rest) = token.strip_prefix("plain:") {
        return B64.decode(rest).ok().and_then(|b| String::from_utf8(b).ok()).unwrap_or_default();
    }
    let Some(rest) = token.strip_prefix("dpapi:") else {
        return String::new();
    };
    let Ok(mut data) = B64.decode(rest) else {
        return String::new();
    };
    unsafe {
        let in_blob = CRYPT_INTEGER_BLOB {
            cbData: data.len() as u32,
            pbData: data.as_mut_ptr(),
        };
        let mut out_blob = CRYPT_INTEGER_BLOB {
            cbData: 0,
            pbData: std::ptr::null_mut(),
        };
        let ok = CryptUnprotectData(
            &in_blob,
            std::ptr::null_mut(),
            std::ptr::null(),
            std::ptr::null_mut(),
            std::ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut out_blob,
        );
        if ok == 0 || out_blob.pbData.is_null() {
            return String::new();
        }
        let bytes =
            std::slice::from_raw_parts(out_blob.pbData, out_blob.cbData as usize).to_vec();
        LocalFree(out_blob.pbData as *mut core::ffi::c_void);
        String::from_utf8(bytes).unwrap_or_default()
    }
}

#[cfg(not(windows))]
pub fn protect_secret(plain: &str) -> String {
    if plain.is_empty() {
        String::new()
    } else {
        // On Unix the settings database file is created with 0600 permissions.
        format!("plain:{}", B64.encode(plain.as_bytes()))
    }
}

#[cfg(not(windows))]
pub fn unprotect_secret(token: &str) -> String {
    token
        .strip_prefix("plain:")
        .and_then(|rest| B64.decode(rest).ok())
        .and_then(|b| String::from_utf8(b).ok())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_dangerous_names() {
        assert_eq!(sanitize_filename("../../etc/passwd"), "passwd");
        assert_eq!(sanitize_filename("CON"), "_CON");
        assert_eq!(sanitize_filename("a<b>c:d?.txt"), "a_b_c_d_.txt");
        assert_eq!(sanitize_filename("   "), "download");
        assert_eq!(sanitize_filename("file.. "), "file");
    }

    #[test]
    fn resolves_within_blocks_traversal() {
        let base = Path::new("/tmp/base");
        assert!(resolve_within(base, Path::new("../evil")).is_err());
        assert!(resolve_within(base, Path::new("/abs")).is_err());
        assert!(resolve_within(base, Path::new("a/b.txt")).is_ok());
    }

    #[test]
    fn parses_content_disposition() {
        assert_eq!(
            filename_from_content_disposition("attachment; filename=\"report.pdf\""),
            Some("report.pdf".into())
        );
        assert_eq!(
            filename_from_content_disposition("attachment; filename*=UTF-8''my%20file.zip"),
            Some("my file.zip".into())
        );
    }
}
