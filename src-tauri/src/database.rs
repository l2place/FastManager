use crate::error::{AppError, AppResult};
use crate::filesystem::BUILTIN_CATEGORIES;
use crate::models::{Category, CategoryInput};
use crate::security::sanitize_filename;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::time::Duration;

pub async fn init_db(path: &Path) -> AppResult<SqlitePool> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let opts = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(Duration::from_secs(10))
        .foreign_keys(true);
    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .acquire_timeout(Duration::from_secs(15))
        .connect_with(opts)
        .await?;

    // Best-effort file permission tightening on Unix.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Ok(meta) = std::fs::metadata(path) {
            let mut perms = meta.permissions();
            perms.set_mode(0o600);
            let _ = std::fs::set_permissions(path, perms);
        }
    }

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .map_err(|e| AppError::msg(format!("database migration failed: {e}")))?;

    seed_builtin_categories(&pool).await?;
    Ok(pool)
}

pub async fn seed_builtin_categories(db: &SqlitePool) -> AppResult<()> {
    let mut tx = db.begin().await?;
    for (i, (id, name, folder, icon, exts)) in BUILTIN_CATEGORIES.iter().enumerate() {
        sqlx::query(
            "INSERT INTO download_categories(id, name, extensions, folder, icon, is_builtin, sort_order) \
             VALUES(?, ?, ?, ?, ?, 1, ?) \
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, extensions = excluded.extensions, \
             folder = excluded.folder, icon = excluded.icon, sort_order = excluded.sort_order",
        )
        .bind(id)
        .bind(name)
        .bind(exts.join(","))
        .bind(folder)
        .bind(icon)
        .bind(i as i64)
        .execute(&mut *tx)
        .await?;
    }
    // Drop built-in rows that are no longer part of the definition set.
    let ids: Vec<&str> = BUILTIN_CATEGORIES.iter().map(|c| c.0).collect();
    let placeholders = vec!["?"; ids.len()].join(",");
    let sql = format!(
        "DELETE FROM download_categories WHERE is_builtin = 1 AND id NOT IN ({placeholders})"
    );
    let mut q = sqlx::query(&sql);
    for id in &ids {
        q = q.bind(*id);
    }
    q.execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn log_event(
    db: &SqlitePool,
    download_id: Option<&str>,
    torrent_id: Option<&str>,
    event: &str,
    detail: Option<&str>,
) -> AppResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO download_history(download_id, torrent_id, event, detail, created_at) VALUES(?, ?, ?, ?, ?)",
    )
    .bind(download_id)
    .bind(torrent_id)
    .bind(event)
    .bind(detail)
    .bind(now)
    .execute(db)
    .await?;
    Ok(())
}

/// Keeps the history table bounded so the database does not grow without limit.
pub async fn prune_history(db: &SqlitePool, keep_rows: i64) -> AppResult<u64> {
    let res = sqlx::query(
        "DELETE FROM download_history WHERE id NOT IN \
         (SELECT id FROM download_history ORDER BY id DESC LIMIT ?)",
    )
    .bind(keep_rows.max(100))
    .execute(db)
    .await?;
    Ok(res.rows_affected())
}

pub async fn list_categories(db: &SqlitePool) -> AppResult<Vec<Category>> {
    let rows = sqlx::query(
        "SELECT id, name, extensions, folder, icon, is_builtin, sort_order FROM download_categories \
         ORDER BY sort_order ASC, name ASC",
    )
    .fetch_all(db)
    .await?;
    let counts = sqlx::query("SELECT category, COUNT(*) AS n FROM downloads GROUP BY category")
        .fetch_all(db)
        .await?;
    let mut count_map = std::collections::HashMap::<String, i64>::new();
    for r in counts {
        let cat: String = r.try_get("category")?;
        let n: i64 = r.try_get("n")?;
        count_map.insert(cat, n);
    }
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let id: String = r.try_get("id")?;
        let exts: String = r.try_get("extensions")?;
        let extensions: Vec<String> = if let Some(def) = BUILTIN_CATEGORIES.iter().find(|c| c.0 == id) {
            def.4.iter().map(|s| s.to_string()).collect()
        } else {
            exts.split(',').filter(|s| !s.trim().is_empty()).map(|s| s.trim().to_ascii_lowercase()).collect()
        };
        let count = count_map.get(&id).copied().unwrap_or(0);
        out.push(Category {
            id,
            name: r.try_get("name")?,
            extensions,
            folder: r.try_get("folder")?,
            icon: r.try_get("icon")?,
            is_builtin: r.try_get::<i64, _>("is_builtin")? != 0,
            sort_order: r.try_get("sort_order")?,
            count,
        });
    }
    Ok(out)
}

fn clean_category_id(raw: &str) -> String {
    let mut id: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' })
        .collect();
    while id.contains("--") {
        id = id.replace("--", "-");
    }
    id.trim_matches('-').to_string()
}

pub async fn create_category(db: &SqlitePool, input: CategoryInput) -> AppResult<Category> {
    let name = input.name.trim().to_string();
    if name.is_empty() || name.len() > 40 {
        return Err(AppError::invalid("Category name must be 1–40 characters"));
    }
    let base = clean_category_id(if name.is_ascii() { &name } else { "category" });
    let base = if base.is_empty() { "category".to_string() } else { base };
    let mut id = base.clone();
    for n in 1..1000 {
        let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM download_categories WHERE id = ?")
            .bind(&id)
            .fetch_one(db)
            .await?;
        if exists == 0 {
            break;
        }
        id = format!("{base}-{n}");
    }
    let folder = sanitize_filename(if input.folder.trim().is_empty() { &name } else { &input.folder });
    let icon = input.icon.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "folder".into());
    let exts = clean_extensions(&input.extensions).join(",");
    let sort: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM download_categories")
        .fetch_one(db)
        .await?;
    sqlx::query(
        "INSERT INTO download_categories(id, name, extensions, folder, icon, is_builtin, sort_order) \
         VALUES(?, ?, ?, ?, ?, 0, ?)",
    )
    .bind(&id)
    .bind(&name)
    .bind(&exts)
    .bind(&folder)
    .bind(&icon)
    .bind(sort)
    .execute(db)
    .await?;
    let list = list_categories(db).await?;
    list.into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| AppError::msg("Category was not persisted"))
}

pub async fn update_category(db: &SqlitePool, id: &str, input: CategoryInput) -> AppResult<Category> {
    let row = sqlx::query("SELECT is_builtin FROM download_categories WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;
    let Some(row) = row else {
        return Err(AppError::not_found("Category not found"));
    };
    let is_builtin: i64 = row.try_get("is_builtin")?;
    let name = input.name.trim().to_string();
    if name.is_empty() || name.len() > 40 {
        return Err(AppError::invalid("Category name must be 1–40 characters"));
    }
    let folder = sanitize_filename(if input.folder.trim().is_empty() { &name } else { &input.folder });
    let exts = clean_extensions(&input.extensions).join(",");
    let icon = input.icon.filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "folder".into());
    if is_builtin != 0 {
        // Built-in categories keep their id and extension set but can be renamed.
        sqlx::query("UPDATE download_categories SET name = ? WHERE id = ?")
            .bind(&name)
            .bind(id)
            .execute(db)
            .await?;
    } else {
        sqlx::query("UPDATE download_categories SET name = ?, folder = ?, extensions = ?, icon = ? WHERE id = ?")
            .bind(&name)
            .bind(&folder)
            .bind(&exts)
            .bind(&icon)
            .bind(id)
            .execute(db)
            .await?;
    }
    let list = list_categories(db).await?;
    list.into_iter()
        .find(|c| c.id == id)
        .ok_or_else(|| AppError::msg("Category was not persisted"))
}

pub async fn delete_category(db: &SqlitePool, id: &str) -> AppResult<()> {
    let row = sqlx::query("SELECT is_builtin FROM download_categories WHERE id = ?")
        .bind(id)
        .fetch_optional(db)
        .await?;
    let Some(row) = row else {
        return Err(AppError::not_found("Category not found"));
    };
    if row.try_get::<i64, _>("is_builtin")? != 0 {
        return Err(AppError::invalid("Built-in categories cannot be deleted"));
    }
    sqlx::query("DELETE FROM download_categories WHERE id = ?")
        .bind(id)
        .execute(db)
        .await?;
    Ok(())
}

fn clean_extensions(exts: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for e in exts {
        let clean = e.trim().trim_start_matches('.').to_ascii_lowercase();
        if !clean.is_empty()
            && clean.len() <= 16
            && clean.chars().all(|c| c.is_ascii_alphanumeric())
            && !out.contains(&clean)
        {
            out.push(clean);
        }
        if out.len() >= 64 {
            break;
        }
    }
    out
}

/// Maps an extension to the best matching category id (built-in first, then custom).
pub async fn category_for_extension(db: &SqlitePool, ext: &str) -> String {
    let e = ext.to_ascii_lowercase();
    if e.is_empty() {
        return "other".into();
    }
    if let Ok(rows) = sqlx::query("SELECT id, extensions FROM download_categories WHERE is_builtin = 0")
        .fetch_all(db)
        .await
    {
        for r in rows {
            let id: String = r.try_get("id").unwrap_or_default();
            let exts: String = r.try_get("extensions").unwrap_or_default();
            if exts.split(',').any(|x| x.trim().eq_ignore_ascii_case(&e)) {
                return id;
            }
        }
    }
    crate::filesystem::classify_extension(&e).to_string()
}

/// Returns a folder name for auto-organisation, sanitized for paths.
pub async fn category_folder(db: &SqlitePool, category: &str) -> Option<String> {
    let row = sqlx::query("SELECT folder FROM download_categories WHERE id = ?")
        .bind(category)
        .fetch_optional(db)
        .await
        .ok()
        .flatten()?;
    let folder: String = row.try_get("folder").ok()?;
    if folder.trim().is_empty() {
        None
    } else {
        Some(sanitize_filename(&folder))
    }
}
