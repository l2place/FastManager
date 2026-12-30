pub mod apply;
pub mod browser;
pub mod commands;
pub mod database;
pub mod engines;
pub mod error;
pub mod events;
pub mod filesystem;
pub mod incoming;
pub mod models;
pub mod network;
pub mod scheduler;
pub mod security;
pub mod settings;
pub mod state;
pub mod system;

use crate::browser::BrowserBridge;
use crate::engines::http::HttpEngine;
use crate::engines::torrent::TorrentEngine;
use crate::events::{spawn_ticker, Notifier};
use crate::network::{build_client, Governor, NetworkMonitor};
use crate::scheduler::Scheduler;
use crate::settings::{load_settings, save_settings, Settings};
use crate::state::AppState;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tracing_subscriber::EnvFilter;

async fn init_app(handle: tauri::AppHandle) -> Result<Arc<AppState>, String> {
    let data_dir = handle
        .path()
        .app_data_dir()
        .map_err(|e| format!("Could not resolve app data directory: {e}"))?;
    std::fs::create_dir_all(&data_dir).map_err(|e| format!("Cannot create data dir: {e}"))?;

    let db = database::init_db(&data_dir.join("fastmanager.db"))
        .await
        .map_err(|e| e.to_string())?;

    let mut settings_val = load_settings(&db).await.map_err(|e| e.to_string())?;
    settings_val.normalize();
    for dir in [
        &settings_val.default_download_dir,
        &settings_val.default_torrent_dir,
    ] {
        let _ = std::fs::create_dir_all(dir);
    }
    if !settings_val.temp_dir.trim().is_empty() {
        let _ = std::fs::create_dir_all(settings_val.temp_dir.trim());
    }
    save_settings(&db, &settings_val)
        .await
        .map_err(|e| e.to_string())?;

    let settings = Arc::new(parking_lot::RwLock::new(settings_val.clone()));
    let governor = Arc::new(Governor::new(settings_val.global_down_bps()));
    let monitor = Arc::new(NetworkMonitor::new());
    let persisted = NetworkMonitor::load_history(&db, 300).await;
    monitor.push_loaded(persisted);

    let client = match build_client(&settings_val) {
        Ok(c) => c,
        Err(e) => {
            tracing::warn!("HTTP client config rejected ({e}); falling back to direct connection");
            build_client(&Settings::default()).unwrap_or_else(|_| reqwest::Client::new())
        }
    };

    let notifier = Notifier::from_app(handle.clone());
    let http = HttpEngine::new(
        db.clone(),
        settings.clone(),
        governor.clone(),
        monitor.clone(),
        notifier.clone(),
        client,
    );
    let torrents = TorrentEngine::new(
        db.clone(),
        settings.clone(),
        monitor.clone(),
        notifier.clone(),
        data_dir.join("torrents"),
    );
    let browser = BrowserBridge::new();
    let scheduler = Scheduler::new(db.clone());

    let state = Arc::new(AppState {
        app: handle.clone(),
        db: db.clone(),
        data_dir: data_dir.clone(),
        settings: settings.clone(),
        http: http.clone(),
        torrents: torrents.clone(),
        governor: governor.clone(),
        monitor: monitor.clone(),
        browser: browser.clone(),
        scheduler: scheduler.clone(),
        shutdown_armed: AtomicBool::new(false),
        shutdown_deadline: parking_lot::Mutex::new(None),
        shutdown_prompted: AtomicBool::new(false),
    });

    handle.manage(state.clone());

    // Ensure the torrent session exists before the UI starts asking for it.
    if let Err(e) = torrents.ensure_session().await {
        tracing::warn!("torrent session did not start: {e}");
    }

    // Resume direct downloads that were running when the app last closed.
    let now = chrono::Utc::now().to_rfc3339();
    let _ = sqlx::query(
        "UPDATE downloads SET status='queued', speed=0, updated_at=? WHERE status='downloading'",
    )
    .bind(&now)
    .execute(&db)
    .await;
    http.pump().await;

    // Restore torrents and start the housekeeping ticker in the background.
    let state_bg = state.clone();
    tauri::async_runtime::spawn(async move {
        state_bg.torrents.restore_all().await;
        spawn_ticker(state_bg);
    });

    // Local browser bridge (failure is non-fatal and surfaced in Settings).
    if let Err(e) = browser.start(state.clone()).await {
        tracing::warn!("browser bridge did not start: {e}");
        events::notify(&handle, "warning", "Browser bridge offline", &e.to_string(), None);
    }

    // Keep the autostart registration pointing at the current executable.
    if settings_val.launch_on_startup {
        let _ = system::apply_autostart(true);
    }

    Ok(state)
}

#[tauri::command]
fn take_pending_torrent() -> Option<incoming::IncomingTorrent> {
    incoming::take_pending()
}

#[tauri::command]
fn hide_to_tray(window: tauri::WebviewWindow) -> Result<(), String> {
    window.hide().map_err(|e| e.to_string())
}

#[tauri::command]
fn quit_app(app: tauri::AppHandle) {
    app.exit(0);
}

fn build_tray(app: &tauri::AppHandle) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "Show FastManager", true, None::<&str>)?;
    let hide = MenuItem::with_id(app, "hide", "Run in background", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit FastManager", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &hide, &quit])?;

    let mut builder = TrayIconBuilder::with_id("fastmanager-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("FastManager")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => incoming::focus_main(app),
            "hide" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                if let Some(window) = app.get_webview_window("main") {
                    let visible = window.is_visible().unwrap_or(false);
                    let minimized = window.is_minimized().unwrap_or(false);
                    if visible && !minimized {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.unminimize();
                        let _ = window.set_focus();
                    }
                }
            }
        });

    if let Some(icon) = app.default_window_icon().cloned() {
        builder = builder.icon(icon);
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();

    let builder = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            incoming::focus_main(app);
            incoming::handle_args(app, &args, Some(&cwd));
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            let handle = app.handle().clone();
            // Initialise before the window loads so every command has state.
            match tauri::async_runtime::block_on(init_app(handle.clone())) {
                Ok(state) => {
                    let _ = state;
                    let args: Vec<String> = std::env::args().collect();
                    if args.iter().any(|a| a == "--minimized") {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.hide();
                        }
                    }
                    incoming::handle_args(&handle, &args, None);
                }
                Err(e) => {
                    eprintln!("FastManager failed to initialise: {e}");
                    let _ = handle.emit("fm://fatal", e);
                }
            }
            if let Err(e) = build_tray(&handle) {
                tracing::warn!("system tray unavailable: {e}");
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            take_pending_torrent,
            hide_to_tray,
            quit_app,
            // downloads
            commands::downloads::add_download,
            commands::downloads::list_downloads,
            commands::downloads::get_download,
            commands::downloads::get_download_logs,
            commands::downloads::get_recent_events,
            commands::downloads::pause_download,
            commands::downloads::resume_download,
            commands::downloads::stop_download,
            commands::downloads::restart_download,
            commands::downloads::delete_download,
            commands::downloads::set_download_priority,
            commands::downloads::set_download_speed_limit,
            commands::downloads::rename_download,
            commands::downloads::change_download_destination,
            commands::downloads::verify_download,
            commands::downloads::check_duplicate,
            commands::downloads::bulk_download_action,
            commands::downloads::extract_website_links,
            commands::downloads::download_extracted_links,
            commands::downloads::extract_archive,
            commands::downloads::open_containing_folder,
            commands::downloads::open_download_file,
            // torrents
            commands::torrents::add_torrent,
            commands::torrents::list_torrents,
            commands::torrents::get_torrent,
            commands::torrents::pause_torrent,
            commands::torrents::resume_torrent,
            commands::torrents::retry_torrent,
            commands::torrents::remove_torrent,
            commands::torrents::set_torrent_files,
            commands::torrents::verify_torrent,
            commands::torrents::get_torrent_files,
            commands::torrents::lookup_torrent_peers,
            commands::torrents::open_torrent_location,
            // settings / system
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::set_proxy_password,
            commands::settings::set_queue_mode,
            commands::settings::set_max_active_downloads,
            commands::settings::set_global_limits,
            commands::settings::list_categories,
            commands::settings::create_category,
            commands::settings::update_category,
            commands::settings::delete_category,
            commands::settings::list_schedules,
            commands::settings::save_schedule,
            commands::settings::delete_schedule,
            commands::settings::toggle_schedule,
            commands::settings::arm_auto_shutdown,
            commands::settings::confirm_shutdown,
            commands::settings::cancel_shutdown,
            commands::settings::get_browser_config,
            commands::settings::rotate_browser_token,
            commands::settings::restart_browser_bridge,
            commands::settings::get_browser_events,
            commands::settings::get_network_history,
            commands::settings::clear_network_stats,
            commands::settings::get_network_diagnostics,
            commands::settings::get_snapshot,
            commands::settings::get_stats,
            commands::settings::get_app_info,
            commands::settings::run_maintenance,
            commands::settings::open_external_url,
            commands::settings::open_folder,
        ]);

    let app = builder
        .build(tauri::generate_context!())
        .expect("error while building FastManager");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<Arc<AppState>>() {
                let state = state.inner().clone();
                tauri::async_runtime::block_on(async move {
                    state.http.shutdown_all().await;
                    state.torrents.shutdown().await;
                    state.browser.stop().await;
                });
            }
        }
    });
}
