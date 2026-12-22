//! End-to-end engine tests. They spin up local HTTP, FTP and BitTorrent peers
//! and drive the real engines against a temporary SQLite database.

use fastmanager_lib::database::init_db;
use fastmanager_lib::engines::http::HttpEngine;
use fastmanager_lib::engines::torrent::TorrentEngine;
use fastmanager_lib::engines::website;
use fastmanager_lib::events::Notifier;
use fastmanager_lib::models::{AddDownloadRequest, AddTorrentRequest};
use fastmanager_lib::network::{build_client, Governor, NetworkMonitor};
use fastmanager_lib::settings::{save_settings, Settings};
use parking_lot::RwLock;
use sha2::{Digest, Sha256};
use sqlx::SqlitePool;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

struct Harness {
    http: Arc<HttpEngine>,
    torrents: Arc<TorrentEngine>,
    _monitor: Arc<NetworkMonitor>,
    db: SqlitePool,
    dir: PathBuf,
    notes: Arc<Mutex<Vec<(String, String, String)>>>,
}

async fn setup(name: &str) -> Harness {
    let dir = std::env::temp_dir().join(format!("fm-it-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let db = init_db(&dir.join("test.db")).await.unwrap();
    let mut s = Settings::default();
    s.default_download_dir = dir.join("downloads").to_string_lossy().to_string();
    s.default_torrent_dir = dir.join("torrents").to_string_lossy().to_string();
    s.auto_organize = false;
    s.max_active_downloads = 3;
    s.max_connections_per_download = 4;
    s.retry_count = 2;
    s.retry_interval = 1;
    s.enable_dht = false;
    s.enable_http_trackers = false;
    s.enable_udp_trackers = false;
    s.seed_after_complete = true;
    s.seed_ratio_limit = 0.0;
    s.verify_integrity = true;
    s.notifications = true;
    s.normalize();
    std::fs::create_dir_all(&s.default_download_dir).unwrap();
    std::fs::create_dir_all(&s.default_torrent_dir).unwrap();
    save_settings(&db, &s).await.unwrap();

    let settings = Arc::new(RwLock::new(s.clone()));
    let monitor = Arc::new(NetworkMonitor::new());
    let governor = Arc::new(Governor::new(0));
    let notes: Arc<Mutex<Vec<(String, String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let notes_c = notes.clone();
    let notifier = Notifier::from_fn(move |kind, title, body, _| {
        notes_c
            .lock()
            .unwrap()
            .push((kind.to_string(), title.to_string(), body.to_string()));
    });
    let client = build_client(&s).unwrap();
    let http = HttpEngine::new(
        db.clone(),
        settings.clone(),
        governor,
        monitor.clone(),
        notifier.clone(),
        client,
    );
    let torrents = TorrentEngine::new(
        db.clone(),
        settings,
        monitor.clone(),
        notifier,
        dir.join("torrent-meta"),
    );
    Harness {
        http,
        torrents,
        _monitor: monitor,
        db,
        dir,
        notes,
    }
}

fn sha256_hex(data: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(data);
    hex::encode(h.finalize())
}

fn make_body(len: usize, seed: u64) -> Vec<u8> {
    (0..len)
        .map(|i| (((i as u64).wrapping_mul(31).wrapping_add(seed)) % 251) as u8)
        .collect()
}

async fn wait_http(h: &Harness, id: &str, timeout: Duration) -> fastmanager_lib::models::Download {
    let deadline = Instant::now() + timeout;
    loop {
        h.http.tick().await;
        let row = h.http.get_download(id).await.unwrap();
        if row.status == "completed" {
            return row;
        }
        if row.status == "failed" {
            panic!("download failed: {:?}", row.error);
        }
        if Instant::now() > deadline {
            panic!("timeout waiting for completion; status={} downloaded={}", row.status, row.downloaded);
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

// ───────────────────────────── Local HTTP server ─────────────────────────────

struct HttpServer {
    addr: SocketAddr,
    range_starts: Arc<Mutex<Vec<u64>>>,
    _requests: Arc<AtomicU64>,
}

const PAGE_HTML: &str = r#"<!doctype html><html><head><title>FastManager Test Page</title></head><body>
<a href="/docs/report.pdf">Annual report</a>
<a href="/docs/report.pdf#page=2">Annual report again</a>
<a href="media/poster.png">Poster relative link</a>
<img src="/media/poster.png" alt="poster">
<a href="mailto:someone@example.com">Mail</a>
<a href="javascript:void(0)">Script</a>
<a href="/about.html">About</a>
<a href="/files/archive.zip">Archive</a>
<video src="/videos/movie.mp4"></video>
</body></html>"#;

async fn start_http_server(body: Vec<u8>, throttle_ms: u64, honor_range: bool) -> HttpServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let range_starts = Arc::new(Mutex::new(Vec::new()));
    let requests = Arc::new(AtomicU64::new(0));
    let rs = range_starts.clone();
    let rq = requests.clone();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { break };
            let body = body.clone();
            let rs = rs.clone();
            let rq = rq.clone();
            tokio::spawn(async move {
                let _ = handle_http_conn(stream, body, throttle_ms, honor_range, rs, rq).await;
            });
        }
    });
    HttpServer {
        addr,
        range_starts,
        _requests: requests,
    }
}

async fn handle_http_conn(
    stream: TcpStream,
    body: Vec<u8>,
    throttle_ms: u64,
    honor_range: bool,
    range_starts: Arc<Mutex<Vec<u64>>>,
    requests: Arc<AtomicU64>,
) -> std::io::Result<()> {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    let mut request_line = String::new();
    let n = reader.read_line(&mut request_line).await?;
    if n == 0 {
        return Ok(());
    }
    requests.fetch_add(1, Ordering::Relaxed);
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_string();
    let path = parts.next().unwrap_or("/").to_string();
    let mut range_header: Option<String> = None;
    loop {
        let mut line = String::new();
        let n = reader.read_line(&mut line).await?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            if k.eq_ignore_ascii_case("range") {
                range_header = Some(v.trim().to_string());
            }
        }
    }

    let base = format!("http://{}/", "127.0.0.1");
    let full_url = if path.starts_with("http") { path.clone() } else { format!("{base}{}", path.trim_start_matches('/')) };
    let pathname = url::Url::parse(&full_url)
        .map(|u| u.path().to_string())
        .unwrap_or_else(|_| path.clone());

    if pathname == "/page.html" {
        let html = PAGE_HTML.as_bytes();
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            html.len()
        );
        writer.write_all(head.as_bytes()).await?;
        writer.write_all(html).await?;
        return Ok(());
    }

    if method == "HEAD" {
        let (len, ctype) = match pathname.rsplit('.').next().unwrap_or("") {
            "pdf" => (2_500_000u64, "application/pdf"),
            "png" => (420_000, "image/png"),
            "zip" => (9_000_000, "application/zip"),
            "mp4" => (15_000_000, "video/mp4"),
            _ => (1234, "application/octet-stream"),
        };
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"head-{}\"\r\nConnection: close\r\n\r\n",
            ctype, len, pathname
        );
        writer.write_all(head.as_bytes()).await?;
        return Ok(());
    }

    let (payload, filename, allow_range): (&[u8], &str, bool) = match pathname.as_str() {
        "/file" => (&body, "segmented-test.bin", honor_range),
        "/slow" => (&body, "slow-test.bin", honor_range),
        "/norange" => (&body, "single-stream.bin", false),
        _ => (&body, "default.bin", honor_range),
    };

    let mut start = 0usize;
    let mut end = payload.len().saturating_sub(1);
    let mut want_range = false;
    if allow_range {
        if let Some(h) = range_header.as_deref().and_then(|h| h.strip_prefix("bytes=")) {
            want_range = true;
            let mut it = h.split('-');
            let s = it.next().unwrap_or("").trim().parse::<usize>().unwrap_or(0);
            let e = it.next().unwrap_or("").trim().parse::<usize>().unwrap_or(payload.len() - 1);
            start = s.min(payload.len().saturating_sub(1));
            end = e.min(payload.len().saturating_sub(1));
            range_starts.lock().unwrap().push(start as u64);
        }
    }
    let slice = if start <= end && !payload.is_empty() { &payload[start..=end] } else { &[][..] };
    let status = if want_range { "206 Partial Content" } else { "200 OK" };
    let mut head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nAccept-Ranges: bytes\r\nETag: \"fm-etag\"\r\nContent-Disposition: attachment; filename=\"{}\"\r\nConnection: close\r\n",
        slice.len(), filename
    );
    if want_range {
        head.push_str(&format!("Content-Range: bytes {}-{}/{}\r\n", start, end, payload.len()));
    }
    head.push_str("\r\n");
    writer.write_all(head.as_bytes()).await?;
    if method == "GET" {
        for chunk in slice.chunks(64 * 1024) {
            if writer.write_all(chunk).await.is_err() {
                break;
            }
            if throttle_ms > 0 {
                tokio::time::sleep(Duration::from_millis(throttle_ms)).await;
            }
        }
    }
    let _ = writer.shutdown().await;
    Ok(())
}

// ───────────────────────────── HTTP engine tests ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn segmented_http_download_completes_with_checksum() {
    let h = setup("segmented").await;
    let body = make_body(3 * 1024 * 1024 + 12345, 7);
    let server = start_http_server(body.clone(), 0, true).await;
    let expected = sha256_hex(&body);

    let row = h
        .http
        .add_download(AddDownloadRequest {
            url: format!("http://{}/file", server.addr),
            connections: Some(4),
            checksum: Some(expected.clone()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(row.filename, "segmented-test.bin");
    assert!(row.resumable, "server advertises Range support");
    assert_eq!(row.total_size, Some(body.len() as i64));
    assert_eq!(row.connections, 4);

    let done = wait_http(&h, &row.id, Duration::from_secs(20)).await;
    assert_eq!(done.downloaded, body.len() as i64);
    assert_eq!(done.sha256.as_deref(), Some(expected.as_str()));
    let on_disk = std::fs::read(&done.file_path).unwrap();
    assert_eq!(on_disk, body, "downloaded file matches the served bytes");
    assert!(!std::path::Path::new(&done.temp_path).exists(), "temp part file removed");

    let starts = server.range_starts.lock().unwrap().clone();
    assert!(starts.iter().any(|s| *s > 0), "segmented download used multiple ranges: {starts:?}");
    assert!(starts.len() >= 3, "at least 3 range requests expected, got {starts:?}");

    let notes = h.notes.lock().unwrap().clone();
    assert!(notes.iter().any(|(k, t, _)| k == "success" && t == "Download complete"));
    let logs: Vec<String> = sqlx::query_scalar("SELECT event FROM download_history WHERE download_id = ?")
        .bind(&row.id)
        .fetch_all(&h.db)
        .await
        .unwrap();
    assert!(logs.iter().any(|e| e == "completed"));

    h.http.shutdown_all().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn paused_download_resumes_from_range_offset() {
    let h = setup("resume").await;
    let body = make_body(2 * 1024 * 1024, 21);
    let server = start_http_server(body.clone(), 35, true).await;

    let row = h
        .http
        .add_download(AddDownloadRequest {
            url: format!("http://{}/slow", server.addr),
            connections: Some(2),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(row.resumable);

    // Wait until a meaningful amount has been written, then pause.
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        h.http.tick().await;
        let cur = h.http.get_download(&row.id).await.unwrap();
        if cur.downloaded >= 300 * 1024 {
            break;
        }
        if Instant::now() > deadline {
            panic!("download progressed too slowly: {} bytes", cur.downloaded);
        }
        tokio::time::sleep(Duration::from_millis(40)).await;
    }
    h.http.pause(&row.id).await.unwrap();
    let paused_row = h.http.get_download(&row.id).await.unwrap();
    assert_eq!(paused_row.status, "paused");
    assert!(paused_row.downloaded > 0);
    assert!(paused_row.downloaded < body.len() as i64);
    assert!(paused_row.segments_json.is_some(), "segment progress saved for resume");

    // Resume and let it finish.
    h.http.resume(&row.id).await.unwrap();
    let done = wait_http(&h, &row.id, Duration::from_secs(25)).await;
    assert_eq!(done.downloaded, body.len() as i64);
    let on_disk = std::fs::read(&done.file_path).unwrap();
    assert_eq!(on_disk, body, "resumed file is byte-identical");
    let starts = server.range_starts.lock().unwrap().clone();
    assert!(
        starts.iter().filter(|s| **s > 0).count() >= 2,
        "expected resumed range requests with non-zero start: {starts:?}"
    );

    h.http.shutdown_all().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn non_resumable_server_falls_back_to_single_stream() {
    let h = setup("norange").await;
    let body = make_body(700 * 1024 + 99, 3);
    let server = start_http_server(body.clone(), 0, false).await;

    let row = h
        .http
        .add_download(AddDownloadRequest {
            url: format!("http://{}/norange", server.addr),
            connections: Some(8),
            ..Default::default()
        })
        .await
        .unwrap();
    assert!(!row.resumable, "200 response to a Range probe means no resume support");
    assert_eq!(row.filename, "single-stream.bin");

    let done = wait_http(&h, &row.id, Duration::from_secs(20)).await;
    assert_eq!(std::fs::read(&done.file_path).unwrap(), body);

    h.http.shutdown_all().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn checksum_mismatch_fails_the_download() {
    let h = setup("checksum").await;
    let body = make_body(512 * 1024, 5);
    let server = start_http_server(body, 0, true).await;
    let wrong = "0".repeat(64);

    let row = h
        .http
        .add_download(AddDownloadRequest {
            url: format!("http://{}/file", server.addr),
            checksum: Some(wrong),
            ..Default::default()
        })
        .await
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        h.http.tick().await;
        let cur = h.http.get_download(&row.id).await.unwrap();
        if cur.status == "failed" {
            let err = cur.error.unwrap_or_default();
            assert!(err.contains("Checksum mismatch"), "unexpected error: {err}");
            assert!(!std::path::Path::new(&cur.file_path).exists(), "bad file is not moved into place");
            break;
        }
        if cur.status == "completed" {
            panic!("download should not complete with a wrong checksum");
        }
        if Instant::now() > deadline {
            panic!("timeout waiting for checksum failure");
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    h.http.shutdown_all().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn add_download_reports_http_errors() {
    let h = setup("http-error").await;
    let body = make_body(1024, 1);
    let server = start_http_server(body, 0, true).await;
    // "/missing" serves default payload in the test server, so use an unreachable port instead.
    let err = h
        .http
        .add_download(AddDownloadRequest {
            url: "http://127.0.0.1:1/never".to_string(),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(!err.to_string().is_empty());
    // Invalid schemes are rejected before any network call.
    let err = h
        .http
        .add_download(AddDownloadRequest {
            url: "file:///etc/passwd".to_string(),
            ..Default::default()
        })
        .await
        .unwrap_err();
    assert!(err.to_string().to_lowercase().contains("scheme"));
    let _ = server.addr;
    let _ = std::fs::remove_dir_all(&h.dir);
}

// ───────────────────────────── Website extractor test ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn website_extractor_finds_dedupes_and_probes_links() {
    let h = setup("website").await;
    let server = start_http_server(make_body(1024, 1), 0, true).await;
    let client = h.http.client.read().clone();
    let result = website::extract_links(&client, &format!("http://{}/page.html", server.addr), true)
        .await
        .unwrap();
    assert_eq!(result.page_title, "FastManager Test Page");
    let urls: Vec<&str> = result.links.iter().map(|l| l.url.as_str()).collect();
    assert_eq!(result.links.len(), 4, "links: {urls:?}");
    assert_eq!(result.duplicates_removed, 2, "report.pdf linked twice and poster.png appears as link and image");
    assert!(urls.iter().all(|u| !u.contains("mailto") && !u.contains("javascript") && !u.ends_with(".html")));
    let pdf = result.links.iter().find(|l| l.ext == "pdf").expect("pdf link");
    assert_eq!(pdf.kind, "pdf");
    assert_eq!(pdf.category, "documents");
    assert_eq!(pdf.size, Some(2_500_000));
    let png = result.links.iter().find(|l| l.ext == "png").expect("image link");
    assert_eq!(png.kind, "image");
    assert_eq!(png.size, Some(420_000));
    let zip = result.links.iter().find(|l| l.ext == "zip").expect("zip link");
    assert_eq!(zip.kind, "archive");
    let mp4 = result.links.iter().find(|l| l.ext == "mp4").expect("video link");
    assert_eq!(mp4.kind, "video");
    assert!(result.links.iter().all(|l| l.size.is_some()));

    // Non-HTML targets are rejected cleanly.
    let err = website::extract_links(&client, &format!("http://{}/file", server.addr), false)
        .await
        .unwrap_err();
    assert!(err.to_string().contains("not an HTML page") || err.to_string().contains("not an HTML"));
    let _ = std::fs::remove_dir_all(&h.dir);
}

// ───────────────────────────── Local FTP server ─────────────────────────────

struct FtpServer {
    addr: SocketAddr,
    rest_used: Arc<AtomicU64>,
}

async fn start_ftp_server(body: Vec<u8>, throttle_ms: u64) -> FtpServer {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let rest_used = Arc::new(AtomicU64::new(0));
    let ru = rest_used.clone();
    tokio::spawn(async move {
        loop {
            let Ok((stream, _)) = listener.accept().await else { break };
            let body = body.clone();
            let ru = ru.clone();
            tokio::spawn(async move {
                let _ = handle_ftp_control(stream, body, throttle_ms, ru).await;
            });
        }
    });
    FtpServer { addr, rest_used }
}

async fn ftp_reply(
    w: &mut tokio::net::tcp::OwnedWriteHalf,
    line: &str,
) -> std::io::Result<()> {
    w.write_all(line.as_bytes()).await?;
    w.write_all(b"\r\n").await?;
    w.flush().await
}

async fn handle_ftp_control(
    stream: TcpStream,
    body: Vec<u8>,
    throttle_ms: u64,
    rest_used: Arc<AtomicU64>,
) -> std::io::Result<()> {
    let (r, mut w) = stream.into_split();
    let mut reader = BufReader::new(r);
    ftp_reply(&mut w, "220 FastManager test FTP ready").await?;
    let mut offset = 0usize;
    let mut data_listener: Option<TcpListener> = None;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line).await?;
        if n == 0 {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        let (cmd, arg) = match trimmed.split_once(' ') {
            Some((c, a)) => (c.to_ascii_uppercase(), a.trim().to_string()),
            None => (trimmed.to_ascii_uppercase(), String::new()),
        };
        match cmd.as_str() {
            "USER" => ftp_reply(&mut w, "331 Password required").await?,
            "PASS" => ftp_reply(&mut w, "230 Logged in").await?,
            "TYPE" => ftp_reply(&mut w, "200 Type set to I").await?,
            "PWD" => ftp_reply(&mut w, "257 \"/\" is current directory").await?,
            "CWD" => ftp_reply(&mut w, "250 Directory changed").await?,
            "OPTS" => ftp_reply(&mut w, "200 OK").await?,
            "NOOP" => ftp_reply(&mut w, "200 OK").await?,
            "SIZE" => ftp_reply(&mut w, &format!("213 {}", body.len())).await?,
            "EPSV" => {
                let l = TcpListener::bind("127.0.0.1:0").await?;
                let port = l.local_addr()?.port();
                data_listener = Some(l);
                ftp_reply(&mut w, &format!("229 Entering Extended Passive Mode (|||{port}|)")).await?;
            }
            "PASV" => {
                let l = TcpListener::bind("127.0.0.1:0").await?;
                let port = l.local_addr()?.port();
                data_listener = Some(l);
                ftp_reply(
                    &mut w,
                    &format!("227 Entering Passive Mode (127,0,0,1,{},{})", port / 256, port % 256),
                )
                .await?;
            }
            "REST" => {
                offset = arg.parse().unwrap_or(0);
                if offset > 0 {
                    rest_used.fetch_add(1, Ordering::Relaxed);
                }
                ftp_reply(&mut w, &format!("350 Restarting at {offset}")).await?;
            }
            "RETR" => {
                ftp_reply(&mut w, "150 Opening binary data connection").await?;
                if let Some(l) = data_listener.take() {
                    if let Ok((mut data, _)) = l.accept().await {
                        let slice = &body[offset.min(body.len())..];
                        for chunk in slice.chunks(64 * 1024) {
                            if data.write_all(chunk).await.is_err() {
                                break;
                            }
                            if throttle_ms > 0 {
                                tokio::time::sleep(Duration::from_millis(throttle_ms)).await;
                            }
                        }
                        let _ = data.shutdown().await;
                    }
                }
                ftp_reply(&mut w, "226 Transfer complete").await?;
            }
            "QUIT" => {
                let _ = ftp_reply(&mut w, "221 Bye").await;
                break;
            }
            _ => ftp_reply(&mut w, "502 Command not implemented").await?,
        }
    }
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ftp_download_pauses_with_rest_and_resumes() {
    let h = setup("ftp").await;
    let body = make_body(1024 * 1024 + 777, 11);
    let server = start_ftp_server(body.clone(), 25).await;

    let row = h
        .http
        .add_download(AddDownloadRequest {
            url: format!("ftp://tester:secret@127.0.0.1:{}/pub/ftp-test.bin", server.addr.port()),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(row.kind, "ftp");
    assert_eq!(row.filename, "ftp-test.bin");

    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        h.http.tick().await;
        let cur = h.http.get_download(&row.id).await.unwrap();
        if cur.downloaded >= 220 * 1024 {
            break;
        }
        if cur.status == "failed" {
            panic!("ftp failed early: {:?}", cur.error);
        }
        if Instant::now() > deadline {
            panic!("ftp progressed too slowly: {} bytes status={}", cur.downloaded, cur.status);
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    h.http.pause(&row.id).await.unwrap();
    let paused = h.http.get_download(&row.id).await.unwrap();
    assert_eq!(paused.status, "paused");
    assert!(paused.downloaded > 0 && paused.downloaded < body.len() as i64);

    h.http.resume(&row.id).await.unwrap();
    let done = wait_http(&h, &row.id, Duration::from_secs(25)).await;
    assert_eq!(done.downloaded, body.len() as i64);
    assert_eq!(std::fs::read(&done.file_path).unwrap(), body, "FTP resumed file is byte-identical");
    assert!(server.rest_used.load(Ordering::Relaxed) >= 1, "FTP REST was used to resume");

    h.http.shutdown_all().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}

#[test]
fn private_ip_classification() {
    use fastmanager_lib::engines::torrent::is_private_ip;
    for ip in [
        "127.0.0.1", "10.1.2.3", "172.16.5.4", "192.168.1.9", "169.254.1.1", "100.64.0.1", "0.0.0.0",
        "::1", "fe80::1", "fd12:3456::1", "::ffff:192.168.0.5",
    ] {
        assert!(is_private_ip(ip), "{ip} should be treated as private");
    }
    for ip in ["8.8.8.8", "1.1.1.1", "185.220.101.34", "2606:4700:4700::1111"] {
        assert!(!is_private_ip(ip), "{ip} should be treated as public");
    }
}

// ───────────────────────────── BitTorrent engine test ─────────────────────────────

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn torrent_downloads_from_local_peer_and_seeds() {
    use librqbit::spawn_utils::BlockingSpawner;
    use librqbit::{AddTorrent, AddTorrentOptions, ListenerOptions, Session, SessionOptions};

    let h = setup("torrent").await;
    let seed_dir = h.dir.join("seed");
    std::fs::create_dir_all(&seed_dir).unwrap();
    let data = make_body(8 * 1024 * 1024 + 333, 42);
    let payload = seed_dir.join("payload.bin");
    std::fs::write(&payload, &data).unwrap();
    let expected = sha256_hex(&data);

    let spawner = BlockingSpawner::new(2);
    let created = librqbit::create_torrent(
        &payload,
        librqbit::CreateTorrentOptions {
            name: None,
            trackers: vec![],
            piece_length: Some(32 * 1024),
        },
        &spawner,
    )
    .await
    .unwrap();
    let torrent_bytes = created.as_bytes().unwrap();
    let torrent_path = h.dir.join("payload.torrent");
    std::fs::write(&torrent_path, &torrent_bytes).unwrap();

    // Local seeder session bound to 127.0.0.1.
    let mut sopts = SessionOptions::default();
    sopts.dht = None;
    sopts.persistence = None;
    sopts.fastresume = false;
    sopts.disable_trackers = true;
    sopts.disable_local_service_discovery = true;
    let mut listen = ListenerOptions::default();
    listen.listen_addr = "127.0.0.1:0".parse().unwrap();
    sopts.listen = Some(listen);
    let seeder = Session::new_with_opts(seed_dir.clone(), sopts).await.unwrap();
    let seed_handle = seeder
        .add_torrent(
            AddTorrent::from_bytes(torrent_bytes.clone()),
            Some(AddTorrentOptions {
                output_folder: Some(seed_dir.to_string_lossy().to_string()),
                overwrite: true,
                paused: false,
                disable_trackers: true,
                ..Default::default()
            }),
        )
        .await
        .unwrap()
        .into_handle()
        .unwrap();
    seed_handle.wait_until_initialized().await.unwrap();
    let seeder_addr = seeder.listen_addr().expect("seeder is listening");

    let out_dir = h.dir.join("torrent-out");
    std::fs::create_dir_all(&out_dir).unwrap();
    let row = h
        .torrents
        .add_torrent(AddTorrentRequest {
            source: torrent_path.to_string_lossy().to_string(),
            kind: "file".into(),
            dest_dir: Some(out_dir.to_string_lossy().to_string()),
            only_files: None,
            paused: Some(false),
            initial_peers: Some(vec![seeder_addr.to_string()]),
        })
        .await
        .unwrap();

    let deadline = Instant::now() + Duration::from_secs(60);
    let mut finished = false;
    let mut saw_seeding = false;
    let mut saw_local_peer = false;
    let mut peer_sample = String::new();
    let mut ticks = 0u32;
    loop {
        ticks += 1;
        h.http.tick().await;
        h.torrents.tick().await;
        let views = h.torrents.list_views().await.unwrap();
        if let Some(v) = views.iter().find(|v| v.torrent.id == row.id) {
            if v.torrent.completed_at.is_some() {
                finished = true;
            }
            if v.torrent.status == "seeding" {
                saw_seeding = true;
            }
            if !v.connected_peers.is_empty() && peer_sample.is_empty() {
                peer_sample = format!("{:?}", v.connected_peers);
            }
            if v.connected_peers
                .iter()
                .any(|p| p.ip == "127.0.0.1" && p.private && p.located && p.country_code.as_deref() == Some("LAN"))
            {
                saw_local_peer = true;
            }
            if v.torrent.status == "error" {
                panic!("torrent error: {:?}", v.torrent.error);
            }
            if finished && saw_seeding {
                assert_eq!(v.torrent.total_size, data.len() as i64);
                assert_eq!(v.torrent.downloaded, data.len() as i64);
                assert!((v.torrent.progress - 1.0).abs() < 0.001);
                assert!(!v.files.is_empty());
                break;
            }
        }
        if Instant::now() > deadline {
            let views = h.torrents.list_views().await.unwrap();
            panic!(
                "timeout waiting for torrent completion: {:?}",
                views.iter().map(|v| (&v.torrent.status, v.torrent.downloaded, v.torrent.total_size, v.torrent.error.clone())).collect::<Vec<_>>()
            );
        }
        tokio::time::sleep(Duration::from_millis(15)).await;
    }

    // Locate the downloaded payload inside the output folder and compare bytes.
    let mut found: Option<PathBuf> = None;
    let mut stack = vec![out_dir.clone()];
    while let Some(d) = stack.pop() {
        if let Ok(rd) = std::fs::read_dir(&d) {
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.file_name().map(|n| n == "payload.bin").unwrap_or(false) {
                    found = Some(p);
                }
            }
        }
    }
    let downloaded = found.expect("payload.bin written by the torrent engine");
    assert_eq!(sha256_hex(&std::fs::read(&downloaded).unwrap()), expected);
    assert!(
        saw_local_peer,
        "connected peers list should expose the local seeder's IP and mark it as LAN (ticks={ticks}, sample={peer_sample})"
    );

    // Pause and remove cleanly.
    h.torrents.pause(&row.id).await.unwrap();
    let paused = h.torrents.list_views().await.unwrap().into_iter().find(|v| v.torrent.id == row.id).unwrap();
    assert_eq!(paused.torrent.status, "paused");
    h.torrents.remove(&row.id, false).await.unwrap();
    assert!(h.torrents.list_views().await.unwrap().is_empty());

    // Re-adding the same torrent while its file is still on disk must verify and
    // resume instead of failing with "allow_overwrite = false".
    let readded = h
        .torrents
        .add_torrent(AddTorrentRequest {
            source: torrent_path.to_string_lossy().to_string(),
            kind: "file".into(),
            dest_dir: Some(out_dir.to_string_lossy().to_string()),
            only_files: None,
            paused: Some(false),
            initial_peers: Some(vec![seeder_addr.to_string()]),
        })
        .await
        .unwrap();
    let readd_deadline = Instant::now() + Duration::from_secs(30);
    loop {
        h.http.tick().await;
        h.torrents.tick().await;
        let views = h.torrents.list_views().await.unwrap();
        if let Some(v) = views.iter().find(|v| v.torrent.id == readded.id) {
            if v.torrent.status == "error" {
                panic!("re-adding an existing torrent failed: {:?}", v.torrent.error);
            }
            if v.torrent.completed_at.is_some() && (v.torrent.status == "seeding" || v.torrent.status == "completed") {
                assert_eq!(v.torrent.downloaded, data.len() as i64, "existing file was re-checked, not re-downloaded");
                break;
            }
        }
        if Instant::now() > readd_deadline {
            panic!("timeout waiting for re-added torrent to verify/complete");
        }
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    h.torrents.remove(&readded.id, true).await.unwrap();

    h.torrents.shutdown().await;
    seeder.stop().await;
    let _ = std::fs::remove_dir_all(&h.dir);
}
