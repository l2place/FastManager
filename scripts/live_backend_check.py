"""Live smoke test against the real FastManager desktop binary.

Starts the built debug binary minimized, talks to its local browser bridge,
queues a real download from a local HTTP server, waits for completion and
verifies the downloaded file. Dev tool only.
"""
import hashlib
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import urllib.error
import urllib.request
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
DEFAULT_EXE = ROOT / "src-tauri" / "target" / "debug" / "fastmanager.exe"
RELEASE_EXE = ROOT / "src-tauri" / "target" / "release" / "fastmanager.exe"
# Pass --release to test the optimized binary instead of the debug build.
EXE = RELEASE_EXE if "--release" in sys.argv[1:] else DEFAULT_EXE
APPDATA = Path(os.environ.get("APPDATA", "")) / "com.fastmanager.desktop"
PORT = 17777
BASE = f"http://127.0.0.1:{PORT}"


class QuietHandler(SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def payload_bytes():
    return bytes(((i * 31 + 17) % 251) for i in range(700_000))


def http_call(method, path, body=None, token=None):
    data = json.dumps(body).encode() if body is not None else None
    headers = {"Accept": "application/json"}
    if body is not None:
        headers["Content-Type"] = "application/json"
    if token:
        headers["X-FM-Token"] = token
    req = urllib.request.Request(BASE + path, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=20) as res:
            return res.status, json.loads(res.read().decode())
    except urllib.error.HTTPError as e:
        raw = e.read().decode()
        try:
            return e.code, json.loads(raw)
        except ValueError:
            return e.code, {"raw": raw}


def main():
    if not EXE.exists():
        print("missing binary:", EXE)
        sys.exit(2)
    work = Path(tempfile.mkdtemp(prefix="fm-live-"))
    serve_dir = work / "www"
    dest_dir = work / "downloads"
    serve_dir.mkdir()
    dest_dir.mkdir()
    body = payload_bytes()
    (serve_dir / "bridge-check.bin").write_bytes(body)
    expected_sha = hashlib.sha256(body).hexdigest()

    os.chdir(serve_dir)
    httpd = ThreadingHTTPServer(("127.0.0.1", 0), QuietHandler)
    port = httpd.server_address[1]
    threading.Thread(target=httpd.serve_forever, daemon=True).start()

    proc = subprocess.Popen([str(EXE), "--minimized"], cwd=str(ROOT))
    ok = True
    try:
        # Wait for the bridge.
        ping = None
        for _ in range(80):
            try:
                code, data = http_call("GET", "/ping")
                if code == 200:
                    ping = data
                    break
            except Exception:
                pass
            if proc.poll() is not None:
                print("FAIL: app exited early with code", proc.returncode)
                return 1
            time.sleep(0.25)
        if not ping:
            print("FAIL: browser bridge did not answer /ping")
            return 1
        print("OK  ping:", ping.get("app"), ping.get("version"), "integration =", ping.get("integration"))

        # Read the generated token from the real SQLite database.
        db_path = APPDATA / "fastmanager.db"
        con = sqlite3.connect(f"file:{db_path}?mode=ro", uri=True)
        raw = con.execute("SELECT value FROM application_settings WHERE key='settings'").fetchone()[0]
        settings = json.loads(raw)
        token = settings["browserToken"]
        con.close()
        print("OK  settings persisted in SQLite; token length =", len(token))

        # Unauthorized request must be rejected.
        code, data = http_call("POST", "/api/download", {"url": f"http://127.0.0.1:{port}/bridge-check.bin"})
        assert code == 401, f"expected 401, got {code} {data}"
        print("OK  unauthorized request rejected with 401")

        # Queue a real download through the bridge.
        _, before = http_call("GET", "/api/status", token=token)
        completed_before = int(before.get("completed", 0) or 0)
        url = f"http://127.0.0.1:{port}/bridge-check.bin"
        code, data = http_call("POST", "/api/download", {"url": url, "dest_dir": str(dest_dir), "source": "live-test"}, token)
        if code != 200 or not data.get("ok"):
            print("FAIL: add download:", code, data)
            return 1
        dl_id = data["id"]
        print("OK  queued download:", data.get("filename"), dl_id[:8])

        # Wait for completion.
        completed = False
        last = None
        for _ in range(120):
            _, status = http_call("GET", "/api/status", token=token)
            last = status
            if status.get("completed", 0) >= completed_before + 1 and status.get("active", 0) == 0:
                completed = True
                break
            time.sleep(0.25)
        if not completed:
            print("FAIL: download did not complete; status:", last)
            return 1
        target = dest_dir / "bridge-check.bin"
        if not target.exists():
            print("FAIL: downloaded file missing at", target, "dir:", list(dest_dir.iterdir()))
            return 1
        sha = hashlib.sha256(target.read_bytes()).hexdigest()
        assert sha == expected_sha, "hash mismatch"
        print("OK  file downloaded and verified (sha256", sha[:12] + "…)")
        print("OK  status:", last)

        # Bridge: invalid magnet returns a clean error.
        code, data = http_call("POST", "/api/magnet", {"magnet": "not-a-magnet"}, token)
        assert code == 400 and data.get("ok") is False, (code, data)
        print("OK  invalid magnet rejected:", data.get("error"))

        # Bridge: extraction of the directory listing page works.
        code, data = http_call("POST", "/api/extract", {"url": f"http://127.0.0.1:{port}/", "probe": True}, token)
        if code == 200 and data.get("ok"):
            print("OK  extract on local page:", len(data["result"]["links"]), "file link(s) found")
        else:
            print("NOTE extract on local page:", code, data)

        # Shutdown/arm via bridge isn't exposed; done.
        print("LIVE BACKEND CHECK PASSED")
        return 0
    finally:
        # Kill the whole process tree (WebView2 children included) and wait so
        # the exe file is not left locked for the next build.
        try:
            if os.name == "nt":
                subprocess.run(
                    ["taskkill", "/F", "/T", "/PID", str(proc.pid)],
                    capture_output=True,
                    timeout=20,
                )
            else:
                proc.kill()
            proc.wait(timeout=10)
        except Exception:
            try:
                proc.kill()
            except Exception:
                pass
        if os.name == "nt":
            subprocess.run(
                ["taskkill", "/F", "/IM", "fastmanager.exe"],
                capture_output=True,
                timeout=15,
            )
        httpd.shutdown()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
