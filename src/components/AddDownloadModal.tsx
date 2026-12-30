import {
  ArrowRight,
  Check,
  ChevronDown,
  CloudDownload,
  FileUp,
  Globe,
  Link2,
  Loader2,
  Magnet,
  Search,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cn, formatBytes } from "../lib/format";
import { api, pickFile } from "../services/api";
import { useAppStore, type AddTab } from "../stores/appStore";
import type { DuplicateInfo, ExtractResult } from "../types";
import { FileTypeIcon } from "./FileTypeIcon";
import { FolderField } from "./FolderField";
import { Modal } from "./Modal";
import { Toggle } from "./Toggle";

const TABS: { id: AddTab; label: string; icon: typeof Link2 }[] = [
  { id: "direct", label: "Link", icon: Link2 },
  { id: "torrent", label: "Torrent / Magnet", icon: Magnet },
  { id: "website", label: "Website", icon: Globe },
];

export function AddDownloadModal() {
  const open = useAppStore((s) => s.addOpen);
  const tab = useAppStore((s) => s.addTab);
  const setTab = useAppStore((s) => s.setAddTab);
  const close = useAppStore((s) => s.closeAdd);
  const presetUrl = useAppStore((s) => s.addPresetUrl);
  const torrentPreset = useAppStore((s) => s.addTorrentPreset);
  const settings = useAppStore((s) => s.settings);
  const pushToast = useAppStore((s) => s.pushToast);
  const setView = useAppStore((s) => s.setView);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);

  // Link tab
  const [url, setUrl] = useState("");
  const [destDir, setDestDir] = useState("");
  const [filename, setFilename] = useState("");
  const [priority, setPriority] = useState("1");
  const [connections, setConnections] = useState("");
  const [speedLimit, setSpeedLimit] = useState("");
  const [checksum, setChecksum] = useState("");
  const [showOptions, setShowOptions] = useState(false);
  const [dup, setDup] = useState<DuplicateInfo | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const urlRef = useRef<HTMLInputElement | null>(null);

  // Torrent tab
  const [magnet, setMagnet] = useState("");
  const [torrentFile, setTorrentFile] = useState<string | null>(null);
  const [torrentDest, setTorrentDest] = useState("");
  const [startPaused, setStartPaused] = useState(false);

  // Website tab
  const [siteUrl, setSiteUrl] = useState("");
  const [siteDest, setSiteDest] = useState("");
  const [extracting, setExtracting] = useState(false);
  const [siteError, setSiteError] = useState<string | null>(null);
  const [result, setResult] = useState<ExtractResult | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [siteBusy, setSiteBusy] = useState(false);

  useEffect(() => {
    if (!open) return;
    setError(null);
    setDup(null);
    setSiteError(null);
    if (presetUrl) {
      if (presetUrl.toLowerCase().startsWith("magnet:")) setMagnet(presetUrl);
      else setUrl(presetUrl);
    }
    if (torrentPreset) {
      if (torrentPreset.kind === "magnet") {
        setMagnet(torrentPreset.source);
        setTorrentFile(null);
      } else {
        setTorrentFile(torrentPreset.source);
        setMagnet("");
      }
    }
    if (settings) {
      setConnections((v) => v || String(settings.maxConnectionsPerDownload));
      setPriority((v) => (v === "1" ? String(settings.defaultPriority) : v));
      setTorrentDest((v) => v || settings.defaultTorrentDir);
    }
    const t = setTimeout(() => urlRef.current?.focus(), 60);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, torrentPreset]);

  // Duplicate check with a short debounce.
  useEffect(() => {
    if (!open || tab !== "direct") return;
    const value = url.trim();
    if (!/^(https?|ftp):\/\//i.test(value)) {
      setDup(null);
      return;
    }
    const t = setTimeout(() => {
      api
        .checkDuplicate(value)
        .then((res) => setDup(res.duplicate ? res : null))
        .catch(() => setDup(null));
    }, 500);
    return () => clearTimeout(t);
  }, [url, open, tab]);

  const submitDirect = async () => {
    setError(null);
    const clean = url.trim();
    if (!clean) {
      setError("Paste a download link first.");
      return;
    }
    setBusy(true);
    try {
      const kbps = Number(speedLimit);
      const d = await api.addDownload({
        url: clean,
        destDir: destDir.trim() || null,
        filename: filename.trim() || null,
        priority: Number(priority),
        checksum: checksum.trim() || null,
        connections: connections.trim() !== "" ? Number(connections) : null,
        speedLimit: Number.isFinite(kbps) && kbps > 0 ? Math.round(kbps) * 1024 : null,
        source: "app",
      });
      pushToast("success", "Download added", d.filename);
      setUrl("");
      setFilename("");
      setChecksum("");
      setSpeedLimit("");
      close();
      await refreshSnapshot();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const browseTorrent = async () => {
    const file = await pickFile("Choose a .torrent file", [{ name: "Torrent files", extensions: ["torrent"] }]);
    if (file) setTorrentFile(file);
  };

  const submitTorrent = async () => {
    setError(null);
    const source = torrentFile || magnet.trim();
    if (!source) {
      setError("Paste a magnet link or choose a .torrent file.");
      return;
    }
    setBusy(true);
    try {
      const t = await api.addTorrent({
        source,
        kind: torrentFile ? "file" : "magnet",
        destDir: torrentDest.trim() || null,
        paused: startPaused,
      });
      pushToast("success", "Torrent added", t.name);
      setMagnet("");
      setTorrentFile(null);
      close();
      setView({ kind: "torrents" });
      await refreshSnapshot();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const runExtract = async () => {
    setSiteError(null);
    const clean = siteUrl.trim();
    if (!/^https?:\/\//i.test(clean)) {
      setSiteError("Enter a full website URL starting with http:// or https://");
      return;
    }
    setExtracting(true);
    setResult(null);
    setPicked(new Set());
    try {
      const res = await api.extractWebsiteLinks(clean, true);
      setResult(res);
      setPicked(new Set(res.links.map((l) => l.url)));
      if (res.links.length === 0) setSiteError("No downloadable files found on that page.");
    } catch (e) {
      setSiteError(e instanceof Error ? e.message : String(e));
    } finally {
      setExtracting(false);
    }
  };

  const submitSite = async () => {
    if (!result || picked.size === 0) return;
    setSiteBusy(true);
    try {
      const urls = result.links.filter((l) => picked.has(l.url)).map((l) => l.url);
      const res = await api.downloadExtractedLinks(result.pageUrl, urls, siteDest.trim() || null);
      pushToast(res.failed.length ? "warning" : "success", `${res.succeeded.length} download(s) added`);
      close();
      setView({ kind: "downloads", filter: "downloading" });
      await refreshSnapshot();
    } catch (e) {
      setSiteError(e instanceof Error ? e.message : String(e));
    } finally {
      setSiteBusy(false);
    }
  };

  const allPicked = !!result && result.links.length > 0 && picked.size === result.links.length;

  return (
    <Modal
      open={open}
      onClose={close}
      title="Add download"
      icon={<CloudDownload size={16} strokeWidth={1.5} />}
      iconTone="accent"
      widthClass="max-w-[620px]"
      bodyClass="px-5 py-4"
    >
      <div className="segmented mb-4 flex w-full">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            className="flex-1 justify-center"
            data-active={tab === t.id}
            onClick={() => setTab(t.id)}
          >
            <t.icon size={14} strokeWidth={1.5} />
            {t.label}
          </button>
        ))}
      </div>

      {/* Link */}
      {tab === "direct" && (
        <div className="space-y-3.5">
          <div>
            <label className="label" htmlFor="add-url">Download link</label>
            <div className="relative">
              <Link2 size={14} strokeWidth={1.5} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-low" />
              <input
                id="add-url"
                ref={urlRef}
                className="input h-9 pl-9 font-mono"
                placeholder="https://example.com/file.zip"
                value={url}
                onChange={(e) => setUrl(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") submitDirect();
                }}
                spellCheck={false}
              />
            </div>
            {dup && (
              <div className="notice-warn mt-2 flex items-center justify-between gap-3">
                <span>Already in your list ({dup.status}).</span>
                <button type="button" className="shrink-0 font-medium underline underline-offset-2" onClick={() => { close(); setView({ kind: "downloads", filter: "all" }); }}>
                  Show
                </button>
              </div>
            )}
          </div>

          <FolderField
            id="add-dest"
            label="Save to (optional)"
            value={destDir}
            onChange={setDestDir}
            placeholder={settings?.defaultDownloadDir ?? ""}
            hint="Empty = default folder, sorted by file type if enabled."
          />

          <button type="button" className="flex items-center gap-1.5 text-[12.5px] font-medium text-ink-mid transition-colors duration-150 hover:text-ink-hi" onClick={() => setShowOptions((v) => !v)}>
            <ChevronDown size={13} strokeWidth={1.5} className={cn("transition-transform duration-150", showOptions && "rotate-180")} />
            Priority &amp; options
          </button>
          {showOptions && (
            <div className="grid grid-cols-2 gap-3 rounded-[3px] border border-line bg-raised p-3 sm:grid-cols-4">
              <div>
                <label className="label" htmlFor="add-priority">Priority</label>
                <select id="add-priority" className="select h-8 py-0" value={priority} onChange={(e) => setPriority(e.target.value)}>
                  <option value="0">High</option>
                  <option value="1">Normal</option>
                  <option value="2">Low</option>
                </select>
              </div>
              <div>
                <label className="label" htmlFor="add-conn">Connections</label>
                <input id="add-conn" type="number" min={1} max={32} className="input h-8 py-0 font-mono" value={connections} onChange={(e) => setConnections(e.target.value)} />
              </div>
              <div>
                <label className="label" htmlFor="add-limit">Speed limit</label>
                <input id="add-limit" type="number" min={0} className="input h-8 py-0 font-mono" placeholder="KB/s" value={speedLimit} onChange={(e) => setSpeedLimit(e.target.value)} />
              </div>
              <div>
                <label className="label" htmlFor="add-name">File name</label>
                <input id="add-name" className="input h-8 py-0" placeholder="Auto" value={filename} onChange={(e) => setFilename(e.target.value)} spellCheck={false} />
              </div>
              <div className="col-span-2 sm:col-span-4">
                <label className="label" htmlFor="add-checksum">SHA-256 checksum (optional)</label>
                <input id="add-checksum" className="input h-8 py-0 font-mono" placeholder="64 hex characters" value={checksum} onChange={(e) => setChecksum(e.target.value)} spellCheck={false} />
              </div>
            </div>
          )}

          {error && <div className="notice-error">{error}</div>}

          <div className="flex justify-end gap-2 pt-1">
            <button type="button" className="btn-secondary" onClick={close}>Cancel</button>
            <button type="button" className="btn-primary px-4" onClick={submitDirect} disabled={busy}>
              {busy ? <Loader2 size={14} className="animate-spin" /> : <CloudDownload size={14} strokeWidth={1.5} />}
              {busy ? "Checking link…" : "Download"}
              {!busy && <ArrowRight size={13} strokeWidth={1.5} />}
            </button>
          </div>
        </div>
      )}

      {/* Torrent / Magnet */}
      {tab === "torrent" && (
        <div className="space-y-3.5">
          <div>
            <label className="label" htmlFor="add-magnet">Magnet link</label>
            <textarea
              id="add-magnet"
              className="textarea min-h-[86px] resize-none font-mono"
              placeholder="magnet:?xt=urn:btih:…"
              value={magnet}
              onChange={(e) => {
                setMagnet(e.target.value);
                if (e.target.value.trim()) setTorrentFile(null);
              }}
              spellCheck={false}
            />
          </div>

          <div className="flex items-center gap-3">
            <div className="h-px flex-1 bg-line" />
            <span className="text-[10.5px] text-ink-low">or</span>
            <div className="h-px flex-1 bg-line" />
          </div>

          <div className="flex items-center gap-3">
            <button type="button" className="btn-secondary btn-sm shrink-0" onClick={browseTorrent}>
              <FileUp size={13} strokeWidth={1.5} /> Choose .torrent file
            </button>
            {torrentFile ? (
              <div className="flex min-w-0 flex-1 items-center gap-2 rounded-[3px] border border-accent/30 bg-accent-soft px-2.5 py-1.5">
                <span className="truncate font-mono text-[11px] text-ink-hi">{torrentFile}</span>
                <button type="button" className="icon-btn h-6 w-6 shrink-0 text-ink-low" onClick={() => setTorrentFile(null)} aria-label="Clear file">
                  <X size={12} strokeWidth={1.5} />
                </button>
              </div>
            ) : (
              <span className="text-[11px] text-ink-low">No file chosen</span>
            )}
          </div>

          <FolderField
            id="add-torrent-dest"
            label="Save to (optional)"
            value={torrentDest}
            onChange={setTorrentDest}
            placeholder={settings?.defaultTorrentDir ?? ""}
          />
          <label className="flex items-center gap-2.5 text-[12.5px] text-ink-mid">
            <Toggle checked={startPaused} onChange={setStartPaused} label="Start paused" />
            Start paused so I can pick files first
          </label>

          {error && <div className="notice-error">{error}</div>}

          <div className="flex justify-end gap-2 pt-1">
            <button type="button" className="btn-secondary" onClick={close}>Cancel</button>
            <button type="button" className="btn-primary px-4" onClick={submitTorrent} disabled={busy}>
              {busy ? <Loader2 size={14} className="animate-spin" /> : <Magnet size={14} strokeWidth={1.5} />}
              {busy ? "Adding…" : "Add torrent"}
            </button>
          </div>
        </div>
      )}

      {/* Website */}
      {tab === "website" && (
        <div className="space-y-3.5">
          <div>
            <label className="label" htmlFor="add-site">Website page</label>
            <div className="flex gap-2">
              <div className="relative flex-1">
                <Globe size={14} strokeWidth={1.5} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-low" />
                <input
                  id="add-site"
                  className="input h-9 pl-9 font-mono"
                  placeholder="https://example.com/downloads"
                  value={siteUrl}
                  onChange={(e) => setSiteUrl(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && !extracting) runExtract();
                  }}
                  spellCheck={false}
                />
              </div>
              <button type="button" className="btn-secondary shrink-0 px-3" onClick={runExtract} disabled={extracting}>
                {extracting ? <Loader2 size={14} className="animate-spin" /> : <Search size={14} strokeWidth={1.5} />}
                {extracting ? "Scanning…" : "Find files"}
              </button>
            </div>
          </div>

          {siteError && <div className="notice-error">{siteError}</div>}

          {extracting && (
            <div className="space-y-2">
              {Array.from({ length: 4 }).map((_, i) => (
                <div key={i} className="skeleton h-11 w-full" />
              ))}
            </div>
          )}

          {result && result.links.length > 0 && (
            <div className="overflow-hidden rounded-[3px] border border-line">
              <div className="flex items-center justify-between gap-3 border-b border-line bg-field px-3 py-2">
                <span className="truncate text-[11px] font-medium uppercase tracking-[0.08em] text-ink-low">{result.links.length} files found</span>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => setPicked(allPicked ? new Set() : new Set(result.links.map((l) => l.url)))}
                >
                  {allPicked ? "Select none" : "Select all"}
                </button>
              </div>
              <div className="max-h-[210px] overflow-y-auto">
                {result.links.map((link) => {
                  const checked = picked.has(link.url);
                  return (
                    <button
                      key={link.url}
                      type="button"
                      onClick={() =>
                        setPicked((prev) => {
                          const next = new Set(prev);
                          if (next.has(link.url)) next.delete(link.url);
                          else next.add(link.url);
                          return next;
                        })
                      }
                      className="flex w-full items-center gap-3 border-b border-line px-3 py-2 text-left transition-colors duration-150 last:border-b-0 hover:bg-field"
                    >
                      <span className={cn("flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] border transition-colors duration-150", checked ? "border-accent bg-accent text-white" : "border-line-strong text-transparent")}>
                        <Check size={11} strokeWidth={2.5} />
                      </span>
                      <FileTypeIcon category={link.category} filename={link.filename} size={28} />
                      <div className="min-w-0 flex-1">
                        <div className="truncate text-[13px] font-medium text-ink-hi">{link.filename}</div>
                      </div>
                      <span className="shrink-0 font-mono text-[10.5px] text-ink-mid tabular-nums">{link.size ? formatBytes(link.size) : "—"}</span>
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {result && result.links.length > 0 && (
            <>
              <FolderField id="add-site-dest" label="Save to (optional)" value={siteDest} onChange={setSiteDest} placeholder={settings?.defaultDownloadDir ?? ""} />
              <div className="flex justify-end gap-2 pt-1">
                <button type="button" className="btn-secondary" onClick={close}>Cancel</button>
                <button type="button" className="btn-primary px-4" onClick={submitSite} disabled={siteBusy || picked.size === 0}>
                  {siteBusy ? <Loader2 size={14} className="animate-spin" /> : <CloudDownload size={14} strokeWidth={1.5} />}
                  {siteBusy ? "Adding…" : `Download selected (${picked.size})`}
                </button>
              </div>
            </>
          )}
        </div>
      )}
    </Modal>
  );
}
