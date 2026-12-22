/* FastManager Download Bridge — background (Chrome MV3 service worker + Firefox event page).
 * Shared by both browser builds. No ES modules: works as a classic script everywhere. */
"use strict";

const EXT = globalThis.browser ?? globalThis.chrome;
const DEFAULT_CONFIG = {
  fmUrl: "http://127.0.0.1:17777",
  token: "",
  intercept: true,
  notify: true,
  extensions: "", // comma separated override; empty = ask FastManager defaults
};
const FALLBACK_EXTENSIONS = [
  "zip", "rar", "7z", "tar", "gz", "iso", "pdf", "exe", "msi", "apk", "dmg", "mp4", "mkv",
  "mp3", "flac", "torrent",
];
const pending = new Map(); // downloadId -> { url, filename } for onDeterminingFilename

/** Storage helper that works with both callback-based (Chrome) and promise-based (Firefox) APIs. */
function storageGet(defaults) {
  return new Promise((resolve) => {
    let done = false;
    const finish = (r) => {
      if (done) return;
      done = true;
      resolve({ ...defaults, ...(r || {}) });
    };
    try {
      const maybe = EXT.storage.local.get(defaults, finish);
      if (maybe && typeof maybe.then === "function") {
        maybe.then(finish).catch(() => finish({}));
      }
    } catch (_) {
      finish({});
    }
  });
}

function loadConfig() {
  return storageGet(DEFAULT_CONFIG);
}

function sourceName() {
  const ua = navigator.userAgent || "";
  if (/Edg\//.test(ua)) return "edge";
  if (/Firefox\//.test(ua)) return "firefox";
  if (/OPR\//.test(ua)) return "opera";
  if (/Chrome\//.test(ua)) return "chrome";
  return "browser";
}

async function fmRequest(path, { method = "GET", body } = {}) {
  const cfg = await loadConfig();
  const base = (cfg.fmUrl || DEFAULT_CONFIG.fmUrl).replace(/\/+$/, "");
  if (!cfg.token) {
    throw new Error("No API token configured. Open the extension options and paste the token from FastManager → Settings → Browser.");
  }
  let res;
  try {
    res = await fetch(base + path, {
      method,
      headers: {
        "Content-Type": "application/json",
        "X-FM-Token": cfg.token,
      },
      body: body ? JSON.stringify(body) : undefined,
    });
  } catch (e) {
    throw new Error("FastManager is not reachable at " + base + ". Is the app running and browser integration enabled?");
  }
  let data = null;
  try {
    data = await res.json();
  } catch (_) {
    throw new Error("Unexpected response from FastManager (HTTP " + res.status + ")");
  }
  if (!res.ok || data.ok === false) {
    throw new Error(data.error || "FastManager returned HTTP " + res.status);
  }
  return data;
}

async function notify(title, message) {
  const cfg = await loadConfig();
  if (!cfg.notify) return;
  try {
    EXT.notifications.create({
      type: "basic",
      iconUrl: EXT.runtime.getURL("icons/icon128.png"),
      title,
      message: String(message).slice(0, 200),
    });
  } catch (_) {
    // notifications can be unavailable on some platforms
  }
}

async function badge(text, color) {
  try {
    await EXT.action.setBadgeBackgroundColor({ color: color || "#EF233C" });
    await EXT.action.setBadgeText({ text: text || "" });
  } catch (_) {
    // ignore
  }
}

async function sendDownload({ url, filename, referer }) {
  const data = await fmRequest("/api/download", {
    method: "POST",
    body: {
      url,
      filename: filename || null,
      referer: referer || null,
      source: sourceName(),
    },
  });
  return data;
}

async function sendMagnet({ magnet, referer }) {
  return fmRequest("/api/magnet", {
    method: "POST",
    body: { magnet, dest_dir: null, source: sourceName() },
  });
}

async function sendAny(rawUrl, options = {}) {
  const url = String(rawUrl || "").trim();
  if (!url) throw new Error("No URL to send");
  if (/^magnet:/i.test(url)) {
    return sendMagnet({ magnet: url });
  }
  if (!/^(https?|ftp):\/\//i.test(url)) {
    throw new Error("Only http, https, ftp and magnet links are supported");
  }
  return sendDownload({ url, filename: options.filename, referer: options.referer });
}

async function supportedExtensions() {
  const cfg = await loadConfig();
  if (cfg.extensions && cfg.extensions.trim()) {
    return cfg.extensions
      .split(/[\s,]+/)
      .map((e) => e.trim().replace(/^\./, "").toLowerCase())
      .filter(Boolean);
  }
  try {
    const base = (cfg.fmUrl || DEFAULT_CONFIG.fmUrl).replace(/\/+$/, "");
    const res = await fetch(base + "/ping");
    const data = await res.json();
    if (Array.isArray(data.extensions) && data.extensions.length > 0) {
      return data.extensions.map((e) => String(e).toLowerCase());
    }
  } catch (_) {
    // FastManager offline — fall back to the built-in list
  }
  return FALLBACK_EXTENSIONS;
}

function extensionOf(url, filename) {
  const candidates = [filename || ""];
  try {
    const u = new URL(url);
    candidates.push(decodeURIComponent(u.pathname.split("/").pop() || ""));
  } catch (_) {
    candidates.push(String(url).split(/[?#]/)[0].split("/").pop() || "");
  }
  for (const name of candidates) {
    const clean = name.trim().replace(/[. ]+$/, "");
    const i = clean.lastIndexOf(".");
    if (i > 0 && i < clean.length - 1) {
      const ext = clean.slice(i + 1).toLowerCase();
      if (/^[a-z0-9]{1,10}$/.test(ext)) return ext;
    }
  }
  return "";
}

// ─────────────────────────── Install / context menus ───────────────────────────

EXT.runtime.onInstalled.addListener(() => {
  EXT.contextMenus.removeAll(() => {
    EXT.contextMenus.create({
      id: "fm-send-link",
      title: "Download with FastManager",
      contexts: ["link"],
    });
    EXT.contextMenus.create({
      id: "fm-send-magnet",
      title: "Open magnet in FastManager",
      contexts: ["link", "selection"],
    });
    EXT.contextMenus.create({
      id: "fm-send-selection",
      title: "Send URL to FastManager",
      contexts: ["selection"],
    });
  });
});

EXT.contextMenus.onClicked.addListener(async (info, tab) => {
  try {
    if (info.menuItemId === "fm-send-link") {
      const url = info.linkUrl || "";
      if (/^magnet:/i.test(url)) {
        await sendMagnet({ magnet: url });
      } else {
        await sendDownload({ url, referer: tab && tab.url });
      }
      await notify("FastManager", /^magnet:/i.test(url) ? "Magnet sent to FastManager" : "Download sent to FastManager");
      await badge("✓", "#10B981");
    } else if (info.menuItemId === "fm-send-magnet") {
      const url = info.linkUrl || (info.selectionText || "").trim();
      await sendMagnet({ magnet: url });
      await notify("FastManager", "Magnet sent to FastManager");
      await badge("✓", "#10B981");
    } else if (info.menuItemId === "fm-send-selection") {
      const text = (info.selectionText || "").trim();
      const first = text.split(/\s+/)[0] || "";
      await sendAny(first, { referer: tab && tab.url });
      await notify("FastManager", "Link sent to FastManager");
      await badge("✓", "#10B981");
    }
  } catch (e) {
    await badge("!", "#EF233C");
    await notify("FastManager error", e.message || String(e));
  }
});

// ─────────────────────────── Download interception ───────────────────────────

if (EXT.downloads && EXT.downloads.onDeterminingFilename) {
  // Chromium: fires before the download starts and exposes the proposed filename.
  EXT.downloads.onDeterminingFilename.addListener((item, suggest) => {
    // Let the browser keep its default until FastManager confirms the hand-off.
    try {
      suggest();
    } catch (_) {}
    handleIntercept(item).catch(() => {});
  });
} else if (EXT.downloads && EXT.downloads.onCreated) {
  // Firefox: no onDeterminingFilename; intercept at creation time instead.
  EXT.downloads.onCreated.addListener((item) => {
    handleIntercept(item).catch(() => {});
  });
}

async function handleIntercept(item) {
  const cfg = await loadConfig();
  if (!cfg.intercept || !cfg.token) return;
  const url = item.finalUrl || item.url || "";
  if (!/^https?:\/\//i.test(url) && !/^ftp:\/\//i.test(url)) return;
  const ext = extensionOf(url, item.filename || "");
  if (!ext) return;
  const allowed = await supportedExtensions();
  if (!allowed.includes(ext)) return;

  try {
    const data = await sendDownload({
      url,
      filename: item.filename ? item.filename.split(/[\\/]/).pop() : null,
      referer: item.referrer || null,
    });
    // Cancel the browser download only after FastManager accepted the task.
    try {
      await EXT.downloads.cancel(item.id);
    } catch (_) {}
    try {
      await EXT.downloads.erase({ id: item.id });
    } catch (_) {}
    await badge("✓", "#10B981");
    await notify("FastManager", "Queued: " + (data.filename || url));
  } catch (e) {
    // Fail open: the browser keeps the download when FastManager is offline.
    await badge("!", "#EF233C");
    await notify("FastManager offline", "Browser kept the download. " + (e.message || ""));
  }
}

// ─────────────────────────── Messages from content script / popup ───────────────────────────

EXT.runtime.onMessage.addListener((msg, sender, sendResponse) => {
  (async () => {
    try {
      if (!msg || !msg.type) return sendResponse({ ok: false, error: "Unknown message" });
      if (msg.type === "fm-magnet" || msg.type === "fm-link") {
        await sendAny(msg.url, { referer: sender.tab && sender.tab.url });
        await badge("✓", "#10B981");
        await notify("FastManager", msg.type === "fm-magnet" ? "Magnet sent to FastManager" : "Link sent to FastManager");
        return sendResponse({ ok: true });
      }
      if (msg.type === "fm-ping") {
        const cfg = await loadConfig();
        const base = (cfg.fmUrl || DEFAULT_CONFIG.fmUrl).replace(/\/+$/, "");
        const res = await fetch(base + "/ping");
        const data = await res.json();
        return sendResponse({ ok: true, data });
      }
      if (msg.type === "fm-status") {
        const data = await fmRequest("/api/status");
        return sendResponse({ ok: true, data });
      }
      if (msg.type === "fm-send") {
        const data = await sendAny(msg.url, { referer: msg.referer, filename: msg.filename });
        await badge("✓", "#10B981");
        return sendResponse({ ok: true, data });
      }
      if (msg.type === "fm-extract") {
        const data = await fmRequest("/api/extract", { method: "POST", body: { url: msg.url, probe: true } });
        return sendResponse({ ok: true, data });
      }
      if (msg.type === "fm-config-changed") {
        await badge("", "#EF233C");
        return sendResponse({ ok: true });
      }
      return sendResponse({ ok: false, error: "Unknown message type" });
    } catch (e) {
      await badge("!", "#EF233C");
      return sendResponse({ ok: false, error: e.message || String(e) });
    }
  })();
  return true; // async response
});

EXT.notifications.onClicked.addListener(() => {
  try {
    EXT.action.setBadgeText({ text: "" });
  } catch (_) {}
});
