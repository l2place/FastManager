use crate::error::{AppError, AppResult};
use crate::filesystem::classify_extension;
use crate::models::{ExtractResult, ExtractedLink};
use crate::security::{file_extension, sanitize_filename, validate_page_url};
use futures::StreamExt;
use reqwest::header::{ACCEPT, CONTENT_DISPOSITION, CONTENT_RANGE, CONTENT_TYPE, RANGE, REFERER};
use scraper::{Html, Selector};
use std::collections::HashSet;
use std::time::Duration;
use url::Url;

const MAX_PAGE_BYTES: usize = 8 * 1024 * 1024;
const MAX_LINKS: usize = 600;
const MAX_PROBES: usize = 150;
const PROBE_CONCURRENCY: usize = 8;
const PAGE_TIMEOUT_SECS: u64 = 30;

const SKIP_EXTENSIONS: &[&str] = &[
    "html", "htm", "xhtml", "php", "php3", "php5", "asp", "aspx", "jsp", "jspx", "cfm", "cgi",
    "css", "js", "mjs", "json", "xml", "rss", "atom", "woff", "woff2", "ttf", "eot", "map",
];

/// Human-readable kind used for badges in the Website Downloader.
pub fn link_kind(ext: &str) -> &'static str {
    if ext.eq_ignore_ascii_case("pdf") {
        return "pdf";
    }
    match classify_extension(ext) {
        "archives" => "archive",
        "images" => "image",
        "videos" => "video",
        "music" => "audio",
        "documents" => "document",
        "software" => "software",
        "torrents" => "torrent",
        _ => match ext {
            "pdf" => "pdf",
            "zip" | "rar" | "7z" | "tar" | "gz" | "tgz" | "bz2" | "xz" => "archive",
            "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "tiff" | "ico" | "avif" => "image",
            "mp4" | "mkv" | "avi" | "mov" | "webm" | "flv" | "wmv" | "m4v" => "video",
            "mp3" | "flac" | "wav" | "aac" | "ogg" | "m4a" | "wma" | "opus" => "audio",
            "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "rtf" | "odt" | "epub" | "csv" => "document",
            "exe" | "msi" | "apk" | "dmg" | "pkg" | "deb" | "rpm" | "appimage" | "msix" | "bat" => "software",
            _ => "file",
        },
    }
}

fn ext_of_url(url: &Url) -> String {
    let last = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("");
    let decoded = percent_encoding::percent_decode_str(last)
        .decode_utf8_lossy()
        .to_string();
    file_extension(&decoded)
}

fn filename_of_url(url: &Url) -> String {
    let last = url
        .path_segments()
        .and_then(|mut s| s.next_back())
        .unwrap_or("");
    let decoded = percent_encoding::percent_decode_str(last)
        .decode_utf8_lossy()
        .to_string();
    if decoded.trim().is_empty() {
        sanitize_filename(url.host_str().unwrap_or("download"))
    } else {
        sanitize_filename(&decoded)
    }
}

struct ParsedPage {
    title: String,
    links: Vec<ExtractedLink>,
    candidates: usize,
    duplicates: usize,
}

/// Parses an HTML document synchronously. Kept separate from the async fetch
/// path because scraper's DOM uses non-Send tendrils.
fn parse_html_links(html: &str, base: &Url) -> ParsedPage {
    let document = Html::parse_document(html);
    let title = Selector::parse("title")
        .ok()
        .and_then(|sel| document.select(&sel).next())
        .map(|t| t.text().collect::<String>().trim().to_string())
        .unwrap_or_default();

    let specs: [(&str, &str, &str); 6] = [
        ("a[href]", "href", "link"),
        ("img[src]", "src", "image"),
        ("video[src]", "src", "video"),
        ("audio[src]", "src", "audio"),
        ("source[src]", "src", "media"),
        ("embed[src]", "src", "embed"),
    ];

    let mut seen: HashSet<String> = HashSet::new();
    let mut candidates: usize = 0;
    let mut duplicates: usize = 0;
    let mut links: Vec<ExtractedLink> = Vec::new();

    for (sel, attr, source) in specs {
        let Ok(selector) = Selector::parse(sel) else { continue };
        for el in document.select(&selector) {
            let Some(raw) = el.value().attr(attr) else { continue };
            let raw = raw.trim();
            if raw.is_empty() || raw.starts_with('#') {
                continue;
            }
            let lower = raw.to_ascii_lowercase();
            if lower.starts_with("javascript:")
                || lower.starts_with("mailto:")
                || lower.starts_with("tel:")
                || lower.starts_with("data:")
                || lower.starts_with("blob:")
                || lower.starts_with("about:")
            {
                continue;
            }
            let Ok(mut resolved) = base.join(raw) else { continue };
            if resolved.scheme() != "http" && resolved.scheme() != "https" {
                continue;
            }
            resolved.set_fragment(None);
            let ext = ext_of_url(&resolved);
            if ext.is_empty() || SKIP_EXTENSIONS.contains(&ext.as_str()) {
                continue;
            }
            if ext.len() > 10 || !ext.chars().all(|c| c.is_ascii_alphanumeric()) {
                continue;
            }
            candidates += 1;
            let key = resolved.as_str().to_string();
            if !seen.insert(key.clone()) {
                duplicates += 1;
                continue;
            }
            if links.len() >= MAX_LINKS {
                continue;
            }
            let category = classify_extension(&ext).to_string();
            let category = if category == "torrents" { "other".to_string() } else { category };
            links.push(ExtractedLink {
                filename: filename_of_url(&resolved),
                url: key,
                kind: link_kind(&ext).to_string(),
                ext,
                size: None,
                content_type: None,
                source: source.to_string(),
                category,
            });
        }
    }

    ParsedPage {
        title,
        links,
        candidates,
        duplicates,
    }
}

pub async fn extract_links(
    client: &reqwest::Client,
    page_url: &str,
    probe_sizes: bool,
) -> AppResult<ExtractResult> {
    let start = validate_page_url(page_url)?;
    let res = client
        .get(start.as_str())
        .header(ACCEPT, "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8")
        .timeout(Duration::from_secs(PAGE_TIMEOUT_SECS))
        .send()
        .await
        .map_err(|e| {
            if e.is_timeout() {
                AppError::msg("The page took too long to respond")
            } else {
                AppError::msg(format!("Could not fetch the page: {e}"))
            }
        })?;
    let status = res.status();
    if status.is_client_error() || status.is_server_error() {
        return Err(AppError::msg(format!(
            "The page responded {} {}",
            status.as_u16(),
            status.canonical_reason().unwrap_or("")
        )));
    }
    let final_url = res.url().clone();
    let content_type = res
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_ascii_lowercase();
    if !content_type.is_empty()
        && !content_type.contains("html")
        && !content_type.contains("xml")
        && !content_type.contains("text/plain")
    {
        return Err(AppError::invalid(format!(
            "The URL is not an HTML page (Content-Type: {})",
            content_type.split(';').next().unwrap_or("unknown")
        )));
    }
    if let Some(len) = res.content_length() {
        if len as usize > MAX_PAGE_BYTES {
            return Err(AppError::invalid("Page is larger than 8 MiB; not parsing it"));
        }
    }

    let mut body: Vec<u8> = Vec::new();
    let mut stream = res.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| AppError::msg(format!("Connection dropped while reading the page: {e}")))?;
        if body.len() + chunk.len() > MAX_PAGE_BYTES {
            return Err(AppError::invalid("Page is larger than 8 MiB; not parsing it"));
        }
        body.extend_from_slice(&chunk);
    }
    let html = String::from_utf8_lossy(&body).to_string();
    let parsed = parse_html_links(&html, &final_url);
    let ParsedPage {
        title,
        mut links,
        candidates,
        duplicates,
    } = parsed;

    let mut probed = false;
    if probe_sizes && !links.is_empty() {
        probed = true;
        let referer = final_url.to_string();
        let jobs: Vec<(usize, String)> = links
            .iter()
            .take(MAX_PROBES)
            .enumerate()
            .map(|(i, link)| (i, link.url.clone()))
            .collect();
        let results: Vec<(usize, Option<u64>, Option<String>, Option<String>)> = futures::stream::iter(
            jobs.into_iter().map(|(i, url)| {
                let client = client.clone();
                let referer = referer.clone();
                async move {
                    let (size, ctype, disposition) = probe_one(&client, &url, &referer).await;
                    (i, size, ctype, disposition)
                }
            }),
        )
        .buffer_unordered(PROBE_CONCURRENCY)
        .collect()
        .await;
        for (i, size, ctype, disposition) in results {
            if let Some(link) = links.get_mut(i) {
                link.size = size;
                link.content_type = ctype;
                if let Some(name) = disposition {
                    let ext2 = file_extension(&name);
                    if !ext2.is_empty() && link.ext.is_empty() {
                        link.ext = ext2;
                    }
                }
            }
        }
    }

    Ok(ExtractResult {
        page_url: final_url.to_string(),
        page_title: title,
        links,
        total_candidates: candidates,
        duplicates_removed: duplicates,
        probed,
    })
}

async fn probe_one(
    client: &reqwest::Client,
    url: &str,
    referer: &str,
) -> (Option<u64>, Option<String>, Option<String>) {
    let head = client
        .head(url)
        .header(REFERER, referer)
        .timeout(Duration::from_secs(6))
        .send()
        .await;
    if let Ok(res) = head {
        if res.status().is_success() {
            let headers = res.headers().clone();
            let size = headers
                .get(reqwest::header::CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok())
                .filter(|v| *v > 0);
            let ctype = headers
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|v| v.split(';').next().unwrap_or(v).trim().to_string());
            let disposition = headers
                .get(CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(crate::security::filename_from_content_disposition);
            if size.is_some() || ctype.is_some() {
                return (size, ctype, disposition);
            }
        }
    }
    // Fallback: GET a single byte to read Content-Range/Content-Length.
    let req = client
        .get(url)
        .header(REFERER, referer)
        .header(RANGE, "bytes=0-0")
        .timeout(Duration::from_secs(6))
        .send()
        .await;
    match req {
        Ok(res) if res.status().is_success() => {
            let headers = res.headers().clone();
            let size = headers
                .get(CONTENT_RANGE)
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.rsplit('/').next())
                .and_then(|v| v.trim().parse::<u64>().ok())
                .or_else(|| {
                    if res.status().as_u16() == 200 {
                        headers
                            .get(reqwest::header::CONTENT_LENGTH)
                            .and_then(|v| v.to_str().ok())
                            .and_then(|v| v.parse::<u64>().ok())
                    } else {
                        None
                    }
                });
            let ctype = headers
                .get(CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .map(|v| v.split(';').next().unwrap_or(v).trim().to_string());
            let disposition = headers
                .get(CONTENT_DISPOSITION)
                .and_then(|v| v.to_str().ok())
                .and_then(crate::security::filename_from_content_disposition);
            drop(res);
            (size, ctype, disposition)
        }
        _ => (None, None, None),
    }
}
