use crate::error::AppResult;
use crate::security::{protect_secret, unprotect_secret};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sqlx::{Row, SqlitePool};
use std::path::PathBuf;

const SETTINGS_KEY: &str = "settings";
const PROXY_PASSWORD_KEY: &str = "proxy_password_protected";

pub const DEFAULT_ACCENT: &str = "#5865F2";
/// Old Ember Noir defaults. Configs that still hold one boot on Blurple instead.
const LEGACY_ACCENTS: [&str; 4] = ["#EF233C", "#E11D48", "#DC2626", "#FF2D55"];

fn normalize_accent(value: &str) -> String {
    let upper = value.trim().to_ascii_uppercase();
    let valid = upper.len() == 7
        && upper.starts_with('#')
        && upper[1..].chars().all(|c| c.is_ascii_hexdigit());
    if !valid || LEGACY_ACCENTS.contains(&upper.as_str()) {
        DEFAULT_ACCENT.to_string()
    } else {
        upper
    }
}

pub fn default_download_dir() -> String {
    let base = dirs::download_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Downloads")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("FastManager").to_string_lossy().to_string()
}

pub fn default_torrent_dir() -> String {
    default_download_dir()
}

pub fn generate_token() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    // ── General
    pub language: String,
    pub launch_on_startup: bool,
    pub start_minimized: bool,
    pub notifications: bool,
    pub default_download_dir: String,

    // ── Downloads
    pub max_active_downloads: u32,
    pub max_connections_per_download: u32,
    pub default_priority: i64,
    pub retry_count: u32,
    pub retry_interval: u64,
    pub queue_mode: String,
    pub auto_organize: bool,
    pub overwrite_policy: String,
    pub auto_extract: bool,
    pub verify_integrity: bool,
    pub temp_dir: String,
    pub keep_temp_on_failure: bool,

    // ── Torrents
    pub max_peers_per_torrent: u32,
    pub torrent_port: u16,
    pub enable_dht: bool,
    pub enable_pex: bool,
    pub enable_http_trackers: bool,
    pub enable_udp_trackers: bool,
    pub seed_after_complete: bool,
    pub seed_ratio_limit: f64,
    pub seed_time_limit_minutes: u64,
    pub torrent_up_limit_kbps: u64,
    pub torrent_down_limit_kbps: u64,
    pub default_torrent_dir: String,

    // ── Network
    pub proxy_mode: String,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub proxy_username: String,
    #[serde(skip)]
    pub proxy_password: String,
    pub connection_timeout: u64,
    pub ip_version: String,
    pub global_down_limit_kbps: u64,
    pub global_up_limit_kbps: u64,
    pub auto_reconnect: bool,

    // ── Browser
    pub browser_integration: bool,
    pub browser_intercept: bool,
    pub browser_supported_extensions: Vec<String>,
    pub browser_port: u16,
    pub browser_token: String,

    // ── Appearance
    pub theme: String,
    pub accent_color: String,
    pub animations: bool,
    pub particles: bool,
    pub layout_density: String,

    // ── Advanced
    pub log_level: String,
    pub shutdown_when_done: bool,
    /// What the close button does: "ask" | "tray" | "quit".
    pub close_behavior: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "en".into(),
            launch_on_startup: false,
            start_minimized: false,
            notifications: true,
            default_download_dir: default_download_dir(),

            max_active_downloads: 3,
            max_connections_per_download: 8,
            default_priority: 1,
            retry_count: 4,
            retry_interval: 3,
            queue_mode: "parallel".into(),
            auto_organize: true,
            overwrite_policy: "rename".into(),
            auto_extract: false,
            verify_integrity: true,
            temp_dir: String::new(),
            keep_temp_on_failure: true,

            max_peers_per_torrent: 100,
            torrent_port: 0,
            enable_dht: true,
            enable_pex: true,
            enable_http_trackers: true,
            enable_udp_trackers: true,
            seed_after_complete: true,
            seed_ratio_limit: 1.5,
            seed_time_limit_minutes: 0,
            torrent_up_limit_kbps: 0,
            torrent_down_limit_kbps: 0,
            default_torrent_dir: default_torrent_dir(),

            proxy_mode: "off".into(),
            proxy_host: String::new(),
            proxy_port: 8080,
            proxy_username: String::new(),
            proxy_password: String::new(),
            connection_timeout: 30,
            ip_version: "auto".into(),
            global_down_limit_kbps: 0,
            global_up_limit_kbps: 0,
            auto_reconnect: true,

            browser_integration: true,
            browser_intercept: true,
            browser_supported_extensions: vec![
                "zip", "rar", "7z", "tar", "gz", "iso", "pdf", "exe", "msi", "apk", "dmg", "mp4",
                "mkv", "mp3", "flac", "torrent",
            ]
            .into_iter()
            .map(String::from)
            .collect(),
            browser_port: 17777,
            browser_token: generate_token(),

            theme: "workbench".into(),
            accent_color: DEFAULT_ACCENT.into(),
            animations: true,
            particles: false,
            layout_density: "comfortable".into(),

            log_level: "info".into(),
            shutdown_when_done: false,
            close_behavior: "ask".into(),
        }
    }
}

impl Settings {
    /// Clamps every value into a sane range and fixes enum-like fields.
    pub fn normalize(&mut self) {
        self.max_active_downloads = self.max_active_downloads.clamp(1, 20);
        self.max_connections_per_download = self.max_connections_per_download.clamp(1, 32);
        self.default_priority = self.default_priority.clamp(0, 2);
        self.retry_count = self.retry_count.min(50);
        self.retry_interval = self.retry_interval.clamp(1, 600);
        if !matches!(self.queue_mode.as_str(), "parallel" | "sequential") {
            self.queue_mode = "parallel".into();
        }
        if !matches!(self.overwrite_policy.as_str(), "rename" | "overwrite" | "skip") {
            self.overwrite_policy = "rename".into();
        }
        self.max_peers_per_torrent = self.max_peers_per_torrent.clamp(10, 2000);
        if self.torrent_port != 0 && self.torrent_port < 1024 {
            self.torrent_port = 0;
        }
        if !self.seed_ratio_limit.is_finite() || self.seed_ratio_limit < 0.0 {
            self.seed_ratio_limit = 0.0;
        }
        self.seed_ratio_limit = self.seed_ratio_limit.min(1000.0);
        self.seed_time_limit_minutes = self.seed_time_limit_minutes.min(525_600);
        self.torrent_up_limit_kbps = self.torrent_up_limit_kbps.min(10_000_000);
        self.torrent_down_limit_kbps = self.torrent_down_limit_kbps.min(10_000_000);

        if !matches!(self.proxy_mode.as_str(), "off" | "http" | "socks5") {
            self.proxy_mode = "off".into();
        }
        if self.proxy_port == 0 {
            self.proxy_port = 8080;
        }
        self.connection_timeout = self.connection_timeout.clamp(3, 300);
        if !matches!(self.ip_version.as_str(), "auto" | "ipv4" | "ipv6") {
            self.ip_version = "auto".into();
        }
        self.global_down_limit_kbps = self.global_down_limit_kbps.min(10_000_000);
        self.global_up_limit_kbps = self.global_up_limit_kbps.min(10_000_000);

        if self.browser_port < 1024 {
            self.browser_port = 17777;
        }
        if self.browser_token.len() < 16 {
            self.browser_token = generate_token();
        }
        let mut exts: Vec<String> = Vec::new();
        for e in &self.browser_supported_extensions {
            let clean = e.trim().trim_start_matches('.').to_ascii_lowercase();
            if !clean.is_empty()
                && clean.len() <= 16
                && clean.chars().all(|c| c.is_ascii_alphanumeric())
                && !exts.contains(&clean)
            {
                exts.push(clean);
            }
            if exts.len() >= 64 {
                break;
            }
        }
        self.browser_supported_extensions = exts;

        if self.theme.trim().is_empty() || self.theme == "red-noir" {
            self.theme = "workbench".into();
        }
        self.particles = false;
        self.accent_color = normalize_accent(&self.accent_color);
        if !matches!(self.layout_density.as_str(), "comfortable" | "compact") {
            self.layout_density = "comfortable".into();
        }
        if !matches!(self.log_level.as_str(), "error" | "warn" | "info" | "debug" | "trace") {
            self.log_level = "info".into();
        }
        if !matches!(self.close_behavior.as_str(), "ask" | "tray" | "quit") {
            self.close_behavior = "ask".into();
        }
        if self.default_download_dir.trim().is_empty() {
            self.default_download_dir = default_download_dir();
        }
        if self.default_torrent_dir.trim().is_empty() {
            self.default_torrent_dir = default_torrent_dir();
        }
    }

    pub fn overwrite(&self) -> crate::filesystem::OverwritePolicy {
        crate::filesystem::OverwritePolicy::parse(&self.overwrite_policy)
    }

    /// Effective global download cap in bytes/sec (0 = unlimited).
    pub fn global_down_bps(&self) -> u64 {
        self.global_down_limit_kbps.saturating_mul(1024)
    }

    /// Effective torrent download cap: the tighter of the global and torrent-specific caps.
    pub fn effective_torrent_down_bps(&self) -> u64 {
        match (self.global_down_limit_kbps, self.torrent_down_limit_kbps) {
            (0, 0) => 0,
            (a, 0) => a * 1024,
            (0, b) => b * 1024,
            (a, b) => a.min(b) * 1024,
        }
    }

    /// Effective global upload cap (bytes/sec, 0 = unlimited).
    pub fn global_up_bps(&self) -> u64 {
        let up = self.torrent_up_limit_kbps;
        let glob = self.global_up_limit_kbps;
        match (glob, up) {
            (0, 0) => 0,
            (a, 0) => a * 1024,
            (0, b) => b * 1024,
            (a, b) => a.min(b) * 1024,
        }
    }
}

/// Loads settings; missing keys fall back to defaults. The proxy password lives
/// outside the JSON blob in protected form.
pub async fn load_settings(db: &SqlitePool) -> AppResult<Settings> {
    let row = sqlx::query("SELECT value FROM application_settings WHERE key = ?")
        .bind(SETTINGS_KEY)
        .fetch_optional(db)
        .await?;
    let mut settings = match row {
        Some(r) => {
            let raw: String = r.try_get("value")?;
            serde_json::from_str::<Settings>(&raw).unwrap_or_default()
        }
        None => Settings::default(),
    };
    let pw_row = sqlx::query("SELECT value FROM application_settings WHERE key = ?")
        .bind(PROXY_PASSWORD_KEY)
        .fetch_optional(db)
        .await?;
    if let Some(r) = pw_row {
        let token: String = r.try_get("value").unwrap_or_default();
        settings.proxy_password = unprotect_secret(&token);
    }
    settings.normalize();
    Ok(settings)
}

pub async fn save_settings(db: &SqlitePool, settings: &Settings) -> AppResult<()> {
    let json = serde_json::to_string(settings).map_err(|e| crate::error::AppError::msg(e.to_string()))?;
    let protected = protect_secret(&settings.proxy_password);
    let mut tx = db.begin().await?;
    sqlx::query(
        "INSERT INTO application_settings(key, value) VALUES(?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(SETTINGS_KEY)
    .bind(json)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO application_settings(key, value) VALUES(?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(PROXY_PASSWORD_KEY)
    .bind(protected)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_accent_is_blurple() {
        assert_eq!(Settings::default().accent_color, "#5865F2");
    }

    #[test]
    fn legacy_ember_accents_migrate_to_blurple() {
        for legacy in ["#EF233C", "#E11D48", "#DC2626", "#FF2D55", "#ef233c"] {
            let mut settings = Settings::default();
            settings.accent_color = legacy.into();
            settings.normalize();
            assert_eq!(settings.accent_color, "#5865F2");
        }
    }

    #[test]
    fn custom_accents_stay_respected() {
        let mut settings = Settings::default();
        settings.accent_color = "#22d3ee".into();
        settings.normalize();
        assert_eq!(settings.accent_color, "#22D3EE");
    }

    #[test]
    fn legacy_theme_and_particles_are_cleared() {
        let mut settings = Settings::default();
        settings.theme = "red-noir".into();
        settings.particles = true;
        settings.normalize();
        assert_eq!(settings.theme, "workbench");
        assert!(!settings.particles);
    }

    #[test]
    fn close_behavior_defaults_to_ask_and_rejects_unknown() {
        let mut settings = Settings::default();
        assert_eq!(settings.close_behavior, "ask");
        settings.close_behavior = "nonsense".into();
        settings.normalize();
        assert_eq!(settings.close_behavior, "ask");
        for valid in ["tray", "quit", "ask"] {
            settings.close_behavior = valid.into();
            settings.normalize();
            assert_eq!(settings.close_behavior, valid);
        }
    }

    #[test]
    fn invalid_accents_fall_back_to_blurple() {
        for bad in ["", "blue", "#12345", "#GGGGGG"] {
            assert_eq!(normalize_accent(bad), "#5865F2");
        }
    }
}
