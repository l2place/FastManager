import {
  ArrowDown,
  ArrowUp,
  Check,
  CirclePause,
  CirclePlay,
  Copy,
  FolderOpen,
  Loader2,
  MapPin,
  ShieldCheck,
  Trash2,
  Users,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { cn, formatBytes, formatDate, formatEta, formatSpeed, statusLabel } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { PeerInfo, TorrentView } from "../types";
import { FileTypeIcon } from "./FileTypeIcon";
import { Modal } from "./Modal";
import { ProgressBar } from "./ProgressBar";
import { StatusPill, torrentStatusTone } from "./StatusPill";

function InfoRow({ label, children, mono }: { label: string; children: React.ReactNode; mono?: boolean }) {
  return (
    <div className="flex flex-col gap-1 border-b border-line py-2.5 last:border-b-0 sm:flex-row sm:gap-4">
      <div className="w-[124px] shrink-0 pt-0.5 text-[10.5px] font-medium uppercase leading-none tracking-[0.08em] text-ink-low">{label}</div>
      <div className={cn("min-w-0 flex-1 break-all text-[12px] text-ink-hi selectable", mono && "font-mono text-[11.5px]")}>{children}</div>
    </div>
  );
}

function TorrentDetail({ t }: { t: TorrentView }) {
  const close = useAppStore((s) => s.closeTorrentDetail);
  const run = useAppStore((s) => s.run);
  const pushToast = useAppStore((s) => s.pushToast);
  const askConfirm = useAppStore((s) => s.askConfirm);
  const [selection, setSelection] = useState<number[]>([]);
  const [busy, setBusy] = useState(false);
  const [locating, setLocating] = useState(false);

  const selectedSig = useMemo(() => t.files.filter((f) => f.selected).map((f) => f.index).join(","), [t.files]);

  useEffect(() => {
    setSelection(selectedSig ? selectedSig.split(",").map(Number) : []);
  }, [t.id, selectedSig]);

  const currentSelected = useMemo(() => new Set(selection), [selection]);
  const dirty = useMemo(() => {
    const now = t.files.filter((f) => currentSelected.has(f.index)).map((f) => f.index).join(",");
    return now !== selectedSig;
  }, [selection, selectedSig, t.files, currentSelected]);

  const progress = Math.min(100, Math.max(0, t.progress * 100));
  const working = ["downloading", "seeding", "checking"].includes(t.status) && !t.paused;
  const canToggle = t.status !== "metadata" && t.status !== "error" && t.status !== "checking";

  const copy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast("success", `${label} copied`);
    } catch {
      pushToast("error", "Clipboard unavailable");
    }
  };

  const applySelection = async () => {
    setBusy(true);
    try {
      await api.setTorrentFiles(t.id, selection);
      pushToast("success", "File selection updated");
    } catch (e) {
      pushToast("error", "Could not update files", e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const locatePeers = async () => {
    setLocating(true);
    try {
      const located = await api.lookupTorrentPeers(t.id, true);
      const count = located.filter((p) => !p.private).length;
      pushToast("success", `Located ${count} public peer${count === 1 ? "" : "s"}`);
    } catch (e) {
      pushToast("error", "Location lookup failed", e instanceof Error ? e.message : String(e));
    } finally {
      setLocating(false);
    }
  };

  const openPeerMap = async (p: PeerInfo) => {
    if (p.lat === null || p.lon === null) return;
    const url = `https://www.google.com/maps/search/?api=1&query=${p.lat.toFixed(6)},${p.lon.toFixed(6)}`;
    await run(() => api.openExternalUrl(url), { errorTitle: "Could not open Google Maps" });
  };

  const publicPeers = t.connectedPeers.filter((p) => !p.private).length;
  const locatedPeers = t.connectedPeers.filter((p) => p.located && !p.private && (p.country || p.countryCode)).length;

  return (
    <Modal
      open
      onClose={close}
      title={t.name}
      subtitle={t.trackerStatus}
      icon={<FileTypeIcon category={t.source === "magnet" ? "magnet" : "torrent"} filename={t.name} size={34} />}
      iconBare
      widthClass="max-w-3xl"
      footer={
        <div className="flex w-full flex-wrap items-center gap-2">
          {canToggle && (
            <button
              type="button"
              className={working ? "btn-secondary btn-sm" : "btn-primary btn-sm"}
              onClick={() =>
                working
                  ? run(() => api.pauseTorrent(t.id), { errorTitle: "Pause failed" })
                  : run(() => api.resumeTorrent(t.id), { errorTitle: "Resume failed" })
              }
            >
              {working ? <CirclePause size={13} strokeWidth={1.5} /> : <CirclePlay size={13} strokeWidth={1.5} />}
              {working ? (t.status === "seeding" ? "Stop seeding" : "Pause") : t.status === "seeding" ? "Resume seeding" : "Start"}
            </button>
          )}
          <button type="button" className="btn-secondary btn-sm" onClick={() => run(() => api.openTorrentLocation(t.id), { errorTitle: "Could not open folder" })}>
            <FolderOpen size={13} strokeWidth={1.5} /> Open folder
          </button>
          <button
            type="button"
            className="btn-secondary btn-sm"
            disabled={t.status === "metadata"}
            onClick={() => run(() => api.verifyTorrent(t.id), { success: "Verifying pieces", errorTitle: "Verification failed" })}
          >
            <ShieldCheck size={13} strokeWidth={1.5} /> Verify
          </button>
          <span className="flex-1" />
          <button
            type="button"
            className="btn-danger btn-sm"
            onClick={() =>
              askConfirm({
                title: "Remove torrent?",
                message: `"${t.name}" will be removed. Downloaded files stay on disk.`,
                confirmLabel: "Remove",
                danger: true,
                onConfirm: () => run(() => api.removeTorrent(t.id, false), { success: "Torrent removed" }),
              })
            }
          >
            Remove
          </button>
          <button
            type="button"
            className="btn-danger btn-sm"
            onClick={() =>
              askConfirm({
                title: "Remove torrent and delete files?",
                message: `"${t.name}" and its downloaded files will be permanently deleted.`,
                confirmLabel: "Delete files",
                danger: true,
                onConfirm: () => run(() => api.removeTorrent(t.id, true), { success: "Torrent and files removed" }),
              })
            }
          >
            <Trash2 size={13} strokeWidth={1.5} /> Remove + files
          </button>
        </div>
      }
    >
      {/* Status */}
      <div className="mb-4 rounded-[3px] border border-line bg-raised p-3.5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <StatusPill tone={t.paused ? "warn" : torrentStatusTone(t.status)}>{statusLabel(t.status)}</StatusPill>
          <span className="font-mono text-[11.5px] text-ink-mid tabular-nums">
            {formatBytes(t.downloaded)} / {formatBytes(t.totalSize)} · {progress.toFixed(1)}%
          </span>
        </div>
        <ProgressBar value={progress} status={t.paused ? "paused" : t.status === "error" ? "failed" : t.status} className="mt-2.5" />
        <div className="mt-3.5 grid grid-cols-2 gap-3 sm:grid-cols-4">
          <div>
            <div className="text-[10px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">Download</div>
            <div className="mt-1.5 flex items-center gap-1.5 font-mono text-[14px] font-bold text-accent tabular-nums">
              <ArrowDown size={14} strokeWidth={1.5} /> {formatSpeed(t.downloadSpeed)}
            </div>
          </div>
          <div>
            <div className="text-[10px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">Upload</div>
            <div className="mt-1.5 flex items-center gap-1.5 font-mono text-[14px] font-bold text-ink-hi tabular-nums">
              <ArrowUp size={14} strokeWidth={1.5} className="text-ink-low" /> {formatSpeed(t.uploadSpeed)}
            </div>
          </div>
          <div>
            <div className="text-[10px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">Swarm</div>
            <div className="mt-1.5 flex items-center gap-1.5 text-[12px] font-medium text-ink-hi tabular-nums">
              <Users size={14} strokeWidth={1.5} className="text-ok" /> {t.seeders} seeders · {t.peers} peers
            </div>
          </div>
          <div>
            <div className="text-[10px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">{t.completedAt ? "Ratio" : "ETA"}</div>
            <div className="mt-1.5 font-mono text-[14px] font-bold text-ink-hi tabular-nums">
              {t.completedAt ? t.ratio.toFixed(2) : t.eta !== null ? formatEta(t.eta) : "—"}
            </div>
          </div>
        </div>
        {t.error && (
          <div className="notice-error mt-3">{t.error}</div>
        )}
      </div>

      {/* Essential info */}
      <div>
        <InfoRow label="Info hash" mono>
          <div className="flex items-start gap-2">
            <span className="flex-1">{t.infoHash || "pending"}</span>
            {t.infoHash && (
              <button type="button" className="icon-btn h-7 w-7 shrink-0" onClick={() => copy(t.infoHash, "Info hash")} title="Copy info hash">
                <Copy size={12} strokeWidth={1.5} />
              </button>
            )}
          </div>
        </InfoRow>
        <InfoRow label="Save folder" mono>{t.outputFolder}</InfoRow>
        <InfoRow label="Added">{formatDate(t.addedAt)}</InfoRow>
        {t.completedAt && <InfoRow label="Completed">{formatDate(t.completedAt)}</InfoRow>}
        {t.trackers.length > 0 && (
          <InfoRow label="Trackers">
            <details>
              <summary className="cursor-pointer text-[11.5px] text-ink-mid transition-colors duration-150 hover:text-ink-hi">{t.trackers.length} tracker(s) — show</summary>
              <div className="mt-2 flex flex-col gap-1">
                {t.trackers.map((tr) => (
                  <span key={tr} className="break-all font-mono text-[10.5px] text-ink-mid">{tr}</span>
                ))}
              </div>
            </details>
          </InfoRow>
        )}
      </div>

      {/* Peers & seeders */}
      <div className="mt-5">
        <div className="mb-2.5 flex flex-wrap items-start justify-between gap-2">
          <div>
            <div className="section-label flex items-center gap-2">
              <Users size={13} strokeWidth={1.5} className="text-accent" /> Peers &amp; seeders ({t.connectedPeers.length} live)
            </div>
            <div className="mt-1.5 text-[10.5px] text-ink-low">
              {publicPeers} public IP{publicPeers === 1 ? "" : "s"}{locatedPeers > 0 ? ` · ${locatedPeers} located` : ""}
            </div>
          </div>
          <button
            type="button"
            className="btn-secondary btn-sm shrink-0"
            onClick={locatePeers}
            disabled={locating || publicPeers === 0}
            title="Look up approximate country, city and ISP for public peer IPs"
          >
            {locating ? <Loader2 size={13} className="animate-spin" /> : <MapPin size={13} strokeWidth={1.5} />}
            {locating ? "Locating…" : locatedPeers > 0 ? "Refresh locations" : "Locate IPs & regions"}
          </button>
        </div>

        {t.connectedPeers.length === 0 ? (
          <div className="rounded-[3px] border border-dashed border-line px-4 py-4 text-center text-[11px] text-ink-low">
            No live peer connections right now.
          </div>
        ) : (
          <div className="overflow-hidden rounded-[3px] border border-line">
            <div className="grid grid-cols-[minmax(0,1.2fr)_minmax(0,1.6fr)_auto] items-center gap-3 border-b border-line bg-field px-3 py-2 text-[10px] font-medium uppercase tracking-[0.1em] text-ink-low">
              <span>IP address</span>
              <span>Region / ISP</span>
              <span className="text-right">Link</span>
            </div>
            <div className="max-h-[200px] overflow-y-auto">
              {t.connectedPeers.map((p) => (
                <div key={p.address} className="grid grid-cols-[minmax(0,1.2fr)_minmax(0,1.6fr)_auto] items-center gap-3 border-b border-line px-3 py-2.5 last:border-b-0">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <button
                        type="button"
                        className="truncate font-mono text-[11px] font-medium text-ink-hi transition-colors duration-150 hover:text-accent selectable"
                        title={`Copy ${p.address}`}
                        onClick={() => copy(p.ip, "Peer IP")}
                      >
                        {p.ip}
                      </button>
                      <span className="shrink-0 font-mono text-[10px] text-ink-low">:{p.port}</span>
                      {p.private && <span className="badge badge-neutral shrink-0 px-1.5 py-0 text-[9px]">LAN</span>}
                    </div>
                    <div className="mt-1 truncate text-[10px] text-ink-low">{p.client ?? "Unknown client"}</div>
                  </div>
                  <div className="min-w-0">
                    {p.private ? (
                      <span className="text-[11px] text-ink-mid">Local network</span>
                    ) : p.located && (p.country || p.countryCode) ? (
                      <>
                        <div className="flex items-center gap-1.5">
                          {p.countryCode && (
                            <span className="shrink-0 rounded-[3px] border border-accent/30 bg-accent-soft px-1.5 py-px font-mono text-[10px] font-medium text-accent">
                              {p.countryCode}
                            </span>
                          )}
                          <span className="truncate text-[11px] font-medium text-ink-hi">{p.country ?? "Unknown"}</span>
                          {p.lat !== null && p.lon !== null && (
                            <button
                              type="button"
                              onClick={() => openPeerMap(p)}
                              className="ml-auto inline-flex shrink-0 items-center gap-1 rounded-[3px] border border-line bg-field px-1.5 py-0.5 text-[10px] font-medium text-ink-mid transition-colors duration-150 hover:border-accent/45 hover:bg-accent-soft hover:text-accent"
                              title={`Open Google Maps at ${p.lat.toFixed(4)}, ${p.lon.toFixed(4)}`}
                              aria-label={`Open ${p.ip} location in Google Maps`}
                            >
                              <MapPin size={10} strokeWidth={1.5} /> Map
                            </button>
                          )}
                        </div>
                        <div className="mt-1 truncate text-[10px] text-ink-low" title={[p.region, p.city, p.isp].filter(Boolean).join(" · ")}>
                          {[p.region, p.city].filter(Boolean).join(", ") || "—"}
                          {p.isp ? ` · ${p.isp}` : ""}
                        </div>
                      </>
                    ) : p.located ? (
                      <span className="text-[11px] text-ink-low">Not located</span>
                    ) : (
                      <span className="text-[11px] text-ink-low">Press “Locate IPs &amp; regions”</span>
                    )}
                  </div>
                  <div className="flex items-center justify-end gap-1.5">
                    <span className="badge badge-neutral uppercase">{p.connection ?? "p2p"}</span>
                    <span className="badge badge-neutral">{p.direction === "incoming" ? "In" : "Out"}</span>
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}
        <div className="hint">Click an IP to copy it. Location lookup sends public IPs to ip-api.com (approximate); Map opens a Google Maps pin. LAN addresses are never sent.</div>
      </div>

      {/* Files */}
      <div className="mt-5">
        <div className="mb-2.5 flex flex-wrap items-center justify-between gap-2">
          <div className="section-label">Files ({t.files.length})</div>
          {t.files.length > 0 && t.status !== "metadata" && (
            <div className="flex items-center gap-1.5">
              <button type="button" className="btn-ghost btn-sm" onClick={() => setSelection(t.files.map((f) => f.index))}>All</button>
              <button type="button" className="btn-ghost btn-sm" onClick={() => setSelection([])}>None</button>
              <button type="button" className="btn-primary btn-sm" disabled={!dirty || busy || selection.length === 0} onClick={applySelection}>
                {busy ? "Applying…" : "Apply selection"}
              </button>
            </div>
          )}
        </div>
        {t.files.length === 0 ? (
          <div className="rounded-[3px] border border-dashed border-line px-4 py-5 text-center text-[11px] text-ink-low">
            {t.status === "metadata" ? "Waiting for torrent details…" : "No file list yet."}
          </div>
        ) : (
          <div className="max-h-[190px] space-y-1 overflow-y-auto pr-1">
            {t.files.map((f) => {
              const checked = currentSelected.has(f.index);
              const pct = f.size > 0 ? Math.min(100, (f.progress / f.size) * 100) : 0;
              return (
                <label
                  key={f.index}
                  className={cn(
                    "flex cursor-pointer items-center gap-3 rounded-[3px] border border-line bg-panel px-3 py-2 transition-colors duration-150 hover:border-line-strong hover:bg-raised",
                    !checked && "opacity-55"
                  )}
                >
                  <button
                    type="button"
                    role="checkbox"
                    aria-checked={checked}
                    aria-label={`Download ${f.path}`}
                    onClick={() => setSelection((prev) => (prev.includes(f.index) ? prev.filter((i) => i !== f.index) : [...prev, f.index].sort((a, b) => a - b)))}
                    className={cn(
                      "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] border transition-colors duration-150",
                      checked ? "border-accent bg-accent text-white" : "border-line-strong text-transparent"
                    )}
                  >
                    <Check size={11} strokeWidth={2.5} />
                  </button>
                  <FileTypeIcon filename={f.path} size={26} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-mono text-[11px] text-ink-hi selectable" title={f.path}>{f.path}</div>
                    <ProgressBar value={pct} status={pct >= 100 ? "completed" : t.status === "downloading" ? "downloading" : "paused"} thin className="mt-1.5" />
                  </div>
                  <span className="shrink-0 font-mono text-[10.5px] text-ink-mid tabular-nums">{formatBytes(f.size)}</span>
                </label>
              );
            })}
          </div>
        )}
      </div>
    </Modal>
  );
}

export function TorrentDetailModal() {
  const id = useAppStore((s) => s.selectedTorrentId);
  const close = useAppStore((s) => s.closeTorrentDetail);
  const torrent = useAppStore((s) => s.snapshot?.torrents.find((t) => t.id === s.selectedTorrentId));
  if (!id) return null;
  if (!torrent) {
    return (
      <Modal open onClose={close} title="Torrent not found" widthClass="max-w-md">
        <p className="text-[12.5px] text-ink-mid">This torrent was removed.</p>
      </Modal>
    );
  }
  return <TorrentDetail t={torrent} />;
}
