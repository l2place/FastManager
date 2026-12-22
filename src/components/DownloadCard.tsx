import {
  Check,
  CirclePause,
  CirclePlay,
  Copy,
  ExternalLink,
  FileSearch,
  Flag,
  FolderOpen,
  Gauge,
  MoreVertical,
  Pencil,
  RotateCcw,
  ScrollText,
  ShieldCheck,
  Trash2,
} from "lucide-react";
import { useState } from "react";
import { cn, formatBytes, formatEta, formatSpeed, hostOf, percentOf, priorityLabel, statusLabel } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { Download } from "../types";
import { Dropdown } from "./Dropdown";
import { FileTypeIcon } from "./FileTypeIcon";
import { FolderField } from "./FolderField";
import { Modal } from "./Modal";
import { ProgressBar } from "./ProgressBar";

const PRIORITIES = [
  { value: 0, label: "High" },
  { value: 1, label: "Normal" },
  { value: 2, label: "Low" },
];

function statusBadgeClass(status: string): string {
  switch (status) {
    case "downloading":
      return "badge-red";
    case "queued":
      return "badge-blue";
    case "completed":
      return "badge-green";
    case "paused":
    case "stopped":
      return "badge-amber";
    case "failed":
      return "badge-red";
    default:
      return "badge-neutral";
  }
}

function priorityClass(priority: number): string {
  if (priority <= 0) return "border-ember/40 bg-ember/10 text-ember-400";
  if (priority === 1) return "border-line bg-white/[0.03] text-ink-mid hover:text-white";
  return "border-line bg-white/[0.02] text-ink-low hover:text-white";
}

interface Props {
  download: Download;
  selected?: boolean;
  selectionMode?: boolean;
  onToggleSelect?: (id: string) => void;
}

export function DownloadCard({ download: d, selected, selectionMode, onToggleSelect }: Props) {
  const run = useAppStore((s) => s.run);
  const pushToast = useAppStore((s) => s.pushToast);
  const openDetail = useAppStore((s) => s.openDownloadDetail);
  const askConfirm = useAppStore((s) => s.askConfirm);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);
  const [dialog, setDialog] = useState<"rename" | "move" | "limit" | null>(null);
  const [renameValue, setRenameValue] = useState(d.filename);
  const [moveValue, setMoveValue] = useState(d.destDir);
  const [limitValue, setLimitValue] = useState(String(d.speedLimit ? Math.round(d.speedLimit / 1024) : 0));

  const active = d.status === "downloading";
  const completed = d.status === "completed";
  const progress = d.totalSize && d.totalSize > 0 ? percentOf(d.downloaded, d.totalSize) : completed ? 100 : 0;
  const eta = active && d.totalSize && d.speed > 0 ? Math.max(0, (d.totalSize - d.downloaded) / d.speed) : null;

  const copy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast("success", `${label} copied`);
    } catch {
      pushToast("error", "Clipboard unavailable");
    }
  };

  const primaryAction = async () => {
    if (d.status === "downloading" || d.status === "queued") {
      await run(() => api.pauseDownload(d.id), { errorTitle: "Pause failed" });
    } else if (d.status === "completed") {
      await run(() => api.openContainingFolder(d.id), { errorTitle: "Could not open folder" });
    } else {
      await run(() => api.resumeDownload(d.id), { errorTitle: "Resume failed" });
    }
  };

  const setPriority = async (priority: number) => {
    await run(() => api.setDownloadPriority(d.id, priority), { errorTitle: "Could not change priority" });
    await refreshSnapshot();
  };

  const submitRename = async () => {
    const ok = await run(() => api.renameDownload(d.id, renameValue.trim()), { success: "Renamed", errorTitle: "Rename failed" });
    if (ok) setDialog(null);
  };
  const submitMove = async () => {
    const ok = await run(() => api.changeDownloadDestination(d.id, moveValue.trim()), { success: "Folder changed", errorTitle: "Move failed" });
    if (ok) setDialog(null);
  };
  const submitLimit = async () => {
    const kbps = Math.max(0, Number(limitValue) || 0);
    const ok = await run(() => api.setDownloadSpeedLimit(d.id, kbps > 0 ? kbps * 1024 : null), {
      success: kbps > 0 ? `Limit: ${kbps} KB/s` : "Speed limit removed",
      errorTitle: "Could not set limit",
    });
    if (ok) setDialog(null);
  };

  const confirmDelete = (withFile: boolean) => {
    askConfirm({
      title: withFile ? "Delete download and file?" : "Remove download?",
      message: withFile
        ? `"${d.filename}" and its file will be permanently deleted.`
        : `"${d.filename}" will be removed from the list. The file stays on disk.`,
      confirmLabel: withFile ? "Delete file" : "Remove",
      danger: true,
      onConfirm: async () => {
        await run(() => api.deleteDownload(d.id, withFile), { success: withFile ? "Download and file deleted" : "Download removed" });
      },
    });
  };

  return (
    <div className={cn("card card-hover px-4 py-3 density-pad", selected && "row-selected")} data-download-id={d.id}>
      <div className="flex items-center gap-3">
        {(selectionMode || selected) && (
          <button
            type="button"
            role="checkbox"
            aria-checked={!!selected}
            aria-label={`Select ${d.filename}`}
            onClick={() => onToggleSelect?.(d.id)}
            className={cn(
              "flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-md border transition-all",
              selected ? "border-ember bg-ember text-white" : "border-line-strong bg-white/[0.03] text-transparent hover:border-ember/60"
            )}
          >
            <Check size={12} strokeWidth={3} />
          </button>
        )}

        <button
          type="button"
          onClick={() => (completed ? run(() => api.openDownloadFile(d.id), { errorTitle: "Could not open file" }) : openDetail(d.id, "details"))}
          title={completed ? "Open file" : "Details"}
        >
          <FileTypeIcon category={d.category} filename={d.filename} size={38} />
        </button>

        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2">
            <button
              type="button"
              className="truncate text-left text-[13px] font-semibold text-white transition-colors hover:text-ember-400"
              onClick={() => openDetail(d.id, "details")}
              title={d.filename}
            >
              {d.filename}
            </button>
            <span className={cn("badge shrink-0", statusBadgeClass(d.status))}>{statusLabel(d.status)}</span>
          </div>

          <div className="mt-1.5 flex items-center gap-3">
            <ProgressBar value={progress} status={d.status} className="flex-1" />
            <span className="w-[42px] shrink-0 text-right font-mono text-[11px] text-ink-mid tabular-nums">
              {d.totalSize ? `${progress.toFixed(progress >= 100 ? 0 : 1)}%` : completed ? "100%" : "—"}
            </span>
          </div>

          <div className="mt-1 flex flex-wrap items-center gap-x-2 text-[11.5px] text-ink-low">
            <span className="font-mono text-ink-mid tabular-nums">
              {formatBytes(d.downloaded)}
              {d.totalSize ? ` / ${formatBytes(d.totalSize)}` : ""}
            </span>
            <span className="text-ink-faint">·</span>
            <span className="max-w-[220px] truncate" title={d.url}>{hostOf(d.url)}</span>
            {active && (
              <>
                <span className="text-ink-faint">·</span>
                <span className="font-mono text-ember-400 tabular-nums">{formatSpeed(d.speed)}</span>
                {eta !== null && (
                  <>
                    <span className="text-ink-faint">·</span>
                    <span>ETA {formatEta(eta)}</span>
                  </>
                )}
              </>
            )}
            {d.speedLimit && d.speedLimit > 0 && (
              <>
                <span className="text-ink-faint">·</span>
                <span className="inline-flex items-center gap-1"><Gauge size={11} /> {Math.round(d.speedLimit / 1024)} KB/s</span>
              </>
            )}
            {d.status === "failed" && d.error && (
              <span className="max-w-[360px] truncate text-ember-400" title={d.error}>· {d.error}</span>
            )}
          </div>
        </div>

        <div className="flex shrink-0 items-center gap-1">
          {/* Inline priority switch */}
          <Dropdown
            widthClass="w-[152px]"
            menuClass="min-w-0"
            button={(toggle, open) => (
              <button
                type="button"
                onClick={toggle}
                className={cn(
                  "inline-flex h-9 items-center gap-1.5 rounded-xl border px-2.5 text-[11.5px] font-semibold transition-colors",
                  priorityClass(d.priority),
                  open && "bg-white/[0.08]"
                )}
                title="Download priority"
                aria-label={`Priority: ${priorityLabel(d.priority)}`}
              >
                <Flag size={13} />
                {priorityLabel(d.priority)}
              </button>
            )}
          >
            {(close) => (
              <div>
                <div className="menu-label">Priority</div>
                {PRIORITIES.map((p) => (
                  <button
                    key={p.value}
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      close();
                      setPriority(p.value);
                    }}
                  >
                    <span className={cn("flex h-3.5 w-3.5 items-center justify-center", d.priority === p.value ? "text-ember-400" : "text-transparent")}>
                      <Check size={13} strokeWidth={3} />
                    </span>
                    {p.label}
                  </button>
                ))}
              </div>
            )}
          </Dropdown>

          <button
            type="button"
            className={cn(
              "flex h-9 w-9 items-center justify-center rounded-xl border transition-all active:scale-95",
              active
                ? "border-ember/35 bg-ember/10 text-ember-400 hover:bg-ember/20"
                : completed
                  ? "border-line bg-white/[0.03] text-ink-mid hover:border-line-strong hover:text-white"
                  : "border-line bg-white/[0.03] text-white hover:border-ember/40 hover:bg-ember/10 hover:text-ember-400"
            )}
            onClick={primaryAction}
            title={active ? "Pause" : completed ? "Open folder" : "Resume"}
            aria-label={active ? "Pause download" : completed ? "Open folder" : "Resume download"}
          >
            {active ? <CirclePause size={17} /> : completed ? <FolderOpen size={16.5} /> : <CirclePlay size={17} />}
          </button>

          <Dropdown
            widthClass="w-[224px]"
            button={(toggle, open) => (
              <button
                type="button"
                className={cn("icon-btn h-9 w-9 rounded-xl border border-line bg-white/[0.03]", open && "bg-white/[0.08] text-white")}
                onClick={toggle}
                aria-label={`More actions for ${d.filename}`}
                title="More"
              >
                <MoreVertical size={16.5} />
              </button>
            )}
          >
            {(close) => (
              <div>
                <button type="button" className="menu-item" onClick={() => { close(); openDetail(d.id, "details"); }}>
                  <FileSearch size={14} /> Details
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); openDetail(d.id, "logs"); }}>
                  <ScrollText size={14} /> Logs
                </button>
                {completed && (
                  <button type="button" className="menu-item" onClick={() => { close(); run(() => api.openDownloadFile(d.id), { errorTitle: "Could not open file" }); }}>
                    <ExternalLink size={14} /> Open file
                  </button>
                )}
                <button type="button" className="menu-item" onClick={() => { close(); run(() => api.openContainingFolder(d.id), { errorTitle: "Could not open folder" }); }}>
                  <FolderOpen size={14} /> Open folder
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); copy(d.url, "URL"); }}>
                  <Copy size={14} /> Copy URL
                </button>
                <div className="menu-sep" />
                <button type="button" className="menu-item" onClick={() => { close(); run(() => api.restartDownload(d.id), { success: "Restarted", errorTitle: "Restart failed" }); }}>
                  <RotateCcw size={14} /> Restart
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); setRenameValue(d.filename); setDialog("rename"); }}>
                  <Pencil size={14} /> Rename…
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); setMoveValue(d.destDir); setDialog("move"); }}>
                  <FolderOpen size={14} /> Change folder…
                </button>
                <button type="button" className="menu-item" onClick={() => { close(); setLimitValue(String(d.speedLimit ? Math.round(d.speedLimit / 1024) : 0)); setDialog("limit"); }}>
                  <Gauge size={14} /> Speed limit…
                </button>
                {completed && (
                  <button
                    type="button"
                    className="menu-item"
                    onClick={() => {
                      close();
                      run(async () => {
                        await api.verifyDownload(d.id);
                        await refreshSnapshot();
                      }, { success: "File verified", errorTitle: "Verification failed" });
                    }}
                  >
                    <ShieldCheck size={14} /> Verify file
                  </button>
                )}
                <div className="menu-sep" />
                <button type="button" className="menu-item danger" onClick={() => { close(); confirmDelete(false); }}>
                  <Trash2 size={14} /> Remove from list
                </button>
                <button type="button" className="menu-item danger" onClick={() => { close(); confirmDelete(true); }}>
                  <Trash2 size={14} /> Delete download + file
                </button>
              </div>
            )}
          </Dropdown>
        </div>
      </div>

      <Modal
        open={dialog === "rename"}
        onClose={() => setDialog(null)}
        title="Rename file"
        subtitle={active ? "Pause the download first." : undefined}
        icon={<Pencil size={18} />}
        widthClass="max-w-md"
        footer={
          <>
            <button type="button" className="btn-secondary" onClick={() => setDialog(null)}>Cancel</button>
            <button type="button" className="btn-primary" onClick={submitRename} disabled={!renameValue.trim()}>Save</button>
          </>
        }
      >
        <label className="label" htmlFor={`rename-${d.id}`}>File name</label>
        <input id={`rename-${d.id}`} className="input" value={renameValue} onChange={(e) => setRenameValue(e.target.value)} autoFocus />
      </Modal>

      <Modal
        open={dialog === "move"}
        onClose={() => setDialog(null)}
        title="Change folder"
        icon={<FolderOpen size={18} />}
        widthClass="max-w-lg"
        footer={
          <>
            <button type="button" className="btn-secondary" onClick={() => setDialog(null)}>Cancel</button>
            <button type="button" className="btn-primary" onClick={submitMove} disabled={!moveValue.trim()}>Move</button>
          </>
        }
      >
        <FolderField label="Destination folder" value={moveValue} onChange={setMoveValue} />
      </Modal>

      <Modal
        open={dialog === "limit"}
        onClose={() => setDialog(null)}
        title="Speed limit"
        subtitle="Applies to this download only. 0 = unlimited."
        icon={<Gauge size={18} />}
        widthClass="max-w-md"
        footer={
          <>
            <button type="button" className="btn-secondary" onClick={() => setDialog(null)}>Cancel</button>
            <button type="button" className="btn-primary" onClick={submitLimit}>Apply</button>
          </>
        }
      >
        <label className="label" htmlFor={`limit-${d.id}`}>Limit (KB/s)</label>
        <input
          id={`limit-${d.id}`}
          type="number"
          min={0}
          className="input font-mono"
          value={limitValue}
          onChange={(e) => setLimitValue(e.target.value)}
          autoFocus
        />
        <div className="hint">Current: {d.speedLimit ? `${Math.round(d.speedLimit / 1024)} KB/s` : "unlimited"}</div>
      </Modal>
    </div>
  );
}
