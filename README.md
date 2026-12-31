<p align="center">
  <img src="public/icons/icon-192.png" width="88" height="88" alt="FastManager logo">
</p>

# FastManager

[![Latest release](https://img.shields.io/github/v/release/l2place/FastManager?style=flat-square&color=5865F2&label=release)](https://github.com/l2place/FastManager/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-5865F2?style=flat-square)](LICENSE)
[![CI](https://img.shields.io/github/actions/workflow/status/l2place/FastManager/ci.yml?branch=main&style=flat-square&label=CI)](https://github.com/l2place/FastManager/actions/workflows/ci.yml)
[![Platforms](https://img.shields.io/badge/platforms-Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-18181B?style=flat-square)](#download--install)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-5865F2?style=flat-square)](CONTRIBUTING.md)

FastManager is a free, open-source desktop download manager for Windows, macOS and Linux, built with **Rust (Tauri 2)** and **React + TypeScript**. It combines segmented HTTP/HTTPS downloads, FTP, BitTorrent (magnet links, `.torrent` files, DHT, PEX, HTTP/UDP trackers, seeding), website link extraction and browser integration in a single desktop application.

**Repository:** <https://github.com/l2place/FastManager> Â· **Maintainer:** [@l2place](https://github.com/l2place) Â· **License:** [MIT](LICENSE)

---

## Download & install

Grab the installer for your platform from **[GitHub Releases](https://github.com/l2place/FastManager/releases/latest)**.

| Platform | File | Notes |
|---|---|---|
| Windows 10/11 (x64) | `FastManager_1.0.0_x64-setup.exe` | NSIS setup with Welcome, MIT licence, Choose Install Location (default `C:\Program Files\FastManager`), Start Menu + optional desktop shortcut and uninstaller |
| Windows 10/11 (x64) | `FastManager_1.0.0_x64_en-US.msi` | MSI package for managed installs |
| Linux (x64) | `.deb`, `.rpm`, `.AppImage` | Built from the same source on Ubuntu 22.04 |
| macOS (11+) | `.dmg` | Apple Silicon (`aarch64`) and Intel (`x86_64`) builds |

1. Download the file for your platform.
2. Run the installer and accept the MIT licence page.
3. Start **FastManager**, press **Add Download**, paste a link or switch to **Torrent / Magnet**.
4. Optional: enable browser takeover in **Settings â†’ Advanced** and install the extension from [`browser-extension/`](browser-extension/README.md).

> Builds are currently unsigned: Windows SmartScreen / macOS Gatekeeper may ask you to confirm the first launch (*More info â†’ Run anyway* / right-click â†’ Open). Checksums are listed in each release.

Release setup files are prepared by the maintainer under `release/` after running `npm run tauri build` â€” see [`docs/RELEASE.md`](docs/RELEASE.md) for the publish checklist.

The first time you open a `.torrent` file, Windows shows **How do you want to open this file?** with the FastManager logo. Pick **FastManager**, tick **Always use this app to open .torrent files** and press **OK**. Saved `.magnet` files, `magnet:` links and generic **Open with** also offer FastManager.

![Home](docs/screenshots/workbench/home.png)

---

## Feature overview

### Direct downloads (HTTP / HTTPS / FTP)
- Resumable, **segmented downloads** using HTTP `Range` requests â€” up to 32 parallel connections per file.
- Probes every URL first (`GET Range: bytes=0-0`) to discover size, filename (`Content-Disposition`, RFC 5987), MIME type, ETag / Last-Modified and whether the server really supports ranges. Servers that ignore `Range` (HTTP 200) automatically fall back to a single stream and never pretend to resume.
- Pause, resume, stop, restart from scratch, delete (with or without file), rename, change destination, change priority, per-download speed limits that apply live to running transfers.
- Automatic retries per segment with configurable count/interval, redirect following (10 hops), `If-Range` validation on resume.
- **Integrity verification**: optional SHA-256 check against an expected checksum, and an automatic SHA-256 of every completed file.
- FTP engine (`suppaftp`, tokio): passive mode, binary transfers, `SIZE`, `REST`-based resume, retries, throttling, same pause/resume/restart controls as HTTP.
- Download queue with parallel or sequential mode, max-active limit and High/Normal/Low priority ordering.
- Download history and per-item logs stored in SQLite.

### Torrent engine (`librqbit`)
- Magnet link metadata retrieval, `.torrent` files and remote `.torrent` URLs.
- DHT, PEX, HTTP trackers, UDP trackers, IPv4/IPv6, incoming peer listener.
- Multiple simultaneous torrents, selective file download, file prioritisation toggles, piece re-verification.
- Pause / resume / remove (optionally deleting files), automatic recovery after restart (magnet or saved `.torrent` bytes re-added with previous selection and pause state).
- Live stats: name, info hash, total/downloaded/uploaded size, progress, download/upload speed, seeders, peers, active connections, tracker status, save location, ETA, ratio.
- **Peer inspector with IP + region lookup + Google Maps pins**: the torrent inspector lists every live peer connection with its IP address, port, client name, connection kind (TCP/uTP) and direction (incoming/outgoing). **Locate IPs & regions** resolves public peer IPs through ip-api.com's batch endpoint and shows country code, country, region, city, ISP and approximate latitude/longitude (cached per IP; private/LAN addresses are labelled "Local network" and never sent). Each located peer gets a **Map** button that opens a Google Maps pin at its coordinates in the system browser (`open_external_url` accepts http/https only). Results are also carried in every snapshot as `connectedPeers`.
- Seeding policy: seed after completion on/off, stop at ratio, stop after N minutes; torrent and global upload/download limits applied to the live session.
- Changing port, DHT, tracker, IP-version or peer-limit settings rebuilds the session and re-adds every torrent.
- **Existing files & retry**: torrents are added with overwrite allowed inside their own folder, so re-adding a torrent whose files are already on disk verifies the pieces and resumes instead of failing with `allow_overwrite = false`. Torrents that fail to add show an error with a **Retry** button that re-adds them from the saved `.torrent` file or magnet link and re-checks disk data.
- **External opens wait for confirmation**: opening a `.torrent`, saved `.magnet` file or `magnet:` link from Explorer, a browser or the command line opens **Add download â†’ Torrent / Magnet** prefilled with the file or link. Nothing is queued or downloaded until you press **Add torrent**. On Windows the installer registers FastManager as a chooser entry (`SupportedTypes`) rather than silently forcing it as the default, so the first `.torrent` open shows **How do you want to open this file?**.

### Website link extractor
- Parses HTML (`scraper`) for `<a>`, `<img>`, `<video>`, `<audio>`, `<source>` and `<embed>` targets.
- Resolves relative links, strips fragments, skips `mailto:`/`javascript:`/`data:` and non-file pages, removes duplicates, classifies by type (PDF, archives, documents, images, video, audio, software, other).
- Optional size probing with bounded concurrency (HEAD, falling back to `GET Range: bytes=0-0`).
- Pick files and bulk-queue them with the page URL sent as `Referer`.

### Browser integration
- Chrome / Edge / Brave (Manifest V3) and Firefox (MV3 event page) extensions in `browser-extension/`.
- Local bridge API bound to `127.0.0.1` (default port `17777`) with per-install API token, CORS for extension origins and persistent `browser_events` audit log.
- Download interception (browser keeps the download when FastManager is offline), right-click context menus, magnet link interception in pages, popup with live stats, options page with connection test.
- Optional native messaging host (`browser-extension/native-host/`) with Windows and Unix installers.

### Scheduler & automation
- **Auto-shutdown when all downloads finish** (in Settings â†’ General): arm the toggle; when the queue drains a confirmation modal with a 60-second countdown appears; confirming calls the OS shutdown command with a 60-second cancel window (`shutdown /a` on Windows, `shutdown -c` on Linux).
- Queue controls in Settings â†’ Download & Seed: parallel / one at a time, max active downloads, connections per download, default priority.
- The Rust scheduler engine and its Tauri commands remain in the backend (one-time or daily/weekly start/pause/retry/bandwidth/shutdown actions persisted in SQLite) for automation and future UI; the dedicated Scheduler and Bandwidth Monitor pages were removed from the desktop UI to keep the app simple â€” speed limits and diagnostics are in Settings.

### Network management
- Global download/upload limits (token bucket governor for direct downloads, librqbit rate limiters for torrents).
- Per-download limits, HTTP/SOCKS5 proxy (with credentials), IPv4/IPv6/auto resolver selection, connect timeout, retry policy.
- Live download/upload speed, active connections and totals shown on Home and in the top bar; samples persist in `network_statistics`.
- Diagnostics API (DNS timing, TCP reachability, proxy reachability, local addresses, public IP through the configured client) and history commands remain in the backend; the simplified UI uses Settings â†’ Download & Seed for limits.

### File management
- Configurable download and torrent directories, category-based auto-organisation (Videos, Music, Documents, Archives, Software, Images, custom), duplicate URL detection, overwrite policy (`rename` / `skip` / `overwrite`) re-checked at completion so nothing is silently replaced.
- Safe archive extraction (`.zip`, `.tar`, `.tar.gz`, `.tgz`) with zip-slip protection, per-entry validation, 32 GiB / 50k entry limits; optional auto-extract.
- Disk space check before starting when the size is known.
- Temporary `.part` files beside the destination (or a custom temp dir), cleaned automatically and by maintenance.

### Desktop interface
- True-black workbench interface with a blurple accent (`#5865F2`), JetBrains Mono throughout, 4px maximum corner radius, thin borders and a frameless custom title bar.
- Window locked to **816 Ã— 528** (non-resizable, non-maximizable) with three title-bar controls: minimize, **Run in background** and close.
- **System tray**: the app icon stays in the tray while hidden; left-click toggles the window and right-click offers **Show FastManager**, **Run in background** and **Quit FastManager**.
- **Close prompt**: closing FastManager asks whether to **Run in background** (downloads and seeding keep going) or **Quit FastManager**, with a **Remember my choice** toggle. The saved behaviour is editable in **Settings â†’ General â†’ Window â†’ When closing FastManager** (Ask every time / Run in background / Quit FastManager).
- **Five-item sidebar**: Home, Downloads, Torrents, Website, Settings. No deep menu tree, no category submenus, no separate pages for every status.
- **Home**: greeting, four plain summary cards (Active downloads, Download speed, Seeding, Completed), then the active downloads, torrents and recently completed lists.
- **Downloads**: one list with filter chips (All / Downloading / Completed / Paused / Failed), sort, search, multi-select bulk actions, and an **inline priority button** (High / Normal / Low) on every card next to pause/resume. Rename, folder, speed limit, verify, restart and delete live in the card's â‹® menu.
- **Torrents**: quick-add bar (magnet input + `.torrent` file button), filter chips, and cards showing **seeders**, peers, ratio, speed, progress and a one-click pause / stop-seeding button.
- **Torrent inspector**: status block, essential info, **Peers & seeders** table with IP address, client, connection/direction, approximate region and a **Map** pin for Google Maps, file selection, trackers, and remove / remove + delete files actions.
- **Website**: paste a URL â†’ Find files â†’ tick what you want â†’ Download. Destination folder is optional and tucked behind one line.
- **Settings**: three tabs â€” General (folders, auto-sort, overwrite rule, notifications, startup, auto-shutdown, close behaviour), Download & Seed (queue, connections, speed limits, seeding ratio/time, advanced torrent options), Advanced (browser bridge, proxy, appearance, maintenance).
- **Add download** modal: Link / Torrent / Magnet / Website tabs. Priority, connections, speed limit, file name and checksum are folded under â€œPriority & optionsâ€. External `.torrent` and magnet opens prefill the Torrent / Magnet tab.
- Notifications centre, toasts, confirm dialogs, download details + logs, and shutdown prompt stay available.
- Respects `prefers-reduced-motion`; animations, accent colour and compact density are configurable in Settings â†’ Advanced.

---

## Screenshots

| | |
|---|---|
| ![Home dashboard with active downloads and live speed](docs/screenshots/workbench/home.png) | ![Downloads list with filters and inline priority controls](docs/screenshots/workbench/downloads.png) |
| ![Downloads priority menu](docs/screenshots/workbench/priority-menu.png) | ![Torrents quick add and seeding cards](docs/screenshots/workbench/torrents.png) |
| ![Torrent inspector with peers, regions and map links](docs/screenshots/workbench/torrent-detail.png) | ![Download detail with logs, progress and actions](docs/screenshots/workbench/download-detail.png) |
| ![Website link extractor results](docs/screenshots/workbench/website.png) | ![Add download modal](docs/screenshots/workbench/add-link.png) |
| ![Settings â€“ General](docs/screenshots/workbench/settings-general.png) | ![Settings â€“ Download & Seed](docs/screenshots/workbench/settings-downloads.png) |
| ![Settings â€“ Advanced](docs/screenshots/workbench/settings-advanced.png) | |

---

## Tech stack

| Layer | Technology |
|---|---|
| Desktop shell | Tauri 2 (`tauri` with `tray-icon`, `tauri-plugin-dialog`, `tauri-plugin-opener`, `tauri-plugin-single-instance`) |
| Backend | Rust 2021, Tokio, Reqwest 0.12, librqbit 9.1, suppaftp 13, Axum 0.8 + tower-http, scraper, SQLx 0.8 (SQLite), SHA-2, zip/flate2/tar, fs2 |
| Database | SQLite (WAL) with migrations in `src-tauri/migrations` |
| Frontend | React 18, TypeScript 5, Vite 6, Tailwind CSS 3, Lucide icons, Zustand |
| Extensions | WebExtensions MV3 (Chrome/Edge/Brave service worker, Firefox event page), Python native messaging host |

---

## Project structure

```text
FastManager/
â”œâ”€â”€ src-tauri/
â”‚   â”œâ”€â”€ src/
â”‚   â”‚   â”œâ”€â”€ main.rs              # binary entry (calls fastmanager_lib::run)
â”‚   â”‚   â”œâ”€â”€ lib.rs               # app bootstrap, plugin wiring, command registry
â”‚   â”‚   â”œâ”€â”€ apply.rs             # applies settings diffs to running engines
â”‚   â”‚   â”œâ”€â”€ browser.rs           # local HTTP bridge (Axum) for extensions
â”‚   â”‚   â”œâ”€â”€ database.rs          # pool, migrations, categories, history, logging
â”‚   â”‚   â”œâ”€â”€ error.rs             # AppError serialized to the frontend
â”‚   â”‚   â”œâ”€â”€ events.rs            # Notifier abstraction, snapshot builder, 1s ticker
â”‚   â”‚   â”œâ”€â”€ filesystem.rs        # paths, overwrite policy, archive extraction, sha256
â”‚   â”‚   â”œâ”€â”€ incoming.rs          # CLI args, single-instance forwarding, pending external torrent opens
â”‚   â”‚   â”œâ”€â”€ models.rs            # DTOs shared with the frontend (camelCase)
â”‚   â”‚   â”œâ”€â”€ network.rs           # rate governor, HTTP client builder, monitor
â”‚   â”‚   â”œâ”€â”€ scheduler.rs         # persisted schedules + actions
â”‚   â”‚   â”œâ”€â”€ security.rs          # URL/filename/path validation, DPAPI secrets
â”‚   â”‚   â”œâ”€â”€ settings.rs          # Settings struct, defaults, normalization, persistence
â”‚   â”‚   â”œâ”€â”€ state.rs             # AppState
â”‚   â”‚   â”œâ”€â”€ system.rs            # shutdown + autostart per platform
â”‚   â”‚   â”œâ”€â”€ commands/            # Tauri commands (downloads, torrents, settingsâ€¦)
â”‚   â”‚   â””â”€â”€ engines/
â”‚   â”‚       â”œâ”€â”€ http.rs          # segmented HTTP engine + queue + task runtime
â”‚   â”‚       â”œâ”€â”€ ftp.rs           # FTP engine (REST resume)
â”‚   â”‚       â”œâ”€â”€ torrent.rs       # BitTorrent session manager
â”‚   â”‚       â””â”€â”€ website.rs       # HTML link extraction + size probing
â”‚   â”œâ”€â”€ migrations/0001_init.sql
â”‚   â”œâ”€â”€ nsis/hooks.nsh           # installer hooks: file associations, App Paths, shell notifications
â”‚   â”œâ”€â”€ capabilities/default.json
â”‚   â”œâ”€â”€ tests/engines.rs         # end-to-end engine tests (HTTP/FTP/torrent/website)
â”‚   â”œâ”€â”€ Cargo.toml
â”‚   â””â”€â”€ tauri.conf.json
â”œâ”€â”€ src/
â”‚   â”œâ”€â”€ components/              # Sidebar, Topbar, WindowControls, ClosePrompt, cards, modals, background
â”‚   â”œâ”€â”€ pages/                   # Home, Downloads, Torrents, WebsiteDownloader, Settings
â”‚   â”œâ”€â”€ layouts/                 # (layout pieces live in components/Sidebar + Topbar)
â”‚   â”œâ”€â”€ hooks/                   # (store selectors / appearance hook in App.tsx)
â”‚   â”œâ”€â”€ services/                # api.ts (typed Tauri invoke wrapper), mock.ts (browser preview)
â”‚   â”œâ”€â”€ stores/                  # zustand store (snapshot, settings, notifications, navigation)
â”‚   â”œâ”€â”€ types/                   # TypeScript mirrors of Rust DTOs
â”‚   â”œâ”€â”€ styles/                  # (design tokens live in src/index.css + tailwind.config.js)
â”‚   â”œâ”€â”€ lib/                     # format helpers, accent palette
â”‚   â”œâ”€â”€ App.tsx
â”‚   â”œâ”€â”€ main.tsx
â”‚   â””â”€â”€ index.css                # Design system and theme styles
â”œâ”€â”€ browser-extension/
â”‚   â”œâ”€â”€ chrome/                  # MV3 extension (Chrome, Edge, Brave, Chromium)
â”‚   â”œâ”€â”€ firefox/                 # MV3 extension (Firefox event page)
â”‚   â”œâ”€â”€ native-host/             # stdio native messaging host + installers
â”‚   â””â”€â”€ README.md                # bridge API + install instructions
â”œâ”€â”€ public/icons/                # logo.svg, generated PNG icons
â”œâ”€â”€ .github/
â”‚   â”œâ”€â”€ workflows/ci.yml         # type-check, build and engine tests on push / PR
â”‚   â”œâ”€â”€ workflows/release.yml    # builds Windows/Linux/macOS installers and publishes the release on tag v*
â”‚   â”œâ”€â”€ ISSUE_TEMPLATE/          # bug report + feature request forms
â”‚   â””â”€â”€ PULL_REQUEST_TEMPLATE.md
â”œâ”€â”€ docs/
â”‚   â”œâ”€â”€ screenshots/workbench/    # UI reference captures (816x528)
â”‚   â””â”€â”€ RELEASE.md               # how to publish a release with setup files
â”œâ”€â”€ scripts/
â”‚   â”œâ”€â”€ setup.ps1 / setup.sh     # one-command developer setup (+ -Build for installers)
â”‚   â”œâ”€â”€ gen_icons.py             # generates the entire icon set from the brand mark
â”‚   â””â”€â”€ ui_smoke.py              # optional Playwright UI smoke test against mock mode
â”œâ”€â”€ package.json
â”œâ”€â”€ tailwind.config.js
â”œâ”€â”€ vite.config.ts
â”œâ”€â”€ CHANGELOG.md
â”œâ”€â”€ CODE_OF_CONDUCT.md
â”œâ”€â”€ CONTRIBUTING.md
â”œâ”€â”€ SECURITY.md
â”œâ”€â”€ LICENSE                      # MIT
â””â”€â”€ README.md
```

---

## Getting started (from source)

### Prerequisites

- **Rust** stable 1.77+ (`rustup`, MSVC toolchain on Windows)
- **Node.js** 18+ and npm (22 recommended)
- Platform prerequisites for Tauri 2: WebView2 + Visual Studio C++ Build Tools (Windows), `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev patchelf libssl-dev libxdo-dev` (Linux), Xcode command line tools (macOS).
- **Python 3** (only for regenerating icons and the optional native messaging host)

### One-command setup

```powershell
# Windows PowerShell â€” add -Build to also create the installers
powershell -ExecutionPolicy Bypass -File scripts/setup.ps1
```

```sh
# Linux / macOS â€” add --build to also create the installers
sh scripts/setup.sh
```

The script checks Node and Rust, installs npm dependencies, type-checks/builds the frontend and prints the next commands.

### Install & run (development)

```bash
git clone https://github.com/l2place/FastManager.git
cd FastManager
npm ci
npm run tauri dev
```

This starts Vite on `http://localhost:1420` and the Tauri window with the real Rust backend.

### Production build (installers)

```bash
npm run tauri build
```

Artifacts (from `src-tauri/target/release/bundle/`):

| Platform | Output |
|---|---|
| Windows | NSIS installer `nsis/FastManager_1.0.0_x64-setup.exe` (licence page + `l2place` publisher) and MSI `msi/FastManager_1.0.0_x64_en-US.msi` |
| Linux | `.deb`, `.rpm` and `.AppImage` (built on Linux with the Tauri prerequisites installed) |
| macOS | `.dmg` and `.app` (built on macOS; Apple Silicon / Intel or universal) |

Tauri bundles are produced natively per operating system. To publish a release with setup files attached, push a tag (`v1.0.0`) or run the **Release** workflow from the Actions tab: `.github/workflows/release.yml` builds every platform, uploads the installers to the release page and publishes it. Manual steps are in [`docs/RELEASE.md`](docs/RELEASE.md).

### Frontend-only type-check / build

```bash
npm run build          # tsc --noEmit && vite build
```

### Preview the UI without the desktop shell

```bash
# Windows PowerShell
$env:VITE_MOCK="1"; npm run dev
# bash
VITE_MOCK=1 npm run dev
```

With `VITE_MOCK=1` the React UI runs against an in-memory mock backend (`src/services/mock.ts`) so the interface can be reviewed in a plain browser. The desktop build never enables this path â€” the mock is only imported when `VITE_MOCK=1` and not running inside Tauri. `scripts/ui_smoke.py` drives every page against it (optional).

### Tests

```bash
cargo test --manifest-path src-tauri/Cargo.toml --lib                  # validation, settings and incoming-argument unit tests (12)
cargo test --manifest-path src-tauri/Cargo.toml --test engines -- --test-threads=1   # engine tests (9)
```

`tests/engines.rs` spins up local servers and a local seeder and exercises the real engines:
segmented HTTP with checksum verification, pause/resume via `Range`, non-resumable fallback, checksum mismatch, HTTP error handling, website extraction + probing, FTP transfer with `REST` resume, and BitTorrent download + seeding from a local peer (including re-adding when files already exist on disk). CI runs the frontend build and both test suites on every push and pull request.

---

## Configuration & data locations

| Item | Location |
|---|---|
| App data dir | Windows `%APPDATA%\com.fastmanager.desktop\`, macOS `~/Library/Application Support/com.fastmanager.desktop/`, Linux `~/.local/share/com.fastmanager.desktop/` |
| SQLite database | `<app data>/fastmanager.db` (WAL mode, `0001_init.sql` migration) |
| Saved torrent metadata | `<app data>/torrents/<torrent-id>.torrent` |
| Default downloads | `~/Downloads/FastManager` (category subfolders when auto-organize is on) |
| Temporary part files | `<destination>/.fm-<task-id>.part` or the configured temp directory |
| Proxy password | Encrypted with Windows DPAPI (`CryptProtectData`) and stored separately from the settings JSON |

### Database tables

`downloads`, `torrents`, `download_files`, `download_history`, `application_settings`, `download_categories`, `schedules`, `network_statistics`, `browser_events`.

---

## Security model

- **URL validation** â€” only `http`, `https`, `ftp` for direct downloads and `magnet:?xt=urn:btih:`/`btmh:` for torrents; length limits; no `file:`/`javascript:`/`data:` URLs.
- **Filename sanitisation** â€” strips separators, control characters and Windows-forbidden characters, guards reserved device names (`CON`, `PRN`, `NUL`, `COM1`â€¦), clamps length while keeping the extension.
- **Path traversal protection** â€” archive entries are validated component-by-component and extracted inside a dedicated folder; absolute paths and `..` are rejected before any write.
- **Safe overwrite** â€” existing files are never overwritten unless the configured policy says so, and the check runs again at completion time (rename appends ` (n)`).
- **Archive limits** â€” max 50,000 entries and 32 GiB extracted per archive; unsupported formats fail closed.
- **Resource limits** â€” segment count bounded by size and 32 connections; retry counts clamped; frame/body caps on page extraction (8 MiB) and `.torrent` downloads (32 MiB).
- **Local-only browser bridge** â€” binds `127.0.0.1`, token-authenticated (constant-time compare), failures logged; token can be rotated; FastManager never accepts remote inbound connections on this API.
- **Credential protection** â€” proxy password protected with DPAPI on Windows; settings JSON excludes it.
- **Explicit actions** â€” downloads only start when you add them; shutdown always requires confirmation (or an explicit schedule) and keeps the OS cancel window.
- No DRM circumvention, paywall/CAPTCHA bypass, credential theft or access-control bypass exists in this project. Website extraction only reads public HTML and follows normal redirects with a standard user agent.
- **Peer geolocation is opt-in** â€” peer IP addresses are only sent to `ip-api.com` when you press *Locate IPs & regions* in the torrent inspector; private/reserved addresses never leave the machine. The lookup goes through the configured proxy client when one is enabled.
- **Torrent re-add / existing files** â€” torrents are added with file overwrite allowed inside the torrent's own output folder so a torrent re-added after removal (or a leftover partial file) is verified piece by piece and resumed instead of failing with `allow_overwrite = false`. Select "Remove + delete files" to clear the files instead.

---

## Browser bridge API (summary)

Base URL `http://127.0.0.1:17777` (configurable). Token via `X-FM-Token` header, `Authorization: Bearer`, or `?token=`.

| Method & path | Purpose |
|---|---|
| `GET /` | Self-describing endpoint list |
| `GET /ping` | Health check, integration flag, interception extensions |
| `GET /api/status` | Queue counters and live speeds |
| `POST /api/download` | Queue `{ url, filename?, referer?, category?, dest_dir?, source? }` |
| `POST /api/magnet` | Queue `{ magnet, dest_dir?, source? }` |
| `POST /api/extract` | Extract `{ url, probe? }` â†’ link list |

See [`browser-extension/README.md`](browser-extension/README.md) for extension installation and the optional native messaging host.

---

## Keyboard shortcuts

| Shortcut | Action |
|---|---|
| `Ctrl+K` / `/` | Focus global search (Downloads or Torrents) |
| `Enter` | Add the URL / magnet typed in the input |
| `Esc` | Close the open modal |

---

## Notes & limits

- **PEX toggle** â€” peer exchange is built into librqbit and always active; the setting row is informational.
- **HTTP and UDP trackers** â€” librqbit enables/disables tracker communication as one switch; turning both toggles off disables tracker announces while DHT/PEX stay available.
- **Log level** â€” stored in settings and applied on the next launch (`RUST_LOG` overrides at runtime).
- **Torrent session rebuilds** â€” saving session-level torrent options (port, DHT, trackers, IP version, peer limit, default folder) restarts the torrent session and restores all torrents from saved metadata.
- **Shutdown cancel** â€” on Windows `shutdown /a`, on Linux `shutdown -c`; macOS cancel stops the pending helper.
- **Fixed window** â€” FastManager stays at 816 Ã— 528 and cannot be resized or maximized.
- **Run in background** â€” the title-bar button or the close prompt hides FastManager to the system tray; downloads and seeding continue. Launching FastManager again (or opening a `.torrent` / magnet) restores the hidden window.
- **Close behaviour** â€” set to **Ask every time** by default; choose **Run in background** or **Quit FastManager** in Settings â†’ General â†’ Window to skip the prompt.
- **External torrent opens** â€” `.torrent`, `.magnet` and `magnet:` requests only prefill the Add download modal. Nothing is added or downloaded until **Add torrent** is pressed.

---

## Community & contributing

FastManager is open source and contributions are welcome â€” bug reports, UI polish, engine fixes, docs and translations.

- **Contributing guide:** [CONTRIBUTING.md](CONTRIBUTING.md) â€” setup, project layout, checks to run before a PR
- **Code of conduct:** [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) (Contributor Covenant 2.1)
- **Security policy:** [SECURITY.md](SECURITY.md) â€” report vulnerabilities privately through GitHub Security Advisories
- **Release guide:** [docs/RELEASE.md](docs/RELEASE.md) â€” how installers are built and attached to a GitHub Release
- **Changelog:** [CHANGELOG.md](CHANGELOG.md)
- **Bugs & ideas:** [Issues](https://github.com/l2place/FastManager/issues) Â· [Discussions](https://github.com/l2place/FastManager/discussions)

If FastManager saves you time, a star on [GitHub](https://github.com/l2place/FastManager) helps other people find it.

---

## License

FastManager is released under the **MIT License** â€” see [LICENSE](LICENSE).

```text
MIT License Â· Copyright (c) 2026 l2place
```

You may use, copy, modify, merge, publish, distribute, sublicense and sell copies of the software, provided the copyright notice and permission notice are included. The software is provided "as is", without warranty of any kind.

**FastManager** â€” open-source desktop download manager. MIT License.


