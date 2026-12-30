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
import { StatusPill, downloadStatusTone } from "./StatusPill";

const PRIORITIES = [
  { value: 0, label: "High" },
  { value: 1, label: "Normal" },
  { value: 2, label: "Low" },
];

function priorityClass(priority: number): string {
  if (priority <= 0) return "border-accent/35 bg-accent-soft text-accent";
  if (priority === 1) return "border-line bg-field text-ink-mid hover:border-line-strong hover:text-ink-hi";
  return "border-line bg-panel text-ink-low hover:border-line-strong hover:text-ink-hi";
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
              "flex h-4 w-4 shrink-0 items-center justify-center rounded-[3px] border transition-colors duration-150",
              selected ? "border-accent bg-accent text-white" : "border-line-strong bg-field text-transparent hover:border-accent/60"
            )}
          >
            <Check size={11} strokeWidth={2.5} />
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
              className="truncate text-left text-[13px] font-medium text-ink-hi transition-colors duration-150 hover:text-accent"
              onClick={() => openDetail(d.id, "details")}
              title={d.filename}
            >
              {d.filename}
            </button>
            <StatusPill tone={downloadStatusTone(d.status)}>{statusLabel(d.status)}</StatusPill>
          </div>

          <div className="mt-1.5 flex items-center gap-3">
            <ProgressBar value={progress} status={d.status} className="flex-1" />
            <span className="w-[46px] shrink-0 text-right font-mono text-[10.5px] text-ink-mid tabular-nums">
              {d.totalSize ? `${progress.toFixed(progress >= 100 ? 0 : 1)}%` : completed ? "100%" : "—"}
            </span>
          </div>

          <div className="mt-1.5 flex flex-wrap items-center gap-x-2 gap-y-0.5 font-mono text-[10.5px] text-ink-low">
            <span className="text-ink-mid tabular-nums">
              {formatBytes(d.downloaded)}
              {d.totalSize ? ` / ${formatBytes(d.totalSize)}` : ""}
            </span>
            <span className="text-ink-faint">·</span>
            <span className="max-w-[220px] truncate" title={d.url}>{hostOf(d.url)}</span>
            {active && (
              <>
                <span className="text-ink-faint">·</span>
                <span className="text-accent tabular-nums">{formatSpeed(d.speed)}</span>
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
                <span className="inline-flex items-center gap-1"><Gauge size={11} strokeWidth={1.5} /> {Math.round(d.speedLimit / 1024)} KB/s</span>
              </>
            )}
            {d.status === "failed" && d.error && (
              <span className="max-w-[360px] truncate text-error" title={d.error}>· {d.error}</span>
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
                  "inline-flex h-8 items-center gap-1.5 rounded-[3px] border px-2 text-[12px] font-medium transition-colors duration-150",
                  priorityClass(d.priority),
                  open && "bg-field-hover text-ink-hi"
                )}
                title="Download priority"
                aria-label={`Priority: ${priorityLabel(d.priority)}`}
              >
                <Flag size={12} strokeWidth={1.5} />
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
                    <span className={cn("flex h-3.5 w-3.5 items-center justify-center", d.priority === p.value ? "text-accent" : "text-transparent")}>
                      <Check size={12} strokeWidth={2.5} />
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
              "flex h-8 w-8 items-center justify-center rounded-[3px] border transition-colors duration-150",
              active
                ? "border-accent/35 bg-accent-soft text-accent hover:bg-accent/15"
                : completed
                  ? "border-line bg-field text-ink-mid hover:border-line-strong hover:bg-field-hover hover:text-ink-hi"
                  : "border-line bg-field text-ink-hi hover:border-accent/40 hover:bg-accent-soft hover:text-accent"
            )}
            onClick={primaryAction}
            title={active ? "Pause" : completed ? "Open folder" : "Resume"}
            aria-label={active ? "Pause download" : completed ? "Open folder" : "Resume download"}
          >
            {active ? <CirclePause size={16} strokeWidth={1.5} /> : completed ? <FolderOpen size={15} strokeWidth={1.5} /> : <CirclePlay size={16} strokeWidth={1.5} />}
          </button>

          <Dropdown
            widthClass="w-[224px]"
            button={(toggle, open) => (
              <button
                type="button"
                className={cn(
                  "icon-btn h-8 w-8 rounded-[3px] border border-line bg-field",
                  open && "bg-field-hover text-ink-hi"
                )}
                onClick={toggle}
                aria-label={`More actions for ${d.filename}`}
                title="More"
              >
                <MoreVertical size={15} strokeWidth={1.5} />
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
        icon={<Pencil size={16} strokeWidth={1.5} />}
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
        icon={<FolderOpen size={16} strokeWidth={1.5} />}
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
        icon={<Gauge size={16} strokeWidth={1.5} />}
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
