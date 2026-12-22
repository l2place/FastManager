"use strict";
const EXT = globalThis.browser ?? globalThis.chrome;
const DEFAULTS = { fmUrl: "http://127.0.0.1:17777", token: "", intercept: true, notify: true, extensions: "" };
const $ = (id) => document.getElementById(id);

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

function getConfig() {
  return storageGet(DEFAULTS);
}

function fmtSpeed(v) {
  if (!v) return "0 B/s";
  const units = ["B/s", "KB/s", "MB/s", "GB/s"];
  let i = 0;
  let n = v;
  while (n >= 1024 && i < units.length - 1) {
    n /= 1024;
    i++;
  }
  return (n >= 100 ? Math.round(n) : n.toFixed(1)) + " " + units[i];
}

function send(msg) {
  return new Promise((resolve) => {
    let done = false;
    const finish = (res) => {
      if (done) return;
      done = true;
      resolve(res || { ok: false, error: "No response" });
    };
    try {
      const maybe = EXT.runtime.sendMessage(msg, (res) => {
        const err = EXT.runtime.lastError;
        finish(err ? { ok: false, error: err.message } : res);
      });
      if (maybe && typeof maybe.then === "function") {
        maybe
          .then((res) => finish(res))
          .catch((e) => finish({ ok: false, error: (e && e.message) || String(e) }));
      }
    } catch (e) {
      finish({ ok: false, error: (e && e.message) || String(e) });
    }
  });
}

function setStatus(text, cls) {
  const el = $("msg");
  el.textContent = text;
  el.className = "status show " + (cls || "");
}

async function refresh() {
  const cfg = await getConfig();
  $("intercept").checked = !!cfg.intercept;
  $("noToken").style.display = cfg.token ? "none" : "block";
  $("stats").style.display = "none";
  $("speeds").style.display = "none";

  const ping = await send({ type: "fm-ping" });
  if (!ping.ok) {
    $("dot").className = "dot err";
    $("conn").textContent = "FastManager offline";
    setStatus("Start FastManager and enable Settings → Browser → Enable browser integration.", "err");
    return;
  }
  if (ping.data && ping.data.integration === false) {
    $("dot").className = "dot err";
    $("conn").textContent = "Integration off";
    setStatus("Browser integration is disabled in FastManager → Settings → Browser.", "err");
    return;
  }
  if (!cfg.token) {
    $("dot").className = "dot ok";
    $("conn").textContent = "Connected";
    setStatus("Paste the API token from FastManager → Settings → Browser.", "");
    return;
  }
  const status = await send({ type: "fm-status" });
  if (!status.ok) {
    $("dot").className = "dot err";
    $("conn").textContent = "Token rejected";
    setStatus(status.error || "FastManager rejected the token. Copy it again from Settings → Browser.", "err");
    return;
  }
  $("dot").className = "dot ok";
  $("conn").textContent = "Connected";
  $("stats").style.display = "grid";
  $("speeds").style.display = "flex";
  $("msg").className = "status";
  $("s-active").textContent = status.data.active;
  $("s-done").textContent = status.data.completed;
  $("s-tor").textContent = status.data.torrents;
  $("s-down").textContent = fmtSpeed(status.data.downloadSpeed);
  $("s-up").textContent = fmtSpeed(status.data.uploadSpeed);

  // Offer a quick send when the active tab URL looks like a direct file.
  try {
    const tabs = await EXT.tabs.query({ active: true, currentWindow: true });
    const url = tabs && tabs[0] && tabs[0].url ? tabs[0].url : "";
    if (/^(https?|ftp):\/\/.+\.(zip|rar|7z|tar|gz|iso|pdf|exe|msi|apk|dmg|mp4|mkv|mp3|flac|torrent|deb|rpm)(\?.*)?$/i.test(url)) {
      $("sendWrap").style.display = "block";
      $("send").onclick = async () => {
        setStatus("Sending…", "");
        const res = await send({ type: "fm-send", url });
        if (res.ok) setStatus("Queued in FastManager.", "ok");
        else setStatus(res.error || "Could not send link", "err");
      };
    } else {
      $("sendWrap").style.display = "none";
    }
  } catch (_) {
    $("sendWrap").style.display = "none";
  }
}

$("intercept").addEventListener("change", async () => {
  const cfg = await getConfig();
  cfg.intercept = $("intercept").checked;
  await storageSet(cfg);
  send({ type: "fm-config-changed" });
  setStatus(cfg.intercept ? "Interception enabled." : "Interception paused.", "ok");
});

$("options").addEventListener("click", () => {
  if (EXT.runtime.openOptionsPage) EXT.runtime.openOptionsPage();
});

$("saveToken").addEventListener("click", async () => {
  const token = $("token").value.trim();
  if (!token) return;
  const cfg = await getConfig();
  cfg.token = token;
  await storageSet(cfg);
  send({ type: "fm-config-changed" });
  setStatus("Token saved.", "ok");
  refresh();
});

refresh();
