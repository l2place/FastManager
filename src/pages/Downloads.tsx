import {
  CheckSquare,
  CirclePause,
  CirclePlay,
  Download as DownloadIcon,
  Plus,
  RotateCcw,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { DownloadCard } from "../components/DownloadCard";
import { EmptyState } from "../components/EmptyState";
import { cn, formatBytes } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { Download as DownloadType } from "../types";

type SortKey = "newest" | "oldest" | "name" | "size" | "priority";

const FILTERS: { id: string; label: string }[] = [
  { id: "all", label: "All" },
  { id: "downloading", label: "Downloading" },
  { id: "completed", label: "Completed" },
  { id: "paused", label: "Paused" },
  { id: "failed", label: "Failed" },
];

const EMPTY: Record<string, { title: string; description: string }> = {
  all: { title: "No downloads yet", description: "Paste a direct link or scan a website to get started." },
  downloading: { title: "Nothing downloading", description: "New downloads and queued files show up here." },
  completed: { title: "No completed downloads", description: "Finished files appear here — open them or show the folder." },
  paused: { title: "Nothing paused", description: "Paused downloads wait here until you resume them." },
  failed: { title: "No failed downloads", description: "Failed transfers show their error here." },
};

export function Downloads() {
  const view = useAppStore((s) => s.view);
  const setView = useAppStore((s) => s.setView);
  const snapshot = useAppStore((s) => s.snapshot);
  const search = useAppStore((s) => s.search);
  const setSearch = useAppStore((s) => s.setSearch);
  const openAdd = useAppStore((s) => s.openAdd);
  const run = useAppStore((s) => s.run);
  const askConfirm = useAppStore((s) => s.askConfirm);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);

  const filter = view.kind === "downloads" ? view.filter : "all";
  const [sort, setSort] = useState<SortKey>("newest");
  const [selectionMode, setSelectionMode] = useState(false);
  const [selected, setSelected] = useState<Set<string>>(new Set());

  useEffect(() => {
    setSelected(new Set());
    setSelectionMode(false);
  }, [filter]);

  const allDownloads = snapshot?.downloads ?? [];

  const counts = useMemo(() => {
    const c: Record<string, number> = { all: allDownloads.length, downloading: 0, completed: 0, paused: 0, failed: 0 };
    for (const d of allDownloads) {
      if (d.status === "downloading" || d.status === "queued") c.downloading++;
      if (d.status === "completed") c.completed++;
      if (d.status === "paused" || d.status === "stopped") c.paused++;
      if (d.status === "failed") c.failed++;
    }
    return c;
  }, [allDownloads]);

  const items = useMemo<DownloadType[]>(() => {
    const q = search.trim().toLowerCase();
    let list = allDownloads;
    if (filter === "downloading") list = list.filter((d) => d.status === "downloading" || d.status === "queued");
    else if (filter === "completed") list = list.filter((d) => d.status === "completed");
    else if (filter === "paused") list = list.filter((d) => d.status === "paused" || d.status === "stopped");
    else if (filter === "failed") list = list.filter((d) => d.status === "failed");

    if (q) {
      list = list.filter(
        (d) =>
          d.filename.toLowerCase().includes(q) ||
          d.url.toLowerCase().includes(q) ||
          d.status.toLowerCase().includes(q)
      );
    }

    return [...list].sort((a, b) => {
      switch (sort) {
        case "oldest":
          return a.createdAt.localeCompare(b.createdAt);
        case "name":
          return a.filename.localeCompare(b.filename);
        case "size":
          return (b.totalSize ?? b.downloaded) - (a.totalSize ?? a.downloaded);
        case "priority":
          return a.priority - b.priority || b.createdAt.localeCompare(a.createdAt);
        default:
          return b.createdAt.localeCompare(a.createdAt);
      }
    });
  }, [allDownloads, filter, search, sort]);

  const totalBytes = items.reduce((a, d) => a + (d.totalSize ?? d.downloaded), 0);
  const selectedIds = useMemo(() => Array.from(selected).filter((id) => items.some((d) => d.id === id)), [selected, items]);

  const toggleSelect = (id: string) => {
    setSelected((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const clearSelection = () => {
    setSelected(new Set());
    setSelectionMode(false);
  };

  const bulk = async (action: string, label: string) => {
    if (selectedIds.length === 0) return;
    const ok = await run(() => api.bulkDownloadAction(selectedIds, action), { success: label });
    if (ok) {
      clearSelection();
      await refreshSnapshot();
    }
  };

  const bulkDelete = (withFile: boolean) => {
    if (selectedIds.length === 0) return;
    askConfirm({
      title: withFile ? `Delete ${selectedIds.length} download(s) and files?` : `Remove ${selectedIds.length} download(s)?`,
      message: withFile ? "Selected downloads and their files will be permanently deleted." : "Selected downloads will be removed from the list. Files stay on disk.",
      confirmLabel: withFile ? "Delete files" : "Remove",
      danger: true,
      onConfirm: () => bulk(withFile ? "delete_with_file" : "delete", withFile ? "Deleted" : "Removed"),
    });
  };

  const empty = EMPTY[filter] ?? EMPTY.all;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <div>
          <h1 className="font-display text-[24px] font-extrabold tracking-[-0.025em] text-white">Downloads</h1>
          <p className="mt-1 text-[12.5px] text-ink-low">
            {items.length === 0 ? "No items" : `${items.length} item${items.length === 1 ? "" : "s"}${totalBytes > 0 ? ` · ${formatBytes(totalBytes)}` : ""}`}
            {search ? ` · “${search}”` : ""}
          </p>
        </div>
        <button type="button" className="btn-primary" onClick={() => openAdd("direct")}>
          <Plus size={16} strokeWidth={2.6} /> Add Download
        </button>
      </div>

      {/* Filters + sort */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex flex-wrap gap-1.5">
          {FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              onClick={() => setView({ kind: "downloads", filter: f.id })}
              className={cn(
                "rounded-lg border px-3 py-1.5 text-[12px] font-semibold transition-colors",
                filter === f.id
                  ? "border-ember/45 bg-ember/15 text-white"
                  : "border-line bg-white/[0.02] text-ink-mid hover:border-line-strong hover:text-white"
              )}
            >
              {f.label}
              <span className="ml-1.5 font-mono text-[10.5px] text-ink-low">{counts[f.id] ?? 0}</span>
            </button>
          ))}
        </div>

        <div className="ml-auto flex items-center gap-2">
          {search && (
            <button type="button" className="btn-secondary btn-sm" onClick={() => setSearch("")}>
              <X size={13} /> Clear search
            </button>
          )}
          <select
            className="select h-8 w-[148px] py-0 text-[12px]"
            value={sort}
            onChange={(e) => setSort(e.target.value as SortKey)}
            aria-label="Sort downloads"
          >
            <option value="newest">Newest first</option>
            <option value="oldest">Oldest first</option>
            <option value="priority">Priority first</option>
            <option value="name">Name A–Z</option>
            <option value="size">Largest first</option>
          </select>
          {items.length > 0 && (
            <button
              type="button"
              className={cn("btn-secondary btn-sm", selectionMode && "border-ember/40 bg-ember/10 text-white")}
              onClick={() => {
                setSelectionMode((v) => !v);
                if (selectionMode) setSelected(new Set());
              }}
            >
              <CheckSquare size={14} /> {selectionMode ? "Done" : "Select"}
            </button>
          )}
        </div>
      </div>

      {/* Bulk actions */}
      {selectionMode && items.length > 0 && (
        <div className="flex flex-wrap items-center gap-2 rounded-xl border border-ember/30 bg-noir-800/90 px-3.5 py-2.5">
          <span className="text-[12px] font-semibold text-white">{selectedIds.length} selected</span>
          <button type="button" className="btn-ghost btn-sm" onClick={() => setSelected(new Set(items.map((d) => d.id)))}>
            Select all
          </button>
          <span className="mx-1 h-4 w-px bg-line" />
          <button type="button" className="btn-secondary btn-sm" disabled={selectedIds.length === 0} onClick={() => bulk("pause", "Paused")}>
            <CirclePause size={13} /> Pause
          </button>
          <button type="button" className="btn-secondary btn-sm" disabled={selectedIds.length === 0} onClick={() => bulk("resume", "Resumed")}>
            <CirclePlay size={13} /> Resume
          </button>
          <button type="button" className="btn-secondary btn-sm" disabled={selectedIds.length === 0} onClick={() => bulk("restart", "Restarted")}>
            <RotateCcw size={13} /> Restart
          </button>
          <span className="flex-1" />
          <button type="button" className="btn-danger btn-sm" disabled={selectedIds.length === 0} onClick={() => bulkDelete(false)}>
            <Trash2 size={13} /> Remove
          </button>
          <button type="button" className="btn-danger btn-sm" disabled={selectedIds.length === 0} onClick={() => bulkDelete(true)}>
            <Trash2 size={13} /> Delete + file
          </button>
          <button type="button" className="icon-btn h-7 w-7" onClick={clearSelection} aria-label="Cancel selection">
            <X size={14} />
          </button>
        </div>
      )}

      {/* List */}
      {items.length === 0 ? (
        search ? (
          <EmptyState
            icon={Search}
            title={`No matches for “${search}”`}
            description="Try part of the file name or the site address."
            action={<button type="button" className="btn-secondary" onClick={() => setSearch("")}>Clear search</button>}
          />
        ) : (
          <EmptyState
            icon={DownloadIcon}
            title={empty.title}
            description={empty.description}
            action={
              <button type="button" className="btn-primary" onClick={() => openAdd("direct")}>
                <Plus size={15} /> Add Download
              </button>
            }
          />
        )
      ) : (
        <div className="space-y-2">
          {items.map((d) => (
            <DownloadCard
              key={d.id}
              download={d}
              selected={selected.has(d.id)}
              selectionMode={selectionMode}
              onToggleSelect={toggleSelect}
            />
          ))}
        </div>
      )}
    </div>
  );
}
