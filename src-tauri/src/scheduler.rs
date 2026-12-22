use crate::database::log_event;
use crate::events::notify;
use crate::models::{AddDownloadRequest, Schedule};
use crate::state::AppState;
use chrono::{Datelike, Local, NaiveDateTime, Timelike};
use sqlx::SqlitePool;
use std::sync::Arc;

pub struct Scheduler {
    pub db: SqlitePool,
}

impl Scheduler {
    pub fn new(db: SqlitePool) -> Arc<Self> {
        Arc::new(Self { db })
    }

    pub async fn list(&self) -> Vec<Schedule> {
        sqlx::query_as::<_, Schedule>("SELECT * FROM schedules ORDER BY created_at DESC")
            .fetch_all(&self.db)
            .await
            .unwrap_or_default()
    }

    /// Evaluates every enabled schedule against the local clock and fires the
    /// ones that are due. Called once per second from the ticker.
    pub async fn tick(self: &Arc<Self>, state: &Arc<AppState>) {
        let now = Local::now();
        let schedules: Vec<Schedule> = match sqlx::query_as::<_, Schedule>(
            "SELECT * FROM schedules WHERE enabled = 1",
        )
        .fetch_all(&self.db)
        .await
        {
            Ok(s) => s,
            Err(_) => return,
        };
        for s in schedules {
            let due = if let Some(run_at) = s.run_at.as_deref().filter(|v| !v.trim().is_empty()) {
                match parse_local_dt(run_at) {
                    Some(dt) => s.last_run.is_none() && now.naive_local() >= dt,
                    None => false,
                }
            } else if let Some(tod) = s.time_of_day.as_deref().filter(|v| !v.trim().is_empty()) {
                match parse_time(tod) {
                    Some((h, m)) => {
                        let day_matches = match s.days.as_deref().filter(|v| !v.trim().is_empty()) {
                            Some(days) => days
                                .split(',')
                                .filter_map(|d| d.trim().parse::<u32>().ok())
                                .any(|d| d == now.weekday().num_days_from_sunday()),
                            None => true,
                        };
                        let time_matches = now.hour() == h as u32 && now.minute() == m as u32;
                        let already_ran_today = s
                            .last_run
                            .as_deref()
                            .and_then(|lr| chrono::DateTime::parse_from_rfc3339(lr).ok())
                            .map(|lr| lr.with_timezone(&Local).date_naive() == now.date_naive())
                            .unwrap_or(false);
                        day_matches && time_matches && !already_ran_today
                    }
                    None => false,
                }
            } else {
                false
            };
            if !due {
                continue;
            }

            // Mark before firing so a slow action never double-fires.
            let is_one_shot = s.run_at.as_deref().map(|v| !v.trim().is_empty()).unwrap_or(false);
            let now_iso = chrono::Utc::now().to_rfc3339();
            let _ = sqlx::query("UPDATE schedules SET last_run = ?, enabled = ? WHERE id = ?")
                .bind(&now_iso)
                .bind(if is_one_shot { 0 } else { 1 })
                .bind(&s.id)
                .execute(&self.db)
                .await;

            match fire(&s, state).await {
                Ok(detail) => {
                    let _ = log_event(
                        &self.db,
                        None,
                        None,
                        "schedule",
                        Some(&format!("{} → {} ({})", s.name, s.action, detail)),
                    )
                    .await;
                    if state.settings.read().notifications {
                        notify(
                            &state.app,
                            "info",
                            "Scheduled task ran",
                            &format!("{} — {}", s.name, detail),
                            None,
                        );
                    }
                }
                Err(e) => {
                    let _ = log_event(
                        &self.db,
                        None,
                        None,
                        "schedule-failed",
                        Some(&format!("{} → {}: {}", s.name, s.action, e)),
                    )
                    .await;
                    if state.settings.read().notifications {
                        notify(
                            &state.app,
                            "error",
                            "Scheduled task failed",
                            &format!("{} — {}", s.name, e),
                            None,
                        );
                    }
                }
            }
        }
    }
}

fn parse_local_dt(raw: &str) -> Option<NaiveDateTime> {
    let trimmed = raw.trim();
    for fmt in ["%Y-%m-%dT%H:%M:%S", "%Y-%m-%dT%H:%M", "%Y-%m-%d %H:%M:%S", "%Y-%m-%d %H:%M"] {
        if let Ok(dt) = NaiveDateTime::parse_from_str(trimmed, fmt) {
            return Some(dt);
        }
    }
    // Full ISO-8601 strings with timezone: convert to local time.
    if let Ok(dt) = chrono::DateTime::parse_from_rfc3339(trimmed) {
        return Some(dt.with_timezone(&Local).naive_local());
    }
    None
}

fn parse_time(raw: &str) -> Option<(u32, u32)> {
    let mut parts = raw.trim().split(':');
    let h: u32 = parts.next()?.trim().parse().ok()?;
    let m: u32 = parts.next()?.trim().parse().ok()?;
    if h < 24 && m < 60 {
        Some((h, m))
    } else {
        None
    }
}

async fn fire(s: &Schedule, state: &Arc<AppState>) -> Result<String, String> {
    match s.action.as_str() {
        "start_queue" => {
            let rows: Vec<(String, String)> = sqlx::query_as(
                "SELECT id, status FROM downloads WHERE status IN ('paused','stopped','failed')",
            )
            .fetch_all(&state.db)
            .await
            .map_err(|e| e.to_string())?;
            let mut n = 0;
            for (id, _) in rows {
                if state.http.resume(&id).await.is_ok() {
                    n += 1;
                }
            }
            let torrents = state.torrents.list_views().await.unwrap_or_default();
            for t in torrents {
                if t.torrent.paused && t.torrent.status != "metadata" {
                    if state.torrents.resume(&t.torrent.id).await.is_ok() {
                        n += 1;
                    }
                }
            }
            Ok(format!("resumed {n} task(s)"))
        }
        "pause_all" => {
            let rows: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM downloads WHERE status IN ('queued','downloading')",
            )
            .fetch_all(&state.db)
            .await
            .map_err(|e| e.to_string())?;
            let mut n = 0;
            for id in rows {
                if state.http.pause(&id).await.is_ok() {
                    n += 1;
                }
            }
            let torrents = state.torrents.list_views().await.unwrap_or_default();
            for t in torrents {
                if !t.torrent.paused
                    && matches!(t.torrent.status.as_str(), "downloading" | "seeding" | "checking")
                {
                    if state.torrents.pause(&t.torrent.id).await.is_ok() {
                        n += 1;
                    }
                }
            }
            Ok(format!("paused {n} task(s)"))
        }
        "retry_failed" => {
            let rows: Vec<String> =
                sqlx::query_scalar("SELECT id FROM downloads WHERE status = 'failed'")
                    .fetch_all(&state.db)
                    .await
                    .map_err(|e| e.to_string())?;
            let mut n = 0;
            for id in rows {
                if state.http.resume(&id).await.is_ok() {
                    n += 1;
                }
            }
            Ok(format!("retried {n} failed download(s)"))
        }
        "add_download" => {
            let url = s.url.clone().filter(|u| !u.trim().is_empty()).ok_or("schedule has no URL")?;
            let req = AddDownloadRequest {
                url,
                dest_dir: s.dest_dir.clone(),
                source: Some("scheduler".into()),
                ..Default::default()
            };
            let d = state.http.add_download(req).await.map_err(|e| e.to_string())?;
            Ok(format!("queued {}", d.filename))
        }
        "set_bandwidth" => {
            let mut settings = state.settings.read().clone();
            settings.global_down_limit_kbps = s.down_kbps.unwrap_or(0).max(0) as u64;
            settings.global_up_limit_kbps = s.up_kbps.unwrap_or(0).max(0) as u64;
            settings.normalize();
            crate::apply::apply_settings(state, &settings).await.map_err(|e| e.to_string())?;
            Ok(format!(
                "limits set to {} KB/s down / {} KB/s up",
                settings.global_down_limit_kbps, settings.global_up_limit_kbps
            ))
        }
        "shutdown" => {
            let msg = crate::system::system_shutdown(60).map_err(|e| e.to_string())?;
            Ok(msg)
        }
        other => Err(format!("Unknown schedule action '{other}'")),
    }
}
