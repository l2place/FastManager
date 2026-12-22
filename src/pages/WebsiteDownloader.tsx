import { Check, CloudDownload, Globe, Loader2, Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import { EmptyState } from "../components/EmptyState";
import { FileTypeIcon } from "../components/FileTypeIcon";
import { FolderField } from "../components/FolderField";
import { cn, formatBytes } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { ExtractResult, ExtractedLink } from "../types";

const KIND_BADGE: Record<string, string> = {
  pdf: "badge-red",
  archive: "badge-amber",
  image: "badge-blue",
  video: "badge-red",
  audio: "badge-neutral",
  document: "badge-blue",
  software: "badge-green",
  torrent: "badge-red",
  file: "badge-neutral",
};

export function WebsiteDownloader() {
  const settings = useAppStore((s) => s.settings);
  const setView = useAppStore((s) => s.setView);
  const pushToast = useAppStore((s) => s.pushToast);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);

  const [url, setUrl] = useState("");
  const [destDir, setDestDir] = useState("");
  const [showDest, setShowDest] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [result, setResult] = useState<ExtractResult | null>(null);
  const [picked, setPicked] = useState<Set<string>>(new Set());
  const [queueing, setQueueing] = useState(false);

  const scan = async () => {
    setError(null);
    const clean = url.trim();
    if (!/^https?:\/\//i.test(clean)) {
      setError("Enter a full website URL starting with http:// or https://");
      return;
    }
    setLoading(true);
    setResult(null);
    setPicked(new Set());
    try {
      const res = await api.extractWebsiteLinks(clean, true);
      setResult(res);
      setPicked(new Set(res.links.map((l) => l.url)));
      if (res.links.length === 0) setError("No downloadable files found on that page.");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  };

  const visible = useMemo(() => {
    if (!result) return [] as ExtractedLink[];
    return result.links;
  }, [result]);

  const toggle = (u: string) => {
    setPicked((prev) => {
      const next = new Set(prev);
      if (next.has(u)) next.delete(u);
      else next.add(u);
      return next;
    });
  };

  const selectedCount = picked.size;
  const allSelected = visible.length > 0 && visible.every((l) => picked.has(l.url));

  const queueSelected = async () => {
    if (!result || selectedCount === 0) return;
    setQueueing(true);
    try {
      const urls = result.links.filter((l) => picked.has(l.url)).map((l) => l.url);
      const res = await api.downloadExtractedLinks(result.pageUrl, urls, destDir.trim() || null);
      pushToast(
        res.failed.length ? "warning" : "success",
        `${res.succeeded.length} download(s) added`,
        res.failed.length ? `${res.failed.length} failed — ${res.failed[0][1]}` : "They are waiting in Downloads."
      );
      await refreshSnapshot();
      setView({ kind: "downloads", filter: "downloading" });
    } catch (e) {
      pushToast("error", "Could not add downloads", e instanceof Error ? e.message : String(e));
    } finally {
      setQueueing(false);
    }
  };

  return (
    <div className="space-y-4">
      <div>
        <h1 className="font-display text-[24px] font-extrabold tracking-[-0.025em] text-white">Website</h1>
        <p className="mt-1 text-[12.5px] text-ink-low">Paste a page address to find links to files on it.</p>
      </div>

      <div className="card p-4">
        <div className="flex flex-col gap-2 sm:flex-row">
          <div className="relative flex-1">
            <Globe size={15} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-low" />
            <input
              className="input h-10 pl-10 font-mono text-[12.5px]"
              placeholder="https://example.com/downloads"
              value={url}
              onChange={(e) => setUrl(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && !loading) scan();
              }}
              spellCheck={false}
              aria-label="Website URL"
            />
          </div>
          <button type="button" className="btn-primary h-10 shrink-0 px-5" onClick={scan} disabled={loading}>
            {loading ? <Loader2 size={16} className="animate-spin" /> : <Search size={16} />}
            {loading ? "Scanning…" : "Find files"}
          </button>
        </div>
        {error && (
          <div className="mt-3 rounded-xl border border-ember/30 bg-ember/10 px-3.5 py-2.5 text-[12px] text-ember-400">{error}</div>
        )}
      </div>

      {loading && (
        <div className="card space-y-2 p-4">
          {Array.from({ length: 5 }).map((_, i) => (
            <div key={i} className="skeleton h-11 w-full" />
          ))}
        </div>
      )}

      {!loading && !result && (
        <EmptyState
          icon={Globe}
          title="No page scanned yet"
          description="FastManager reads the page, finds PDFs, archives, media, documents and installers, then lets you pick what to download."
        />
      )}

      {result && result.links.length > 0 && (
        <div className="card overflow-hidden">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-line px-4 py-3">
            <div className="min-w-0">
              <div className="truncate text-[13px] font-semibold text-white">{result.pageTitle || result.pageUrl}</div>
              <div className="mt-0.5 text-[11.5px] text-ink-low">
                {result.links.length} file{result.links.length === 1 ? "" : "s"} found · {selectedCount} selected
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button
                type="button"
                className="btn-ghost btn-sm"
                onClick={() => setPicked(allSelected ? new Set() : new Set(result.links.map((l) => l.url)))}
              >
                {allSelected ? "Select none" : "Select all"}
              </button>
              <button type="button" className="btn-primary btn-sm" onClick={queueSelected} disabled={queueing || selectedCount === 0}>
                {queueing ? <Loader2 size={14} className="animate-spin" /> : <CloudDownload size={14} />}
                {queueing ? "Adding…" : `Download (${selectedCount})`}
              </button>
            </div>
          </div>

          <div className="max-h-[420px] overflow-y-auto">
            {visible.map((link, idx) => {
              const checked = picked.has(link.url);
              return (
                <button
                  key={link.url}
                  type="button"
                  onClick={() => toggle(link.url)}
                  className={cn(
                    "flex w-full items-center gap-3 border-b border-line/60 px-4 py-2.5 text-left transition-colors last:border-b-0 hover:bg-white/[0.04]",
                    idx % 2 === 1 && "bg-white/[0.012]"
                  )}
                >
                  <span
                    className={cn(
                      "flex h-[18px] w-[18px] shrink-0 items-center justify-center rounded-md border transition-all",
                      checked ? "border-ember bg-ember text-white" : "border-line-strong text-transparent"
                    )}
                  >
                    <Check size={12} strokeWidth={3} />
                  </span>
                  <FileTypeIcon category={link.category} filename={link.filename} size={30} />
                  <div className="min-w-0 flex-1">
                    <div className="truncate text-[12.5px] font-medium text-white" title={link.filename}>{link.filename}</div>
                    <div className="truncate font-mono text-[10.5px] text-ink-faint" title={link.url}>{link.url}</div>
                  </div>
                  <span className={cn("badge shrink-0 uppercase", KIND_BADGE[link.kind] ?? "badge-neutral")}>{link.ext || link.kind}</span>
                  <span className="w-[72px] shrink-0 text-right font-mono text-[11.5px] text-ink-mid tabular-nums">
                    {link.size ? formatBytes(link.size) : "—"}
                  </span>
                </button>
              );
            })}
          </div>

          <div className="border-t border-line px-4 py-3">
            <button
              type="button"
              className="text-[12px] font-medium text-ink-mid transition-colors hover:text-white"
              onClick={() => setShowDest((v) => !v)}
            >
              <X size={12} className={cn("mr-1 inline transition-transform", !showDest && "rotate-45")} />
              {showDest ? "Hide destination" : `Save to: ${destDir.trim() || "default folder (auto-organized)"}`}
            </button>
            {showDest && (
              <div className="mt-2.5 max-w-lg">
                <FolderField
                  value={destDir}
                  onChange={setDestDir}
                  placeholder={settings?.defaultDownloadDir ?? ""}
                  hint="Leave empty to save in the default downloads folder."
                />
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
