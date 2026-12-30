import { ArrowDown, CheckCircle2, Download, Magnet, Plus, Users } from "lucide-react";
import { useMemo } from "react";
import { DownloadCard } from "../components/DownloadCard";
import { EmptyState } from "../components/EmptyState";
import { StatCard } from "../components/StatCard";
import { TorrentCard } from "../components/TorrentCard";
import { formatBytes, formatSpeed } from "../lib/format";
import { useAppStore } from "../stores/appStore";

export function Home() {
  const snapshot = useAppStore((s) => s.snapshot);
  const setView = useAppStore((s) => s.setView);
  const openAdd = useAppStore((s) => s.openAdd);

  const stats = snapshot?.stats;
  const downloads = snapshot?.downloads ?? [];
  const torrents = snapshot?.torrents ?? [];

  const runningDownloads = useMemo(
    () =>
      downloads
        .filter((d) => ["downloading", "queued", "paused", "stopped"].includes(d.status))
        .sort((a, b) => {
          const rank = (s: string) => (s === "downloading" ? 0 : s === "queued" ? 1 : 2);
          return rank(a.status) - rank(b.status);
        })
        .slice(0, 5),
    [downloads]
  );

  const shownTorrents = useMemo(
    () =>
      [...torrents]
        .sort((a, b) => {
          const rank = (t: (typeof torrents)[number]) =>
            !t.paused && t.status === "seeding" ? 0 : !t.paused && t.status !== "paused" ? 1 : 2;
          return rank(a) - rank(b);
        })
        .slice(0, 4),
    [torrents]
  );

  const recentDone = useMemo(
    () => downloads.filter((d) => d.status === "completed").slice(0, 3),
    [downloads]
  );

  if (!snapshot || !stats) return null;

  const activeCount = stats.activeDownloads + stats.queuedDownloads;
  const doneCount = stats.completedDownloads + stats.torrentCompleted;

  return (
    <div className="space-y-6">
      {/* Greeting */}
      <div className="flex flex-wrap items-end justify-between gap-4">
        <div>
          <h1 className="font-mono text-[18px] font-bold leading-tight text-ink-hi">Your downloads</h1>
          <p className="mt-1.5 text-[11px] text-ink-low">Add a link, paste a magnet, or pick up where you left off.</p>
        </div>
        <div className="flex items-center gap-2">
          <button type="button" className="btn-secondary" onClick={() => openAdd("torrent")}>
            <Magnet size={13} strokeWidth={1.5} /> Add magnet
          </button>
          <button type="button" className="btn-primary" onClick={() => openAdd("direct")}>
            <Plus size={14} strokeWidth={1.5} /> Add Download
          </button>
        </div>
      </div>

      {/* Summary */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatCard
          label="Active downloads"
          value={activeCount}
          sub={`${stats.queuedDownloads} queued · ${stats.pausedDownloads} paused`}
          icon={Download}
          accent
        />
        <StatCard
          label="Download speed"
          value={formatSpeed(stats.downloadSpeed)}
          sub={`Upload ${formatSpeed(stats.uploadSpeed)}`}
          icon={ArrowDown}
          accent={stats.downloadSpeed > 0}
        />
        <StatCard
          label="Seeding"
          value={stats.torrentSeeding}
          sub={`${stats.torrentSeeders} seeders · ${stats.torrentPeers} peers`}
          icon={Users}
        />
        <StatCard
          label="Completed"
          value={doneCount}
          sub={`${formatBytes(stats.totalDownloaded)} downloaded`}
          icon={CheckCircle2}
        />
      </div>

      {/* Active downloads */}
      <section>
        <div className="mb-2.5 flex items-center justify-between gap-3 border-b border-line pb-2">
          <h2 className="section-label">Active downloads</h2>
          <button type="button" className="btn-ghost btn-sm h-6 px-2" onClick={() => setView({ kind: "downloads", filter: "all" })}>
            View all
          </button>
        </div>
        {runningDownloads.length === 0 ? (
          <EmptyState
            icon={Download}
            title="No active downloads"
            description="Paste a direct link or scan a web page to add files to the queue."
            compact
            action={
              <button type="button" className="btn-primary btn-sm" onClick={() => openAdd("direct")}>
                <Plus size={13} strokeWidth={1.5} /> Add Download
              </button>
            }
          />
        ) : (
          <div className="space-y-2">
            {runningDownloads.map((d) => (
              <DownloadCard key={d.id} download={d} />
            ))}
          </div>
        )}
      </section>

      {/* Torrents */}
      <section>
        <div className="mb-2.5 flex items-center justify-between gap-3 border-b border-line pb-2">
          <h2 className="section-label">Torrents</h2>
          <button type="button" className="btn-ghost btn-sm h-6 px-2" onClick={() => setView({ kind: "torrents" })}>
            View all
          </button>
        </div>
        {shownTorrents.length === 0 ? (
          <EmptyState
            icon={Magnet}
            title="No torrents yet"
            description="Paste a magnet link on the Torrents page to start downloading and seeding."
            compact
            action={
              <button type="button" className="btn-primary btn-sm" onClick={() => openAdd("torrent")}>
                <Magnet size={13} strokeWidth={1.5} /> Add magnet
              </button>
            }
          />
        ) : (
          <div className="space-y-2">
            {shownTorrents.map((t) => (
              <TorrentCard key={t.id} torrent={t} />
            ))}
          </div>
        )}
      </section>

      {/* Recently completed */}
      {recentDone.length > 0 && (
        <section>
          <div className="mb-2.5 flex items-center justify-between gap-3 border-b border-line pb-2">
            <h2 className="section-label">Recently completed</h2>
            <button type="button" className="btn-ghost btn-sm h-6 px-2" onClick={() => setView({ kind: "downloads", filter: "completed" })}>
              View all
            </button>
          </div>
          <div className="space-y-2">
            {recentDone.map((d) => (
              <DownloadCard key={d.id} download={d} />
            ))}
          </div>
        </section>
      )}
    </div>
  );
}
