import {
  Download,
  Globe,
  House,
  Magnet,
  Plus,
  Settings as SettingsIcon,
  type LucideIcon,
} from "lucide-react";
import { useMemo } from "react";
import { useAppStore } from "../stores/appStore";
import type { ViewId } from "../types";
import { Logo } from "./Logo";

interface NavDef {
  id: string;
  label: string;
  icon: LucideIcon;
  view: ViewId;
}

function isActive(view: ViewId, target: ViewId): boolean {
  if (view.kind !== target.kind) return false;
  if (view.kind === "downloads" && target.kind === "downloads") return view.filter === target.filter;
  return true;
}

export function Sidebar() {
  const view = useAppStore((s) => s.view);
  const setView = useAppStore((s) => s.setView);
  const snapshot = useAppStore((s) => s.snapshot);
  const openAdd = useAppStore((s) => s.openAdd);

  const counts = useMemo(() => {
    const downloads = snapshot?.downloads ?? [];
    const torrents = snapshot?.torrents ?? [];
    return {
      downloads: downloads.length,
      torrents: torrents.length,
      active:
        downloads.filter((d) => ["downloading", "queued"].includes(d.status)).length +
        torrents.filter((t) => !t.paused && ["downloading", "checking", "metadata", "seeding"].includes(t.status)).length,
    };
  }, [snapshot]);

  const nav: NavDef[] = [
    { id: "home", label: "Home", icon: House, view: { kind: "home" } },
    { id: "downloads", label: "Downloads", icon: Download, view: { kind: "downloads", filter: "all" } },
    { id: "torrents", label: "Torrents", icon: Magnet, view: { kind: "torrents" } },
    { id: "website", label: "Website", icon: Globe, view: { kind: "website" } },
  ];

  const countFor = (id: string): number => {
    if (id === "downloads") return counts.downloads;
    if (id === "torrents") return counts.torrents;
    if (id === "home") return counts.active;
    return 0;
  };

  return (
    <aside className="relative z-20 flex h-full w-[220px] shrink-0 flex-col border-r border-line bg-panel">
      <div className="flex h-[54px] shrink-0 items-center px-4">
        <Logo size={28} subline={false} />
      </div>

      <div className="px-3 pb-2">
        <button type="button" className="btn-primary h-9 w-full justify-center px-3" onClick={() => openAdd("direct")}>
          <Plus size={15} strokeWidth={1.5} /> Add Download
        </button>
      </div>

      <nav className="flex-1 overflow-y-auto px-3 pt-3" aria-label="Main navigation">
        <div className="space-y-1">
          {nav.map((item) => (
            <button
              key={item.id}
              type="button"
              className="nav-item"
              data-active={isActive(view, item.view)}
              onClick={() => setView(item.view)}
            >
              <item.icon size={15} strokeWidth={1.5} />
              {item.label}
              {countFor(item.id) > 0 && <span className="nav-count">{countFor(item.id)}</span>}
            </button>
          ))}
        </div>
      </nav>

      <div className="border-t border-line px-3 py-3">
        <button
          type="button"
          className="nav-item"
          data-active={view.kind === "settings"}
          onClick={() => setView({ kind: "settings" })}
        >
          <SettingsIcon size={15} strokeWidth={1.5} />
          Settings
        </button>
      </div>
    </aside>
  );
}
