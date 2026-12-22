-- FastManager schema v1

CREATE TABLE IF NOT EXISTS downloads (
    id              TEXT PRIMARY KEY,
    url             TEXT NOT NULL,
    final_url       TEXT,
    filename        TEXT NOT NULL,
    dest_dir        TEXT NOT NULL,
    file_path       TEXT NOT NULL,
    temp_path       TEXT NOT NULL,
    kind            TEXT NOT NULL DEFAULT 'http',
    status          TEXT NOT NULL DEFAULT 'queued',
    total_size      INTEGER,
    downloaded      INTEGER NOT NULL DEFAULT 0,
    speed           INTEGER NOT NULL DEFAULT 0,
    priority        INTEGER NOT NULL DEFAULT 1,
    category        TEXT NOT NULL DEFAULT 'other',
    mime            TEXT,
    resumable       INTEGER NOT NULL DEFAULT 0,
    connections     INTEGER NOT NULL DEFAULT 1,
    segments_json   TEXT,
    etag            TEXT,
    last_modified   TEXT,
    checksum        TEXT,
    sha256          TEXT,
    error           TEXT,
    retries         INTEGER NOT NULL DEFAULT 0,
    max_retries     INTEGER NOT NULL DEFAULT 4,
    retry_interval  INTEGER NOT NULL DEFAULT 3,
    speed_limit     INTEGER,
    created_at      TEXT NOT NULL,
    started_at      TEXT,
    completed_at    TEXT,
    updated_at      TEXT NOT NULL,
    referer         TEXT,
    source          TEXT NOT NULL DEFAULT 'app'
);

CREATE INDEX IF NOT EXISTS idx_downloads_status ON downloads(status);
CREATE INDEX IF NOT EXISTS idx_downloads_created ON downloads(created_at);
CREATE INDEX IF NOT EXISTS idx_downloads_url ON downloads(url);

CREATE TABLE IF NOT EXISTS torrents (
    id                TEXT PRIMARY KEY,
    name              TEXT NOT NULL,
    info_hash         TEXT NOT NULL DEFAULT '',
    magnet            TEXT,
    torrent_file_path TEXT,
    dest_dir          TEXT NOT NULL,
    status            TEXT NOT NULL DEFAULT 'metadata',
    paused            INTEGER NOT NULL DEFAULT 0,
    total_size        INTEGER NOT NULL DEFAULT 0,
    downloaded        INTEGER NOT NULL DEFAULT 0,
    uploaded          INTEGER NOT NULL DEFAULT 0,
    progress          REAL NOT NULL DEFAULT 0,
    ratio             REAL NOT NULL DEFAULT 0,
    files_json        TEXT,
    only_files        TEXT,
    trackers_json     TEXT,
    added_at          TEXT NOT NULL,
    completed_at      TEXT,
    seeding_since     TEXT,
    error             TEXT,
    source            TEXT NOT NULL DEFAULT 'app'
);

CREATE INDEX IF NOT EXISTS idx_torrents_status ON torrents(status);

CREATE TABLE IF NOT EXISTS download_files (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    torrent_id  TEXT NOT NULL,
    file_index  INTEGER NOT NULL,
    path        TEXT NOT NULL,
    size        INTEGER NOT NULL,
    selected    INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_download_files_torrent ON download_files(torrent_id);

CREATE TABLE IF NOT EXISTS download_history (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    download_id TEXT,
    torrent_id  TEXT,
    event       TEXT NOT NULL,
    detail      TEXT,
    created_at  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_history_download ON download_history(download_id);
CREATE INDEX IF NOT EXISTS idx_history_torrent ON download_history(torrent_id);
CREATE INDEX IF NOT EXISTS idx_history_created ON download_history(created_at);

CREATE TABLE IF NOT EXISTS application_settings (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS download_categories (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    extensions  TEXT NOT NULL DEFAULT '',
    folder      TEXT NOT NULL,
    icon        TEXT NOT NULL DEFAULT 'file',
    is_builtin  INTEGER NOT NULL DEFAULT 0,
    sort_order  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS schedules (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    enabled      INTEGER NOT NULL DEFAULT 1,
    action       TEXT NOT NULL,
    run_at       TEXT,
    time_of_day  TEXT,
    days         TEXT,
    download_id  TEXT,
    url          TEXT,
    dest_dir     TEXT,
    down_kbps    INTEGER,
    up_kbps      INTEGER,
    last_run     TEXT,
    created_at   TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS network_statistics (
    id                  INTEGER PRIMARY KEY AUTOINCREMENT,
    ts                  TEXT NOT NULL,
    down_speed          INTEGER NOT NULL,
    up_speed            INTEGER NOT NULL,
    total_downloaded    INTEGER NOT NULL DEFAULT 0,
    total_uploaded      INTEGER NOT NULL DEFAULT 0,
    active_connections  INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_netstats_ts ON network_statistics(ts);

CREATE TABLE IF NOT EXISTS browser_events (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    ts      TEXT NOT NULL,
    source  TEXT NOT NULL,
    action  TEXT NOT NULL,
    url     TEXT,
    status  TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_browser_events_ts ON browser_events(ts);
