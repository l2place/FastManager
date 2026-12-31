# Changelog

All notable changes to FastManager are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and this project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Interface redesign
- New true-black workbench interface with a blurple accent (`#5865F2`), JetBrains Mono throughout, 4px maximum corner radius, and the pixel twin-chevron FastManager logo across the app, installer, tray and icons.
- Window locked to 816 × 528 (non-resizable, non-maximizable) with a custom title bar: minimize, Run in background and close.
- Docs screenshots and README refreshed to match the new interface.

### System tray & close behaviour
- System tray icon with left-click show/hide and a context menu: Show FastManager, Run in background, Quit FastManager. Transfers and seeding keep running while hidden.
- Closing FastManager opens a prompt to **Run in background** or **Quit FastManager**, with a **Remember my choice** toggle.
- New setting **Settings → General → Window → When closing FastManager**: Ask every time / Run in background / Quit FastManager.
- Top-bar page title no longer truncates at the fixed window width.

### Torrent & magnet handling
- Opening a `.torrent`, saved `.magnet` file or `magnet:` link no longer starts downloading silently. FastManager opens **Add download → Torrent / Magnet** prefilled and waits for **Add torrent** confirmation; cold-start requests are queued in Rust and single-instance requests focus the running window.
- Windows installer now registers `Applications\fastmanager.exe\SupportedTypes` for `.torrent` and `.magnet` instead of forcing `OpenWithProgids`, so the first open shows the Windows **How do you want to open this file?** chooser listing FastManager. Legacy `OpenWithProgids` values are removed on upgrade/uninstall.

## [1.0.0] — 2026-12-22

First public open-source release (MIT).

### Download engines
- Segmented HTTP/HTTPS downloads with Range probing, resume, retries, redirects, SHA-256 verification and per-download + global speed limits.
- FTP engine with resume (REST), passive mode and retries.
- BitTorrent engine (librqbit): magnets, `.torrent` files and URLs, DHT, PEX, HTTP/UDP trackers, selective file download, piece verification and seeding limits.
- Torrents with existing files on disk are re-checked and resumed on re-add instead of failing with `allow_overwrite = false`; failed torrents offer a Retry button.
- Website link extractor: finds PDFs, archives, media, documents and installers, removes duplicates and probes sizes.
- Priority queue (High / Normal / Low) with parallel or one-at-a-time mode and max-active limit.

### Interface
- Simplified desktop interface: Home, Downloads, Torrents, Website, Settings.
- Inline priority button on every download card; seeders, peers and ratio on every torrent card.
- Torrent inspector with Peers & seeders table (IP, client, connection, direction), opt-in IP geolocation (ip-api.com) and Google Maps pin buttons.
- Three-tab Add download modal (Link / Torrent / Website) with options folded under “Priority & options”.
- Settings in three tabs: General, Download & Seed, Advanced (browser bridge, proxy, appearance, maintenance).
- Frameless window, notifications centre, toasts, confirm dialogs and guarded auto-shutdown prompt.

### Browser integration
- Chrome / Edge / Brave (Manifest V3) and Firefox (MV3) extensions: download interception, magnet link interception, context menus, popup, options page.
- Optional stdio native messaging host with Windows and Unix installers.
- Local token-authenticated bridge API on `127.0.0.1:17777`.

### Persistence & security
- SQLite (WAL) database with migrations: downloads, torrents, files, history, settings, categories, schedules, network stats, browser events.
- Filename sanitisation, path-traversal protection for archive extraction, overwrite policies, DPAPI-protected proxy password on Windows.

### Project
- MIT license, README, contributing guide, code of conduct, security policy, issue templates.
- GitHub Actions: CI checks and cross-platform Release workflow that builds Windows, Linux and macOS installers into a draft GitHub Release.
- Bootstrap scripts for developers (`scripts/setup.ps1`, `scripts/setup.sh`).
- Installer metadata: publisher, homepage, MIT license shown during setup.

[1.0.0]: https://github.com/l2place/FastManager/releases/tag/v1.0.0
