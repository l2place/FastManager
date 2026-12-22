"use strict";
const EXT = globalThis.browser ?? globalThis.chrome;
const DEFAULTS = {
  fmUrl: "http://127.0.0.1:17777",
  token: "",
  intercept: true,
  notify: true,
  extensions: "",
};

const $ = (id) => document.getElementById(id);
const statusEl = $("status");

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
      if (maybe && typeof maybe.then === "function") maybe.then(finish).catch(() => finish({}));
    } catch (_) {
      finish({});
    }
  });
}

function storageSet(obj) {
  return new Promise((resolve) => {
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      resolve();
    };
    try {
      const maybe = EXT.storage.local.set(obj, finish);
      if (maybe && typeof maybe.then === "function") maybe.then(finish).catch(finish);
    } catch (_) {
      finish();
    }
  });
}

function notifyBackground(msg) {
  try {
    const maybe = EXT.runtime.sendMessage(msg, () => void EXT.runtime.lastError);
    if (maybe && typeof maybe.catch === "function") maybe.catch(() => {});
  } catch (_) {
    // background not ready — nothing to do
  }
}

function show(msg, cls) {
  statusEl.textContent = msg;
  statusEl.className = "status show " + (cls || "");
}

async function load() {
  const c = await storageGet(DEFAULTS);
  $("fmUrl").value = c.fmUrl;
  $("token").value = c.token;
  $("intercept").checked = !!c.intercept;
  $("notify").checked = !!c.notify;
  $("extensions").value = c.extensions || "";
}

function collect() {
  return {
    fmUrl: ($("fmUrl").value || DEFAULTS.fmUrl).trim().replace(/\/+$/, ""),
    token: $("token").value.trim(),
    intercept: $("intercept").checked,
    notify: $("notify").checked,
    extensions: $("extensions").value.trim(),
  };
}

async function save(silent) {
  const cfg = collect();
  await storageSet(cfg);
  notifyBackground({ type: "fm-config-changed" });
  if (!silent) show("Settings saved.", "ok");
  return cfg;
}

async function test() {
  const cfg = await save(true);
  if (!cfg.token) {
    show("Enter the API token from FastManager → Settings → Browser first.", "err");
    return;
  }
  show("Testing connection…", "");
  try {
    const pingRes = await fetch(cfg.fmUrl + "/ping");
    const ping = await pingRes.json();
    const res = await fetch(cfg.fmUrl + "/api/status", { headers: { "X-FM-Token": cfg.token } });
    const data = await res.json();
    if (res.status === 401) {
      show("Connected to FastManager, but the token was rejected (401). Copy the token again from Settings → Browser.", "err");
      return;
    }
    if (!res.ok || data.ok === false) {
      show("FastManager error: " + (data.error || res.status), "err");
      return;
    }
    if (ping.integration === false) {
      show("FastManager is running, but browser integration is disabled in Settings → Browser.", "err");
      return;
    }
    show(
      `Connected to ${ping.app} v${ping.version}. Queue: ${data.active} active, ${data.completed} completed, ${data.torrents} torrent(s).`,
      "ok"
    );
  } catch (e) {
    show("Could not reach FastManager at " + cfg.fmUrl + ". Is the app running with browser integration enabled?", "err");
  }
}

$("save").addEventListener("click", () => save(false));
$("test").addEventListener("click", test);
$("reveal").addEventListener("click", () => {
  const t = $("token");
  const show = t.type === "password";
  t.type = show ? "text" : "password";
  $("reveal").textContent = show ? "Hide" : "Show";
});
["fmUrl", "token", "intercept", "notify", "extensions"].forEach((id) => {
  $(id).addEventListener("change", () => save(true));
});
load();
