use crate::error::{AppError, AppResult};
use crate::models::NetSample;
use crate::settings::Settings;
use parking_lot::Mutex;
use reqwest::dns::{Name, Resolve, Resolving};
use sqlx::SqlitePool;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_util::sync::CancellationToken;

pub const NET_HISTORY_CAP: usize = 600;

// ───────────────────────────── Rate limiting ─────────────────────────────

#[derive(Debug)]
struct Bucket {
    tokens: f64,
    last: Instant,
}

impl Bucket {
    fn new(rate: f64) -> Self {
        Self {
            tokens: rate,
            last: Instant::now(),
        }
    }

    /// Reserves `bytes` worth of tokens at `rate` bytes/sec and returns how long
    /// the caller must wait. Future time is scheduled so wait time is not
    /// double-credited on the next call.
    fn reserve(&mut self, bytes: f64, rate: f64) -> Duration {
        let now = Instant::now();
        if self.last < now {
            let elapsed = now.duration_since(self.last).as_secs_f64();
            self.tokens = (self.tokens + elapsed * rate).min(rate.max(bytes));
            self.last = now;
        }
        if self.tokens >= bytes {
            self.tokens -= bytes;
            return Duration::ZERO;
        }
        let deficit = bytes - self.tokens;
        self.tokens = 0.0;
        let wait = Duration::from_secs_f64(deficit / rate);
        let base = if self.last > now { self.last } else { now };
        self.last = base + wait;
        wait
    }
}

/// Global download cap shared by every HTTP/FTP worker.
pub struct Governor {
    global_bps: AtomicU64,
    bucket: Mutex<Bucket>,
}

impl Governor {
    pub fn new(global_bps: u64) -> Self {
        Self {
            global_bps: AtomicU64::new(global_bps),
            bucket: Mutex::new(Bucket::new(global_bps.max(1) as f64)),
        }
    }

    pub fn set_global_bps(&self, bps: u64) {
        self.global_bps.store(bps, Ordering::Relaxed);
    }

    pub fn global_bps(&self) -> u64 {
        self.global_bps.load(Ordering::Relaxed)
    }

    /// Waits until the global bucket allows `bytes`. Returns false if cancelled.
    pub async fn acquire(&self, bytes: u64, cancel: &CancellationToken) -> bool {
        let rate = self.global_bps.load(Ordering::Relaxed);
        if rate == 0 || bytes == 0 {
            return true;
        }
        let wait = {
            let mut bucket = self.bucket.lock();
            bucket.reserve(bytes as f64, rate as f64)
        };
        if wait.is_zero() {
            return true;
        }
        tokio::select! {
            _ = tokio::time::sleep(wait) => true,
            _ = cancel.cancelled() => false,
        }
    }
}

/// Per-download limiter. The limit is an atomic so changes from the UI apply
/// to running transfers without restarting workers.
pub struct TaskPacer {
    limit_bps: AtomicU64,
    bucket: Mutex<Bucket>,
}

impl TaskPacer {
    pub fn new(limit_bps: u64) -> Self {
        Self {
            limit_bps: AtomicU64::new(limit_bps),
            bucket: Mutex::new(Bucket::new(limit_bps.max(1) as f64)),
        }
    }

    pub fn set_limit(&self, bps: u64) {
        self.limit_bps.store(bps, Ordering::Relaxed);
    }

    pub fn limit(&self) -> u64 {
        self.limit_bps.load(Ordering::Relaxed)
    }

    pub async fn acquire(&self, bytes: u64, cancel: &CancellationToken) -> bool {
        let rate = self.limit_bps.load(Ordering::Relaxed);
        if rate == 0 || bytes == 0 {
            return true;
        }
        let wait = {
            let mut bucket = self.bucket.lock();
            bucket.reserve(bytes as f64, rate as f64)
        };
        if wait.is_zero() {
            return true;
        }
        tokio::select! {
            _ = tokio::time::sleep(wait) => true,
            _ = cancel.cancelled() => false,
        }
    }
}

// ───────────────────────────── HTTP client ─────────────────────────────

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IpFamily {
    V4,
    V6,
}

#[derive(Debug)]
struct FilteredResolver {
    family: IpFamily,
}

impl Resolve for FilteredResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_string();
        let family = self.family;
        Box::pin(async move {
            let addrs = tokio::net::lookup_host((host.as_str(), 0u16)).await?;
            let filtered: Vec<SocketAddr> = addrs
                .filter(|a| match family {
                    IpFamily::V4 => a.is_ipv4(),
                    IpFamily::V6 => a.is_ipv6(),
                })
                .collect();
            if filtered.is_empty() {
                let err: Box<dyn std::error::Error + Send + Sync> = Box::new(std::io::Error::new(
                    std::io::ErrorKind::NotFound,
                    "no addresses matched the configured IP version",
                ));
                return Err(err);
            }
            Ok(Box::new(filtered.into_iter()) as Box<dyn Iterator<Item = SocketAddr> + Send>)
        })
    }
}

pub const USER_AGENT: &str =
    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36 FastManager/1.0";

/// Builds the shared reqwest client from settings: proxy, IP family, timeouts,
/// redirects. Called at startup and whenever network settings change.
pub fn build_client(settings: &Settings) -> AppResult<reqwest::Client> {
    let mut builder = reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(settings.connection_timeout.clamp(3, 300)))
        .pool_idle_timeout(Duration::from_secs(90))
        .pool_max_idle_per_host(32)
        .tcp_nodelay(true)
        .redirect(reqwest::redirect::Policy::limited(10));

    match settings.ip_version.as_str() {
        "ipv4" => {
            builder = builder.dns_resolver(Arc::new(FilteredResolver { family: IpFamily::V4 }));
        }
        "ipv6" => {
            builder = builder.dns_resolver(Arc::new(FilteredResolver { family: IpFamily::V6 }));
        }
        _ => {}
    }

    let host = settings.proxy_host.trim();
    if settings.proxy_mode != "off" && !host.is_empty() {
        let scheme = if settings.proxy_mode == "socks5" { "socks5h" } else { "http" };
        let host_part = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host.to_string()
        };
        let proxy_url = format!("{scheme}://{host_part}:{}", settings.proxy_port);
        let mut proxy = reqwest::Proxy::all(&proxy_url)
            .map_err(|e| AppError::invalid(format!("Invalid proxy configuration: {e}")))?;
        if !settings.proxy_username.is_empty() {
            proxy = proxy.basic_auth(&settings.proxy_username, &settings.proxy_password);
        }
        builder = builder.proxy(proxy);
    }

    builder
        .build()
        .map_err(|e| AppError::msg(format!("Failed to build HTTP client: {e}")))
}

// ───────────────────────────── Network monitor ─────────────────────────────

/// Collects byte counters from every engine and produces once-per-second
/// samples for the live graph and the persisted statistics table.
pub struct NetworkMonitor {
    rx_window: AtomicU64,
    tx_window: AtomicU64,
    down_speed: AtomicU64,
    up_speed: AtomicU64,
    connections: AtomicU32,
    last_tick: Mutex<Instant>,
    history: Mutex<VecDeque<NetSample>>,
}

impl NetworkMonitor {
    pub fn new() -> Self {
        Self {
            rx_window: AtomicU64::new(0),
            tx_window: AtomicU64::new(0),
            down_speed: AtomicU64::new(0),
            up_speed: AtomicU64::new(0),
            connections: AtomicU32::new(0),
            last_tick: Mutex::new(Instant::now()),
            history: Mutex::new(VecDeque::with_capacity(NET_HISTORY_CAP)),
        }
    }

    pub fn add_rx(&self, bytes: u64) {
        if bytes > 0 {
            self.rx_window.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    pub fn add_tx(&self, bytes: u64) {
        if bytes > 0 {
            self.tx_window.fetch_add(bytes, Ordering::Relaxed);
        }
    }

    pub fn set_connections(&self, n: u32) {
        self.connections.store(n, Ordering::Relaxed);
    }

    pub fn down_speed(&self) -> u64 {
        self.down_speed.load(Ordering::Relaxed)
    }

    pub fn up_speed(&self) -> u64 {
        self.up_speed.load(Ordering::Relaxed)
    }

    pub fn connections(&self) -> u32 {
        self.connections.load(Ordering::Relaxed)
    }

    /// Computes speeds over the elapsed interval and pushes a sample.
    pub fn tick(&self, connections: u32) -> NetSample {
        let now = Instant::now();
        let elapsed = {
            let mut last = self.last_tick.lock();
            let e = now.duration_since(*last).as_secs_f64().max(0.001);
            *last = now;
            e
        };
        let rx = self.rx_window.swap(0, Ordering::Relaxed);
        let tx = self.tx_window.swap(0, Ordering::Relaxed);
        let down = (rx as f64 / elapsed) as u64;
        let up = (tx as f64 / elapsed) as u64;
        self.down_speed.store(down, Ordering::Relaxed);
        self.up_speed.store(up, Ordering::Relaxed);
        self.connections.store(connections, Ordering::Relaxed);
        let sample = NetSample {
            ts: chrono::Utc::now().timestamp_millis(),
            down_speed: down,
            up_speed: up,
            active_connections: connections,
        };
        {
            let mut h = self.history.lock();
            if h.len() >= NET_HISTORY_CAP {
                h.pop_front();
            }
            h.push_back(sample.clone());
        }
        sample
    }

    pub fn history(&self) -> Vec<NetSample> {
        self.history.lock().iter().cloned().collect()
    }

    pub fn push_loaded(&self, samples: Vec<NetSample>) {
        let mut h = self.history.lock();
        h.clear();
        for s in samples {
            if h.len() >= NET_HISTORY_CAP {
                h.pop_front();
            }
            h.push_back(s);
        }
    }

    pub async fn persist_sample(
        db: &SqlitePool,
        sample: &NetSample,
        total_downloaded: u64,
        total_uploaded: u64,
    ) -> AppResult<()> {
        let ts = chrono::DateTime::from_timestamp_millis(sample.ts)
            .unwrap_or_else(chrono::Utc::now)
            .to_rfc3339();
        sqlx::query(
            "INSERT INTO network_statistics(ts, down_speed, up_speed, total_downloaded, total_uploaded, active_connections) \
             VALUES(?, ?, ?, ?, ?, ?)",
        )
        .bind(ts)
        .bind(sample.down_speed as i64)
        .bind(sample.up_speed as i64)
        .bind(total_downloaded as i64)
        .bind(total_uploaded as i64)
        .bind(sample.active_connections as i64)
        .execute(db)
        .await?;
        Ok(())
    }

    pub async fn load_history(db: &SqlitePool, limit: i64) -> Vec<NetSample> {
        let rows = sqlx::query_as::<_, (String, i64, i64, i64)>(
            "SELECT ts, down_speed, up_speed, active_connections FROM network_statistics \
             ORDER BY id DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(db)
        .await
        .unwrap_or_default();
        let mut out: Vec<NetSample> = rows
            .into_iter()
            .rev()
            .map(|(ts, down, up, conns)| {
                let ms = chrono::DateTime::parse_from_rfc3339(&ts)
                    .map(|d| d.timestamp_millis())
                    .unwrap_or(0);
                NetSample {
                    ts: ms,
                    down_speed: down.max(0) as u64,
                    up_speed: up.max(0) as u64,
                    active_connections: conns.max(0) as u32,
                }
            })
            .collect();
        if out.len() > NET_HISTORY_CAP {
            out = out.split_off(out.len() - NET_HISTORY_CAP);
        }
        out
    }

    pub async fn prune(db: &SqlitePool) -> AppResult<u64> {
        let res = sqlx::query(
            "DELETE FROM network_statistics WHERE id NOT IN \
             (SELECT id FROM network_statistics ORDER BY id DESC LIMIT 6000)",
        )
        .execute(db)
        .await?;
        Ok(res.rows_affected())
    }
}
