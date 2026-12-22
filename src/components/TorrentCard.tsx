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

function statusBadgeClass(status: string): string {
  switch (status) {
    case "downloading":
      return "badge-red";
    case "seeding":
    case "completed":
      return "badge-green";
    case "checking":
    case "metadata":
      return "badge-blue";
    case "paused":
      return "badge-amber";
    case "error":
      return "badge-red";
    default:
      return "badge-neutral";
  }
}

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
              className="truncate text-left text-[13px] font-semibold text-white transition-colors hover:text-ember-400"
              onClick={() => openDetail(t.id)}
              title={t.name}
            >
              {t.name}
            </button>
            <span className={cn("badge shrink-0", statusBadgeClass(t.status))}>{statusLabel(t.status)}</span>
            {isMagnet && (
              <span className="badge badge-neutral hidden shrink-0 xl:inline-flex">Magnet</span>
            )}
          </div>

          <div className="mt-1.5 flex items-center gap-3">
            <ProgressBar value={progress} status={t.status === "error" ? "failed" : t.status} className="flex-1" />
            <span className="w-[46px] shrink-0 text-right font-mono text-[11px] text-ink-mid tabular-nums">
              {progress.toFixed(progress >= 100 ? 0 : 1)}%
            </span>
          </div>

          <div className="mt-1 flex flex-wrap items-center gap-x-2.5 gap-y-0.5 text-[11.5px] text-ink-low">
            <span className="font-mono text-ink-mid tabular-nums">
              {formatBytes(t.downloaded)}{t.totalSize > 0 ? ` / ${formatBytes(t.totalSize)}` : ""}
            </span>
            {t.status === "metadata" ? (
              <span>· fetching torrent details…</span>
            ) : (
              <>
                <span className="inline-flex items-center gap-1 text-white" title="Seeders in the swarm">
                  <Users size={12} className="text-emerald-400" /> <b className="font-semibold">{t.seeders}</b> seeders
                </span>
                <span className="text-ink-faint">·</span>
                <span>{t.peers} peers</span>
                <span className="text-ink-faint">·</span>
                <span className="font-mono tabular-nums" title="Upload / download ratio">ratio {t.ratio.toFixed(2)}</span>
                {(t.status === "downloading" || t.status === "seeding") && (
                  <>
                    {t.status === "downloading" && (
                      <>
                        <span className="text-ink-faint">·</span>
                        <span className="inline-flex items-center gap-1 font-mono text-ember-400 tabular-nums">
                          <ArrowDown size={11} /> {formatSpeed(t.downloadSpeed)}
                        </span>
                        {t.eta !== null && <span className="text-ink-low">ETA {formatEta(t.eta)}</span>}
                      </>
                    )}
                    <span className="text-ink-faint">·</span>
                    <span className="inline-flex items-center gap-1 font-mono text-sky-400 tabular-nums">
                      <ArrowUp size={11} /> {formatSpeed(t.uploadSpeed)}
                    </span>
                  </>
                )}
              </>
            )}
            {t.status === "error" && t.error && (
              <span className="max-w-[320px] truncate text-ember-400" title={t.error}>· {t.error}</span>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            className={cn(
              "flex h-9 w-9 items-center justify-center rounded-xl border transition-all active:scale-95 disabled:opacity-35",
              working
                ? "border-ember/35 bg-ember/10 text-ember-400 hover:bg-ember/20"
                : "border-line bg-white/[0.03] text-white hover:border-ember/40 hover:bg-ember/10 hover:text-ember-400"
            )}
            onClick={toggle}
            disabled={!canToggle}
            title={failed ? "Retry torrent" : working ? "Pause torrent" : t.status === "seeding" ? "Stop seeding" : "Start torrent"}
            aria-label={failed ? "Retry torrent" : working ? "Pause torrent" : "Resume torrent"}
          >
            {failed ? <RotateCcw size={16} /> : working ? <CirclePause size={17} /> : <CirclePlay size={17} />}
          </button>

          <Dropdown
            widthClass="w-[214px]"
            button={(toggleMenu, open) => (
              <button
                type="button"
                className={cn("icon-btn h-9 w-9 rounded-xl border border-line bg-white/[0.03]", open && "bg-white/[0.08] text-white")}
                onClick={toggleMenu}
                aria-label={`More actions for ${t.name}`}
                title="More"
              >
                <MoreVertical size={16.5} />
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
