import {
  CirclePause,
  CirclePlay,
  Copy,
  ExternalLink,
  FileSearch,
  FolderOpen,
  RotateCcw,
  ScrollText,
  Trash2,
} from "lucide-react";
import { useEffect, useState } from "react";
import { cn, formatBytes, formatDate, formatEta, formatSpeed, hostOf, percentOf, priorityLabel, statusLabel } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { HistoryEvent } from "../types";
import { FileTypeIcon } from "./FileTypeIcon";
import { Modal } from "./Modal";
import { ProgressBar } from "./ProgressBar";
import { StatusPill, downloadStatusTone, eventTone } from "./StatusPill";

function InfoRow({ label, children, mono }: { label: string; children: React.ReactNode; mono?: boolean }) {
  return (
    <div className="flex flex-col gap-1 border-b border-line py-2.5 last:border-b-0 sm:flex-row sm:gap-4">
      <div className="w-[136px] shrink-0 pt-0.5 text-[10.5px] font-medium uppercase leading-none tracking-[0.08em] text-ink-low">{label}</div>
      <div className={cn("min-w-0 flex-1 break-all text-[12px] text-ink-hi selectable", mono && "font-mono text-[11.5px]")}>{children}</div>
    </div>
  );
}

export function DownloadDetailModal() {
  const id = useAppStore((s) => s.selectedDownloadId);
  const tab = useAppStore((s) => s.detailTab);
  const close = useAppStore((s) => s.closeDownloadDetail);
  const openDetail = useAppStore((s) => s.openDownloadDetail);
  const download = useAppStore((s) => s.snapshot?.downloads.find((d) => d.id === s.selectedDownloadId));
  const run = useAppStore((s) => s.run);
  const pushToast = useAppStore((s) => s.pushToast);
  const askConfirm = useAppStore((s) => s.askConfirm);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);
  const [logs, setLogs] = useState<HistoryEvent[]>([]);
  const [logsLoading, setLogsLoading] = useState(false);

  useEffect(() => {
    if (!id) return;
    let cancelled = false;
    setLogsLoading(true);
    api
      .getDownloadLogs(id)
      .then((rows) => !cancelled && setLogs(rows))
      .catch(() => !cancelled && setLogs([]))
      .finally(() => !cancelled && setLogsLoading(false));
    return () => {
      cancelled = true;
    };
  }, [id, tab, download?.status]);

  if (!id) return null;
  if (!download) {
    return (
      <Modal open onClose={close} title="Download not found" widthClass="max-w-md">
        <p className="text-[12.5px] text-ink-mid">This download was removed.</p>
      </Modal>
    );
  }

  const d = download;
  const active = d.status === "downloading";
  const progress = d.totalSize && d.totalSize > 0 ? percentOf(d.downloaded, d.totalSize) : d.status === "completed" ? 100 : 0;
  const eta = active && d.totalSize && d.speed > 0 ? Math.max(0, (d.totalSize - d.downloaded) / d.speed) : null;

  const copy = async (text: string, label: string) => {
    try {
      await navigator.clipboard.writeText(text);
      pushToast("success", `${label} copied`);
    } catch {
      pushToast("error", "Clipboard unavailable");
    }
  };

  return (
    <Modal
      open
      onClose={close}
      title={d.filename}
      subtitle={
        <span className="inline-flex flex-wrap items-center gap-2">
          <span>{hostOf(d.url)}</span>
          <StatusPill tone={downloadStatusTone(d.status)}>{statusLabel(d.status)}</StatusPill>
        </span>
      }
      icon={<FileTypeIcon category={d.category} filename={d.filename} size={34} />}
      iconBare
      widthClass="max-w-2xl"
      footer={
        <div className="flex w-full flex-wrap items-center gap-2">
          {active || d.status === "queued" ? (
            <button type="button" className="btn-primary btn-sm" onClick={() => run(() => api.pauseDownload(d.id), { errorTitle: "Pause failed" })}>
              <CirclePause size={13} strokeWidth={1.5} /> Pause
            </button>
          ) : d.status !== "completed" ? (
            <button type="button" className="btn-primary btn-sm" onClick={() => run(() => api.resumeDownload(d.id), { errorTitle: "Resume failed" })}>
              <CirclePlay size={13} strokeWidth={1.5} /> Resume
            </button>
          ) : (
            <button type="button" className="btn-primary btn-sm" onClick={() => run(() => api.openDownloadFile(d.id), { errorTitle: "Could not open file" })}>
              <ExternalLink size={13} strokeWidth={1.5} /> Open file
            </button>
          )}
          <button type="button" className="btn-secondary btn-sm" onClick={() => run(() => api.restartDownload(d.id), { success: "Restarted", errorTitle: "Restart failed" })}>
            <RotateCcw size={13} strokeWidth={1.5} /> Restart
          </button>
          <button type="button" className="btn-secondary btn-sm" onClick={() => run(() => api.openContainingFolder(d.id), { errorTitle: "Could not open folder" })}>
            <FolderOpen size={13} strokeWidth={1.5} /> Folder
          </button>
          {d.status === "completed" && (
            <button
              type="button"
              className="btn-secondary btn-sm"
              onClick={() =>
                run(async () => {
                  await api.verifyDownload(d.id);
                  await refreshSnapshot();
                }, { success: "File verified", errorTitle: "Verification failed" })
              }
            >
              Verify
            </button>
          )}
          <span className="flex-1" />
          <button
            type="button"
            className="btn-danger btn-sm"
            onClick={() =>
              askConfirm({
                title: "Delete download and file?",
                message: `"${d.filename}" and its file will be permanently deleted.`,
                confirmLabel: "Delete",
                danger: true,
                onConfirm: () => run(() => api.deleteDownload(d.id, true), { success: "Deleted" }),
              })
            }
          >
            <Trash2 size={13} strokeWidth={1.5} /> Delete
          </button>
        </div>
      }
    >
      <div className="mb-4 flex gap-1.5">
        <button type="button" className="tab" data-active={tab === "details"} onClick={() => openDetail(d.id, "details")}>
          <FileSearch size={13} strokeWidth={1.5} /> Details
        </button>
        <button type="button" className="tab" data-active={tab === "logs"} onClick={() => openDetail(d.id, "logs")}>
          <ScrollText size={13} strokeWidth={1.5} /> Logs
        </button>
      </div>

      {tab === "details" ? (
        <div>
          <div className="mb-4 rounded-[3px] border border-line bg-raised p-3.5">
            <div className="flex items-center justify-between gap-3 font-mono text-[11.5px] text-ink-mid">
              <span className="tabular-nums">
                {formatBytes(d.downloaded)}{d.totalSize ? ` / ${formatBytes(d.totalSize)}` : ""}
              </span>
              <span className="font-medium text-ink-hi tabular-nums">{progress.toFixed(1)}%</span>
            </div>
            <ProgressBar value={progress} status={d.status} className="mt-2.5" />
            <div className="mt-2.5 flex flex-wrap items-center gap-x-3 gap-y-1 font-mono text-[10.5px] text-ink-low">
              {active && <span className="text-accent">{formatSpeed(d.speed)}</span>}
              {eta !== null && <span>ETA {formatEta(eta)}</span>}
              <span>Priority: {priorityLabel(d.priority)}</span>
              {d.speedLimit && d.speedLimit > 0 && <span>Limit: {Math.round(d.speedLimit / 1024)} KB/s</span>}
              <span>{d.connections} connections</span>
            </div>
            {d.error && (
              <div className="notice-error mt-2.5">{d.error}</div>
            )}
          </div>

          <div>
            <InfoRow label="Source link" mono>
              <div className="flex items-start gap-2">
                <span className="flex-1">{d.url}</span>
                <button type="button" className="icon-btn h-7 w-7 shrink-0" onClick={() => copy(d.url, "Link")} title="Copy link">
                  <Copy size={12} strokeWidth={1.5} />
                </button>
              </div>
            </InfoRow>
            {d.finalUrl && d.finalUrl !== d.url && <InfoRow label="Final link" mono>{d.finalUrl}</InfoRow>}
            <InfoRow label="Save folder" mono>{d.destDir}</InfoRow>
            <InfoRow label="File path" mono>{d.filePath}</InfoRow>
            <InfoRow label="Added">{formatDate(d.createdAt)}</InfoRow>
            <InfoRow label="Completed">{formatDate(d.completedAt)}</InfoRow>
            {d.checksum && <InfoRow label="Expected checksum" mono>{d.checksum}</InfoRow>}
            {d.sha256 && <InfoRow label="SHA-256" mono>{d.sha256}</InfoRow>}
          </div>
        </div>
      ) : (
        <div>
          {logsLoading ? (
            <div className="space-y-2">
              {Array.from({ length: 4 }).map((_, i) => (
                <div key={i} className="skeleton h-10 w-full" />
              ))}
            </div>
          ) : logs.length === 0 ? (
            <div className="py-10 text-center text-[11.5px] text-ink-low">No log entries yet.</div>
          ) : (
            <div className="space-y-1.5">
              {logs.map((log) => (
                <div key={log.id} className="flex items-start gap-3 rounded-[3px] border border-line bg-raised px-3 py-2.5">
                  <StatusPill tone={eventTone(log.event)} className="mt-0.5">{log.event}</StatusPill>
                  <div className="min-w-0 flex-1 break-words text-[11.5px] text-ink-mid selectable">{log.detail ?? "—"}</div>
                  <span className="shrink-0 font-mono text-[10px] text-ink-low">{formatDate(log.createdAt)}</span>
                </div>
              ))}
            </div>
          )}
        </div>
      )}
    </Modal>
  );
}
