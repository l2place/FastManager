use crate::error::{AppError, AppResult};
use crate::models::{AddDownloadRequest, AddTorrentRequest, BrowserConfig};
use crate::state::AppState;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use std::net::{Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicBool, AtomicU16, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio_util::sync::CancellationToken;
use tower_http::cors::{Any, CorsLayer};

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn query_token(uri: &Uri) -> Option<String> {
    let q = uri.query()?;
    url::form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == "token")
        .map(|(_, v)| v.to_string())
}

fn authorized(headers: &HeaderMap, uri: &Uri, token: &str) -> bool {
    let provided = headers
        .get("x-fm-token")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string)
        .or_else(|| {
            headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer ").map(str::to_string))
        })
        .or_else(|| query_token(uri));
    match provided {
        Some(p) => constant_time_eq(p.as_bytes(), token.as_bytes()),
        None => false,
    }
}

async fn record_event(
    state: &Arc<AppState>,
    source: &str,
    action: &str,
    url: Option<&str>,
    status: &str,
) {
    let ts = chrono::Utc::now().to_rfc3339();
    let _ = sqlx::query(
        "INSERT INTO browser_events(ts, source, action, url, status) VALUES(?, ?, ?, ?, ?)",
    )
    .bind(ts)
    .bind(source)
    .bind(action)
    .bind(url)
    .bind(status)
    .execute(&state.db)
    .await;
}

fn ok_json(v: Value) -> Response {
    (StatusCode::OK, Json(v)).into_response()
}

fn err_json(code: StatusCode, msg: impl Into<String>) -> Response {
    (code, Json(json!({ "ok": false, "error": msg.into() }))).into_response()
}

async fn root() -> Response {
    ok_json(json!({
        "app": "FastManager",
        "version": env!("CARGO_PKG_VERSION"),
        "tagline": "Desktop download manager.",
        "auth": "Send X-FM-Token: <token> (or ?token=). Token is shown in FastManager → Settings → Browser.",
        "endpoints": {
            "GET /ping": "health check",
            "GET /api/status": "queue statistics",
            "POST /api/download": { "url": "http(s)/ftp URL", "filename": "optional", "referer": "optional", "category": "optional", "source": "chrome|firefox|edge|brave" },
            "POST /api/magnet": { "magnet": "magnet URI", "destDir": "optional", "source": "browser" },
            "POST /api/extract": { "url": "page URL", "probe": true }
        }
    }))
}

async fn ping(State(state): State<Arc<AppState>>) -> Response {
    let (integration, intercept, extensions) = {
        let s = state.settings.read();
        (
            s.browser_integration,
            s.browser_intercept,
            s.browser_supported_extensions.clone(),
        )
    };
    ok_json(json!({
        "ok": true,
        "app": "FastManager",
        "version": env!("CARGO_PKG_VERSION"),
        "integration": integration,
        "intercept": intercept,
        "extensions": extensions,
    }))
}

#[derive(Deserialize)]
struct DownloadBody {
    url: String,
    #[serde(default)]
    filename: Option<String>,
    #[serde(default)]
    referer: Option<String>,
    #[serde(default)]
    category: Option<String>,
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    dest_dir: Option<String>,
}

async fn api_download(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<DownloadBody>,
) -> Response {
    let (token, integration) = {
        let s = state.settings.read();
        (s.browser_token.clone(), s.browser_integration)
    };
    if !integration {
        return err_json(StatusCode::FORBIDDEN, "Browser integration is disabled in FastManager settings");
    }
    if !authorized(&headers, &uri, &token) {
        record_event(&state, body.source.as_deref().unwrap_or("browser"), "download", Some(&body.url), "unauthorized").await;
        return err_json(StatusCode::UNAUTHORIZED, "Invalid or missing FastManager token");
    }
    let source = body.source.unwrap_or_else(|| "browser".into());
    let url = body.url.trim().to_string();
    if url.to_ascii_lowercase().starts_with("magnet:") {
        let req = AddTorrentRequest {
            source: url.clone(),
            kind: "magnet".into(),
            dest_dir: None,
            only_files: None,
            paused: Some(false),
            initial_peers: None,
        };
        return match state.torrents.add_torrent(req).await {
            Ok(t) => {
                record_event(&state, &source, "magnet", Some(&url), "queued").await;
                ok_json(json!({ "ok": true, "kind": "torrent", "id": t.id }))
            }
            Err(e) => {
                record_event(&state, &source, "magnet", Some(&url), "error").await;
                err_json(StatusCode::BAD_REQUEST, e.to_string())
            }
        };
    }
    let req = AddDownloadRequest {
        url: url.clone(),
        filename: body.filename,
        referer: body.referer,
        category: body.category,
        dest_dir: body.dest_dir,
        source: Some(source.clone()),
        ..Default::default()
    };
    match state.http.add_download(req).await {
        Ok(d) => {
            record_event(&state, &source, "download", Some(&url), "queued").await;
            ok_json(json!({ "ok": true, "kind": "download", "id": d.id, "filename": d.filename }))
        }
        Err(e) => {
            record_event(&state, &source, "download", Some(&url), "error").await;
            err_json(StatusCode::BAD_REQUEST, e.to_string())
        }
    }
}

#[derive(Deserialize)]
struct MagnetBody {
    magnet: String,
    #[serde(default)]
    dest_dir: Option<String>,
    #[serde(default)]
    source: Option<String>,
}

async fn api_magnet(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<MagnetBody>,
) -> Response {
    let (token, integration) = {
        let s = state.settings.read();
        (s.browser_token.clone(), s.browser_integration)
    };
    let source = body.source.unwrap_or_else(|| "browser".into());
    if !integration {
        return err_json(StatusCode::FORBIDDEN, "Browser integration is disabled in FastManager settings");
    }
    if !authorized(&headers, &uri, &token) {
        record_event(&state, &source, "magnet", Some(&body.magnet), "unauthorized").await;
        return err_json(StatusCode::UNAUTHORIZED, "Invalid or missing FastManager token");
    }
    let req = AddTorrentRequest {
        source: body.magnet.clone(),
        kind: "magnet".into(),
        dest_dir: body.dest_dir,
        only_files: None,
        paused: Some(false),
        initial_peers: None,
    };
    match state.torrents.add_torrent(req).await {
        Ok(t) => {
            record_event(&state, &source, "magnet", Some(&body.magnet), "queued").await;
            ok_json(json!({ "ok": true, "kind": "torrent", "id": t.id }))
        }
        Err(e) => {
            record_event(&state, &source, "magnet", Some(&body.magnet), "error").await;
            err_json(StatusCode::BAD_REQUEST, e.to_string())
        }
    }
}

#[derive(Deserialize)]
struct ExtractBody {
    url: String,
    #[serde(default)]
    probe: Option<bool>,
}

async fn api_extract(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    Json(body): Json<ExtractBody>,
) -> Response {
    let (token, integration) = {
        let s = state.settings.read();
        (s.browser_token.clone(), s.browser_integration)
    };
    if !integration {
        return err_json(StatusCode::FORBIDDEN, "Browser integration is disabled in FastManager settings");
    }
    if !authorized(&headers, &uri, &token) {
        return err_json(StatusCode::UNAUTHORIZED, "Invalid or missing FastManager token");
    }
    let client = state.http.client.read().clone();
    match crate::engines::website::extract_links(&client, &body.url, body.probe.unwrap_or(true)).await {
        Ok(result) => {
            record_event(&state, "browser", "extract", Some(&body.url), "ok").await;
            ok_json(json!({ "ok": true, "result": result }))
        }
        Err(e) => err_json(StatusCode::BAD_REQUEST, e.to_string()),
    }
}

async fn api_status(State(state): State<Arc<AppState>>, headers: HeaderMap, uri: Uri) -> Response {
    let token = state.settings.read().browser_token.clone();
    if !authorized(&headers, &uri, &token) {
        return err_json(StatusCode::UNAUTHORIZED, "Invalid or missing FastManager token");
    }
    let active: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM downloads WHERE status IN ('downloading','queued')",
    )
    .fetch_one(&state.db)
    .await
    .unwrap_or(0);
    let completed: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM downloads WHERE status = 'completed'")
            .fetch_one(&state.db)
            .await
            .unwrap_or(0);
    let torrents: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM torrents")
        .fetch_one(&state.db)
        .await
        .unwrap_or(0);
    ok_json(json!({
        "ok": true,
        "active": active,
        "completed": completed,
        "torrents": torrents,
        "downloadSpeed": state.monitor.down_speed(),
        "uploadSpeed": state.monitor.up_speed(),
    }))
}

/// Local HTTP bridge the browser extensions talk to. Bound to 127.0.0.1 only.
pub struct BrowserBridge {
    running: AtomicBool,
    bound_port: AtomicU16,
    cancel: Mutex<Option<CancellationToken>>,
    join: Mutex<Option<tokio::task::JoinHandle<()>>>,
    last_error: Mutex<Option<String>>,
}

impl BrowserBridge {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            running: AtomicBool::new(false),
            bound_port: AtomicU16::new(0),
            cancel: Mutex::new(None),
            join: Mutex::new(None),
            last_error: Mutex::new(None),
        })
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Relaxed)
    }

    pub fn port(&self) -> u16 {
        self.bound_port.load(Ordering::Relaxed)
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error.lock().clone()
    }

    pub fn config(&self, state: &Arc<AppState>) -> BrowserConfig {
        let s = state.settings.read().clone();
        let port = if self.is_running() { self.port() } else { s.browser_port };
        BrowserConfig {
            port,
            token: s.browser_token.clone(),
            running: self.is_running(),
            url: format!("http://127.0.0.1:{port}"),
            intercept_enabled: s.browser_intercept,
            supported_extensions: s.browser_supported_extensions.clone(),
        }
    }

    pub async fn stop(&self) {
        if let Some(token) = self.cancel.lock().take() {
            token.cancel();
        }
        let join = self.join.lock().take();
        if let Some(j) = join {
            let _ = tokio::time::timeout(Duration::from_secs(3), j).await;
        }
        self.running.store(false, Ordering::Relaxed);
        self.bound_port.store(0, Ordering::Relaxed);
    }

    pub async fn start(self: &Arc<Self>, state: Arc<AppState>) -> AppResult<()> {
        self.stop().await;
        let (enabled, port) = {
            let s = state.settings.read();
            (s.browser_integration, s.browser_port)
        };
        if !enabled {
            return Ok(());
        }
        let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                let msg = format!("Browser bridge could not bind 127.0.0.1:{port}: {e}");
                *self.last_error.lock() = Some(msg.clone());
                return Err(AppError::msg(msg));
            }
        };
        let router = Router::new()
            .route("/", get(root))
            .route("/ping", get(ping))
            .route("/api/status", get(api_status))
            .route("/api/download", post(api_download))
            .route("/api/magnet", post(api_magnet))
            .route("/api/extract", post(api_extract))
            .layer(
                CorsLayer::new()
                    .allow_origin(Any)
                    .allow_methods(Any)
                    .allow_headers(Any),
            )
            .with_state(state);

        let token = CancellationToken::new();
        let token_c = token.clone();
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async move { token_c.cancelled().await })
                .await;
        });
        *self.cancel.lock() = Some(token);
        *self.join.lock() = Some(handle);
        *self.last_error.lock() = None;
        self.bound_port.store(port, Ordering::Relaxed);
        self.running.store(true, Ordering::Relaxed);
        Ok(())
    }
}
