import { FileUp, Loader2, Magnet, Plus, Search, X } from "lucide-react";
import { useMemo, useState } from "react";
import { EmptyState } from "../components/EmptyState";
import { TorrentCard } from "../components/TorrentCard";
import { cn } from "../lib/format";
import { api, pickFile } from "../services/api";
import { useAppStore } from "../stores/appStore";

const FILTERS: { id: string; label: string }[] = [
  { id: "all", label: "All" },
  { id: "downloading", label: "Downloading" },
  { id: "seeding", label: "Seeding" },
  { id: "completed", label: "Completed" },
  { id: "paused", label: "Paused" },
];

export function Torrents() {
  const snapshot = useAppStore((s) => s.snapshot);
  const search = useAppStore((s) => s.search);
  const setSearch = useAppStore((s) => s.setSearch);
  const pushToast = useAppStore((s) => s.pushToast);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);

  const [magnet, setMagnet] = useState("");
  const [busy, setBusy] = useState<"magnet" | "file" | null>(null);
  const [filter, setFilter] = useState("all");

  const torrents = snapshot?.torrents ?? [];

  const counts = useMemo(() => {
    const c: Record<string, number> = { all: torrents.length, downloading: 0, seeding: 0, completed: 0, paused: 0 };
    for (const t of torrents) {
      if (t.paused) c.paused++;
      else if (t.status === "seeding") c.seeding++;
      else if (t.status === "downloading" || t.status === "checking" || t.status === "metadata") c.downloading++;
      if (t.completedAt) c.completed++;
    }
    return c;
  }, [torrents]);

  const items = useMemo(() => {
    const q = search.trim().toLowerCase();
    return torrents
      .filter((t) => {
        if (filter === "downloading") return !t.paused && ["downloading", "checking", "metadata"].includes(t.status);
        if (filter === "seeding") return !t.paused && t.status === "seeding";
        if (filter === "completed") return t.completedAt !== null;
        if (filter === "paused") return t.paused;
        return true;
      })
      .filter((t) => !q || t.name.toLowerCase().includes(q) || t.infoHash.toLowerCase().includes(q))
      .sort((a, b) => {
        const rank = (t: (typeof torrents)[number]) =>
          t.paused ? 2 : t.status === "seeding" ? 0 : t.status === "downloading" ? 1 : 3;
        return rank(a) - rank(b) || (Date.parse(b.addedAt) || 0) - (Date.parse(a.addedAt) || 0);
      });
  }, [torrents, filter, search]);

  const addMagnet = async () => {
    const source = magnet.trim();
    if (!source) return;
    if (!/^magnet:\?/i.test(source)) {
      pushToast("error", "That is not a magnet link", "Magnet links start with magnet:?xt=");
      return;
    }
    setBusy("magnet");
    try {
      const t = await api.addTorrent({ source, kind: "magnet", paused: false });
      pushToast("success", "Magnet added", `${t.name} — fetching torrent details…`);
      setMagnet("");
      await refreshSnapshot();
    } catch (e) {
      pushToast("error", "Could not add magnet", e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const addFile = async () => {
    const file = await pickFile("Choose a .torrent file", [{ name: "Torrent files", extensions: ["torrent"] }]);
    if (!file) return;
    setBusy("file");
    try {
      const t = await api.addTorrent({ source: file, kind: "file", paused: false });
      pushToast("success", "Torrent added", t.name);
      await refreshSnapshot();
    } catch (e) {
      pushToast("error", "Could not add torrent", e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(null);
    }
  };

  const totalSeeders = torrents.reduce((a, t) => a + (t.seeders || 0), 0);

  return (
    <div className="space-y-4">
      <div>
        <h1 className="font-display text-[24px] font-extrabold tracking-[-0.025em] text-white">Torrents</h1>
        <p className="mt-1 text-[12.5px] text-ink-low">
          {torrents.length === 0
            ? "Add a magnet link or a .torrent file to start downloading and seeding."
            : `${torrents.length} torrent${torrents.length === 1 ? "" : "s"} · ${counts.seeding} seeding · ${totalSeeders} seeders connected`}
        </p>
      </div>

      {/* Quick add magnet / file */}
      <div className="card p-4">
        <div className="flex flex-col gap-2 sm:flex-row">
          <div className="relative flex-1">
            <Magnet size={15} className="pointer-events-none absolute left-3.5 top-1/2 -translate-y-1/2 text-ink-low" />
            <input
              type="text"
              className="input h-10 pl-10 font-mono text-[12px]"
              placeholder="Paste a magnet link (magnet:?xt=urn:btih:…)"
              value={magnet}
              onChange={(e) => setMagnet(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter" && busy === null) addMagnet();
              }}
              spellCheck={false}
              aria-label="Magnet link"
            />
          </div>
          <button type="button" className="btn-primary h-10 shrink-0 px-4" onClick={addMagnet} disabled={busy !== null || !magnet.trim()}>
            {busy === "magnet" ? <Loader2 size={15} className="animate-spin" /> : <Plus size={16} />}
            Add magnet
          </button>
          <button type="button" className="btn-secondary h-10 shrink-0 px-4" onClick={addFile} disabled={busy !== null}>
            {busy === "file" ? <Loader2 size={15} className="animate-spin" /> : <FileUp size={15} />}
            .torrent file
          </button>
        </div>
        <div className="mt-2 text-[11.5px] text-ink-low">
          Magnets download and seed automatically. Folder, seeding limits and paused start are in <b>Settings</b>.
        </div>
      </div>

      {/* Filter chips */}
      <div className="flex flex-wrap items-center gap-2">
        <div className="flex flex-wrap gap-1.5">
          {FILTERS.map((f) => (
            <button
              key={f.id}
              type="button"
              onClick={() => setFilter(f.id)}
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
        {search && (
          <button type="button" className="btn-secondary btn-sm ml-auto" onClick={() => setSearch("")}>
            <X size={13} /> Clear search
          </button>
        )}
      </div>

      {items.length === 0 ? (
        search ? (
          <EmptyState
            icon={Search}
            title={`No torrents match “${search}”`}
            description="Try part of the name or the info hash."
            action={<button type="button" className="btn-secondary" onClick={() => setSearch("")}>Clear search</button>}
          />
        ) : (
          <EmptyState
            icon={Magnet}
            title={filter === "all" ? "No torrents yet" : "Nothing in this view"}
            description="Paste a magnet link above or pick a .torrent file. Seeders, peers and ratio are shown on every torrent."
            action={
              <button type="button" className="btn-secondary" onClick={() => setFilter("all")}>
                Show all torrents
              </button>
            }
          />
        )
      ) : (
        <div className="space-y-2">
          {items.map((t) => (
            <TorrentCard key={t.id} torrent={t} />
          ))}
        </div>
      )}
    </div>
  );
}
