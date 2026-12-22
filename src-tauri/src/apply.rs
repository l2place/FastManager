use crate::error::AppResult;
use crate::settings::{save_settings, Settings};
use crate::state::AppState;
use std::sync::Arc;

/// Persists new settings and applies every side effect that can change at
/// runtime: rate limits, HTTP client (proxy/TLS/IP family), torrent session
/// options, browser bridge, autostart and queue pumping.
pub async fn apply_settings(state: &Arc<AppState>, new: &Settings) -> AppResult<()> {
    let old = state.settings.read().clone();
    save_settings(&state.db, new).await?;
    *state.settings.write() = new.clone();

    // Rate limits.
    state.governor.set_global_bps(new.global_down_bps());
    state.torrents.apply_limits(new);

    // HTTP client: proxy, timeout, IP version.
    let client_changed = old.proxy_mode != new.proxy_mode
        || old.proxy_host != new.proxy_host
        || old.proxy_port != new.proxy_port
        || old.proxy_username != new.proxy_username
        || old.proxy_password != new.proxy_password
        || old.connection_timeout != new.connection_timeout
        || old.ip_version != new.ip_version;
    if client_changed {
        state.http.rebuild_client(new)?;
    }

    // Torrent session options are read when the session starts; rebuild it
    // when any of them change so every torrent continues under the new config.
    let torrent_restart = old.enable_dht != new.enable_dht
        || old.torrent_port != new.torrent_port
        || old.ip_version != new.ip_version
        || old.enable_http_trackers != new.enable_http_trackers
        || old.enable_udp_trackers != new.enable_udp_trackers
        || old.max_peers_per_torrent != new.max_peers_per_torrent
        || old.default_torrent_dir != new.default_torrent_dir;
    if torrent_restart {
        if let Err(e) = state.torrents.rebuild_session().await {
            tracing::warn!("torrent session rebuild failed: {e}");
        }
    }

    // Category organisation defaults.
    if old.default_download_dir != new.default_download_dir {
        let _ = std::fs::create_dir_all(&new.default_download_dir);
    }
    if old.default_torrent_dir != new.default_torrent_dir {
        let _ = std::fs::create_dir_all(&new.default_torrent_dir);
    }

    // Browser bridge: enable/disable or port change.
    if old.browser_integration != new.browser_integration || old.browser_port != new.browser_port {
        if let Err(e) = state.browser.start(state.clone()).await {
            tracing::warn!("browser bridge: {e}");
        }
    }

    // Autostart registration.
    if old.launch_on_startup != new.launch_on_startup {
        if let Err(e) = crate::system::apply_autostart(new.launch_on_startup) {
            tracing::warn!("autostart: {e}");
        }
    }

    // Queue limits may have loosened.
    state.http.pump().await;
    Ok(())
}
