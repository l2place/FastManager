# FastManager — Browser integration

Three browser builds are supported from one codebase:

| Browser | Folder | Standard |
|---|---|---|
| Google Chrome | `browser-extension/chrome` | Manifest V3 (service worker) |
| Microsoft Edge | `browser-extension/chrome` | Manifest V3 |
| Brave | `browser-extension/chrome` | Manifest V3 |
| Mozilla Firefox | `browser-extension/firefox` | Manifest V3 event page |

## How it works

The extensions talk to FastManager's **local browser bridge** — an HTTP server bound to `127.0.0.1`
only (default port `17777`), started by the desktop app when **Settings → Browser → Enable browser
integration** is on. Every request (except `GET /ping`) must carry the per-install token in the
`X-FM-Token` header (or `?token=`). Both the URL and token are shown in **Settings → Browser**.

| Endpoint | Body | Purpose |
|---|---|---|
| `GET /ping` | — | Health check, integration flag, supported extensions |
| `GET /api/status` | — | Queue counters and live speeds |
| `POST /api/download` | `{ url, filename?, referer?, category?, dest_dir?, source? }` | Queue a direct http/https/ftp download |
| `POST /api/magnet` | `{ magnet, dest_dir?, source? }` | Add a magnet link to the torrent engine |
| `POST /api/extract` | `{ url, probe? }` | Scan a page for downloadable files |

## Features

- **Download interception** — Chromium uses `chrome.downloads.onDeterminingFilename`; Firefox uses
  `downloads.onCreated` and cancels immediately. The browser download is cancelled only after
  FastManager accepts the task, so an offline app never loses a download.
- **Right-click context menus** — *Download with FastManager* on links, *Open magnet in FastManager*
  on links/selections, *Send URL to FastManager* on selected text.
- **Magnet interception** — `content.js` captures clicks on `magnet:` links in any page and sends
  them to FastManager through the background worker.
- **Popup** — connection status, queue counters, live speeds, interception toggle, quick send for
  file URLs, inline token entry.
- **Options page** — bridge URL, token, interception toggle, notifications, extension list override,
  connection test.

## Install (unpacked / development)

1. Start FastManager and open **Settings → Browser**. Copy the token.
2. **Chrome / Edge / Brave**: `chrome://extensions` (or `edge://extensions`) → enable *Developer mode*
   → *Load unpacked* → select `browser-extension/chrome`.
   The manifest pins the extension ID to `pepkijaknnhboebbcehcmkjenjpdnnja` via its public `key`.
3. **Firefox**: `about:debugging#/runtime/this-firefox` → *Load Temporary Add-on* → select
   `browser-extension/firefox/manifest.json`.
4. Open the extension **Options**, paste the token (URL defaults to `http://127.0.0.1:17777`), click
   **Test connection**, then **Save settings**.

## Optional native messaging host

The local HTTP bridge needs no extra setup. A native messaging host is included for setups that
prefer stdio messaging or want to build a native-messaging-only extension.

```powershell
# Windows (per-user HKCU + %APPDATA%\Mozilla\NativeMessagingHosts)
powershell -ExecutionPolicy Bypass -File browser-extension/native-host/install-windows.ps1 -Token "<api-token>"
```

```sh
# Linux / macOS
sh browser-extension/native-host/install-unix.sh "<api-token>" "http://127.0.0.1:17777"
```

Native protocol messages (`fastmanager_nm.py`):

```json
{"type": "ping"}
{"type": "status"}
{"type": "download", "url": "https://example.com/file.zip", "filename": "file.zip", "referer": "https://example.com/"}
{"type": "magnet", "magnet": "magnet:?xt=urn:btih:..."}
{"type": "extract", "url": "https://example.com/downloads", "probe": true}
```

The host reads `config.json` beside the script (`url`, `token`); `FM_BRIDGE_URL` / `FM_BRIDGE_TOKEN`
override it. Chrome-family host name: `com.fastmanager.bridge`; Firefox extension id:
`fastmanager-bridge@fastmanager.desktop`.

## Security notes

- The bridge binds `127.0.0.1` only and requires the token on every mutating call; requests without
  a valid token get `401` and are logged to the `browser_events` table.
- The token is generated per install and can be rotated from **Settings → Browser → Rotate**.
- The extensions never read page content other than the clicked link URL needed for magnet
  interception (`content.js`), and never request browsing history or cookies.
