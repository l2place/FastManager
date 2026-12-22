#!/usr/bin/env python3
"""FastManager native messaging host.

Speaks the WebExtensions native messaging protocol (4-byte little-endian length
prefix + UTF-8 JSON) on stdin/stdout and forwards requests to the local
FastManager browser bridge (http://127.0.0.1:17777).

Configuration: config.json next to this script:
    { "url": "http://127.0.0.1:17777", "token": "<API token>" }
Environment variables FM_BRIDGE_URL and FM_BRIDGE_TOKEN override the file.

Supported requests:
    {"type": "ping"}
    {"type": "status"}
    {"type": "download", "url": "...", "filename": "...", "referer": "...", "source": "native"}
    {"type": "magnet", "magnet": "magnet:?xt=..."}
    {"type": "extract", "url": "https://...", "probe": true}
"""
import json
import os
import struct
import sys
import urllib.error
import urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))


def load_config():
    cfg = {"url": "http://127.0.0.1:17777", "token": ""}
    path = os.environ.get("FM_NM_CONFIG") or os.path.join(HERE, "config.json")
    try:
        with open(path, "r", encoding="utf-8") as fh:
            cfg.update(json.load(fh))
    except (OSError, ValueError):
        pass
    if os.environ.get("FM_BRIDGE_URL"):
        cfg["url"] = os.environ["FM_BRIDGE_URL"]
    if os.environ.get("FM_BRIDGE_TOKEN"):
        cfg["token"] = os.environ["FM_BRIDGE_TOKEN"]
    cfg["url"] = str(cfg["url"]).rstrip("/")
    return cfg


def read_message():
    raw_len = sys.stdin.buffer.read(4)
    if len(raw_len) < 4:
        return None
    (length,) = struct.unpack("<I", raw_len)
    if length == 0 or length > 8 * 1024 * 1024:
        raise ValueError("invalid message length")
    body = sys.stdin.buffer.read(length)
    if len(body) < length:
        return None
    return json.loads(body.decode("utf-8"))


def write_message(obj):
    data = json.dumps(obj, ensure_ascii=False).encode("utf-8")
    sys.stdout.buffer.write(struct.pack("<I", len(data)))
    sys.stdout.buffer.write(data)
    sys.stdout.buffer.flush()


def call_bridge(cfg, method, path, body=None, timeout=45):
    headers = {"Accept": "application/json"}
    data = None
    if body is not None:
        headers["Content-Type"] = "application/json"
        data = json.dumps(body).encode("utf-8")
    if path != "/ping":
        if not cfg.get("token"):
            raise RuntimeError("No API token configured in native-host/config.json (FastManager → Settings → Browser)")
        headers["X-FM-Token"] = cfg["token"]
    req = urllib.request.Request(cfg["url"] + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=timeout) as res:
            payload = res.read().decode("utf-8", "replace")
            return res.status, json.loads(payload) if payload else {}
    except urllib.error.HTTPError as e:
        payload = e.read().decode("utf-8", "replace")
        try:
            return e.code, json.loads(payload)
        except ValueError:
            return e.code, {"ok": False, "error": payload or f"HTTP {e.code}"}


def handle(msg, cfg):
    kind = (msg or {}).get("type", "")
    if kind == "ping":
        _, data = call_bridge(cfg, "GET", "/ping")
        return {"ok": True, "data": data}
    if kind == "status":
        code, data = call_bridge(cfg, "GET", "/api/status")
        if code != 200 or data.get("ok") is False:
            return {"ok": False, "error": data.get("error", f"HTTP {code}")}
        return {"ok": True, "data": data}
    if kind == "download":
        url = str(msg.get("url", "")).strip()
        if not url:
            return {"ok": False, "error": "missing url"}
        code, data = call_bridge(
            cfg,
            "POST",
            "/api/download",
            {
                "url": url,
                "filename": msg.get("filename"),
                "referer": msg.get("referer"),
                "source": msg.get("source") or "native",
            },
        )
        if code != 200 or data.get("ok") is False:
            return {"ok": False, "error": data.get("error", f"HTTP {code}")}
        return {"ok": True, "data": data}
    if kind == "magnet":
        magnet = str(msg.get("magnet", "")).strip()
        if not magnet:
            return {"ok": False, "error": "missing magnet"}
        code, data = call_bridge(
            cfg, "POST", "/api/magnet", {"magnet": magnet, "source": msg.get("source") or "native"}
        )
        if code != 200 or data.get("ok") is False:
            return {"ok": False, "error": data.get("error", f"HTTP {code}")}
        return {"ok": True, "data": data}
    if kind == "extract":
        url = str(msg.get("url", "")).strip()
        if not url:
            return {"ok": False, "error": "missing url"}
        code, data = call_bridge(cfg, "POST", "/api/extract", {"url": url, "probe": bool(msg.get("probe", True))})
        if code != 200 or data.get("ok") is False:
            return {"ok": False, "error": data.get("error", f"HTTP {code}")}
        return {"ok": True, "data": data}
    return {"ok": False, "error": f"unknown message type: {kind}"}


def main():
    # Binary framing requires binary stdio on every platform.
    if hasattr(sys.stdin, "reconfigure"):
        sys.stdin.reconfigure(encoding="utf-8")
    if hasattr(sys.stdout, "reconfigure"):
        sys.stdout.reconfigure(encoding="utf-8")
    cfg = load_config()
    while True:
        try:
            msg = read_message()
        except ValueError as e:
            write_message({"ok": False, "error": str(e)})
            break
        if msg is None:
            break
        try:
            reply = handle(msg, cfg)
        except Exception as e:  # noqa: BLE001 - every failure must go back as a frame
            reply = {"ok": False, "error": str(e)}
        try:
            write_message(reply)
        except BrokenPipeError:
            break


if __name__ == "__main__":
    main()
