import {
  ArrowDown,
  ArrowUp,
  CirclePause,
  CirclePlay,
  Copy,
  FolderOpen,
  MoreVertical,
  RotateCcw,
  Search,
  ShieldCheck,
  Trash2,
  Users,
} from "lucide-react";
import { cn, formatBytes, formatEta, formatSpeed, statusLabel } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { TorrentView } from "../types";
import { Dropdown } from "./Dropdown";
import { FileTypeIcon } from "./FileTypeIcon";
import { ProgressBar } from "./ProgressBar";
import { StatusPill, torrentStatusTone } from "./StatusPill";

export function TorrentCard({ torrent: t }: { torrent: TorrentView }) {
  const run = useAppStore((s) => s.run);
  const pushToast = useAppStore((s) => s.pushToast);
  const openDetail = useAppStore((s) => s.openTorrentDetail);
  const askConfirm = useAppStore((s) => s.askConfirm);

  const progress = Math.min(100, Math.max(0, t.progress * 100));
  const failed = t.status === "error";
  const working = ["downloading", "seeding", "checking", "metadata"].includes(t.status) && !t.paused;
  const canToggle = t.status !== "metadata" && t.status !== "checking";
  const isMagnet = t.source === "magnet";

  const copy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast("success", `${label} copied`);
    } catch {
      pushToast("error", "Clipboard unavailable");
    }
  };

  const toggle = async () => {
    if (!canToggle) return;
    if (failed) {
      await run(async () => {
        await api.retryTorrent(t.id);
        pushToast("info", "Retrying torrent", t.name);
      }, { errorTitle: "Retry failed" });
    } else if (t.paused || t.status === "paused") {
      await run(() => api.resumeTorrent(t.id), { errorTitle: "Resume failed" });
    } else {
      await run(() => api.pauseTorrent(t.id), { errorTitle: "Pause failed" });
    }
  };

  const remove = (deleteFiles: boolean) => {
    askConfirm({
      title: deleteFiles ? "Remove torrent and delete files?" : "Remove torrent?",
      message: deleteFiles
        ? `"${t.name}" and its downloaded files will be deleted.`
        : `"${t.name}" will be removed. Downloaded files stay on disk.`,
      confirmLabel: deleteFiles ? "Delete files" : "Remove",
      danger: true,
      onConfirm: async () => {
        await run(() => api.removeTorrent(t.id, deleteFiles), {
          success: deleteFiles ? "Torrent and files removed" : "Torrent removed",
        });
      },
    });
  };

  return (
    <div className="card card-hover px-4 py-3 density-pad" data-torrent-id={t.id}>
      <div className="flex items-center gap-3">
        <button type="button" onClick={() => openDetail(t.id)} title="Inspect torrent">
          <FileTypeIcon category={isMagnet ? "magnet" : "torrent"} filename={t.name} size={38} />
        </button>

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <button
              type="button"
              className="truncate text-left text-[13px] font-medium text-ink-hi transition-colors duration-150 hover:text-accent"
              onClick={() => openDetail(t.id)}
              title={t.name}
            >
              {t.name}
            </button>
            <StatusPill tone={t.paused ? "warn" : torrentStatusTone(t.status)}>{statusLabel(t.status)}</StatusPill>
            {isMagnet && (
              <span className="badge badge-neutral hidden shrink-0 xl:inline-flex">Magnet</span>
            )}
          </div>

          <div className="mt-1.5 flex items-center gap-3">
            <ProgressBar value={progress} status={t.paused ? "paused" : t.status === "error" ? "failed" : t.status} className="flex-1" />
            <span className="w-[46px] shrink-0 text-right font-mono text-[10.5px] text-ink-mid tabular-nums">
              {progress.toFixed(progress >= 100 ? 0 : 1)}%
            </span>
          </div>

          <div className="mt-1.5 flex flex-wrap items-center gap-x-2.5 gap-y-0.5 font-mono text-[10.5px] text-ink-low">
            <span className="text-ink-mid tabular-nums">
              {formatBytes(t.downloaded)}{t.totalSize > 0 ? ` / ${formatBytes(t.totalSize)}` : ""}
            </span>
            {t.status === "metadata" ? (
              <span>· fetching torrent details…</span>
            ) : (
              <>
                <span className="inline-flex items-center gap-1 text-ink-hi" title="Seeders in the swarm">
                  <Users size={11} strokeWidth={1.5} className="text-ok" /> <b className="font-medium">{t.seeders}</b> seeders
                </span>
                <span className="text-ink-faint">·</span>
                <span>{t.peers} peers</span>
                <span className="text-ink-faint">·</span>
                <span className="tabular-nums" title="Upload / download ratio">ratio {t.ratio.toFixed(2)}</span>
                {(t.status === "downloading" || t.status === "seeding") && (
                  <>
                    {t.status === "downloading" && (
                      <>
                        <span className="text-ink-faint">·</span>
                        <span className="inline-flex items-center gap-1 text-accent tabular-nums">
                          <ArrowDown size={11} strokeWidth={1.5} /> {formatSpeed(t.downloadSpeed)}
                        </span>
                        {t.eta !== null && <span>ETA {formatEta(t.eta)}</span>}
                      </>
                    )}
                    <span className="text-ink-faint">·</span>
                    <span className="inline-flex items-center gap-1 text-ink-mid tabular-nums">
                      <ArrowUp size={11} strokeWidth={1.5} className="text-ink-low" /> {formatSpeed(t.uploadSpeed)}
                    </span>
                  </>
                )}
              </>
            )}
            {t.status === "error" && t.error && (
              <span className="max-w-[320px] truncate text-error" title={t.error}>· {t.error}</span>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            className={cn(
              "flex h-8 w-8 items-center justify-center rounded-[3px] border transition-colors duration-150 disabled:pointer-events-none disabled:opacity-40",
              working
                ? "border-accent/35 bg-accent-soft text-accent hover:bg-accent/15"
                : "border-line bg-field text-ink-hi hover:border-accent/40 hover:bg-accent-soft hover:text-accent"
            )}
            onClick={toggle}
            disabled={!canToggle}
            title={failed ? "Retry torrent" : working ? "Pause torrent" : t.status === "seeding" ? "Stop seeding" : "Start torrent"}
            aria-label={failed ? "Retry torrent" : working ? "Pause torrent" : "Resume torrent"}
          >
            {failed ? <RotateCcw size={15} strokeWidth={1.5} /> : working ? <CirclePause size={16} strokeWidth={1.5} /> : <CirclePlay size={16} strokeWidth={1.5} />}
          </button>

          <Dropdown
            widthClass="w-[214px]"
            button={(toggleMenu, open) => (
              <button
                type="button"
                className={cn(
                  "icon-btn h-8 w-8 rounded-[3px] border border-line bg-field",
                  open && "bg-field-hover text-ink-hi"
                )}
                onClick={toggleMenu}
                aria-label={`More actions for ${t.name}`}
                title="More"
              >
                <MoreVertical size={15} strokeWidth={1.5} />
              </button>
            )}
          >
            {(close) => (
              <div>
                <button type="button" className="menu-item" onClick={() => { close(); openDetail(t.id); }}>
                  <Search size={14} /> Details, peers &amp; files
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); run(() => api.openTorrentLocation(t.id), { errorTitle: "Could not open folder" }); }}>
                  <FolderOpen size={14} /> Open folder
                </button>
                {t.magnet && (
                  <button type="button" className="menu-item" onClick={() => { close(); copy(t.magnet!, "Magnet link"); }}>
                    <Copy size={14} /> Copy magnet link
                  </button>
                )}
                <button type="button" className="menu-item" onClick={() => { close(); copy(t.infoHash, "Info hash"); }}>
                  <Copy size={14} /> Copy info hash
                </button>
                <div className="menu-sep" />
                <button
                  type="button"
                  className="menu-item"
                  disabled={t.status === "metadata"}
                  onClick={() => {
                    close();
                    run(() => api.verifyTorrent(t.id), { success: "Verifying pieces", errorTitle: "Verification failed" });
                  }}
                >
                  <ShieldCheck size={14} /> Verify pieces
                </button>
                <div className="menu-sep" />
                <button type="button" className="menu-item danger" onClick={() => { close(); remove(false); }}>
                  <Trash2 size={14} /> Remove torrent
                </button>
                <button type="button" className="menu-item danger" onClick={() => { close(); remove(true); }}>
                  <Trash2 size={14} /> Remove + delete files
                </button>
              </div>
            )}
          </Dropdown>
        </div>
      </div>
    </div>
  );
}
