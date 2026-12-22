import {
  ArrowDown,
  ArrowUp,
  Bell,
  BellOff,
  CheckCheck,
  CircleAlert,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { cn, formatSpeed, timeAgo } from "../lib/format";
import { useAppStore } from "../stores/appStore";
import type { ViewId } from "../types";
import { Dropdown } from "./Dropdown";
import { WindowControls } from "./WindowControls";

function titleFor(view: ViewId): string {
  switch (view.kind) {
    case "home":
      return "Home";
    case "downloads":
      return "Downloads";
    case "torrents":
      return "Torrents";
    case "website":
      return "Website";
    case "settings":
      return "Settings";
  }
}

export function Topbar() {
  const view = useAppStore((s) => s.view);
  const setView = useAppStore((s) => s.setView);
  const search = useAppStore((s) => s.search);
  const setSearch = useAppStore((s) => s.setSearch);
  const notifications = useAppStore((s) => s.notifications);
  const markRead = useAppStore((s) => s.markNotificationsRead);
  const clearNotifications = useAppStore((s) => s.clearNotifications);
  const stats = useAppStore((s) => s.snapshot?.stats);
  const inputRef = useRef<HTMLInputElement | null>(null);
  const [online, setOnline] = useState(typeof navigator !== "undefined" ? navigator.onLine : true);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const typing = ["INPUT", "TEXTAREA", "SELECT"].includes((e.target as HTMLElement)?.tagName) || (e.target as HTMLElement)?.isContentEditable;
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        inputRef.current?.focus();
        inputRef.current?.select();
      } else if (e.key === "/" && !typing) {
        e.preventDefault();
        inputRef.current?.focus();
      }
    };
    const on = () => setOnline(true);
    const off = () => setOnline(false);
    window.addEventListener("keydown", onKey);
    window.addEventListener("online", on);
    window.addEventListener("offline", off);
    return () => {
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("online", on);
      window.removeEventListener("offline", off);
    };
  }, []);

  const onSearchChange = (value: string) => {
    const stays = view.kind === "downloads" || view.kind === "torrents";
    if (value && !stays) {
      setView({ kind: "downloads", filter: "all" });
    }
    setSearch(value);
  };

  const unread = notifications.filter((n) => !n.read).length;
  const down = stats?.downloadSpeed ?? 0;
  const up = stats?.uploadSpeed ?? 0;
  const active = (stats?.activeDownloads ?? 0) + (stats?.queuedDownloads ?? 0) + (stats?.torrentActive ?? 0) > 0;

  return (
    <header className="relative z-30 flex h-16 shrink-0 items-center gap-3 border-b border-line bg-noir-900/60 px-5 backdrop-blur-xl drag-region lg:px-8">
      <span className="font-display text-[16px] font-bold tracking-[-0.01em] text-white truncate">
        {titleFor(view)}
      </span>

      <div className="no-drag ml-auto flex shrink-0 items-center gap-2">
        <div className="relative hidden sm:block">
          <Search size={15} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-low" />
          <input
            ref={inputRef}
            type="text"
            value={search}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder="Search…"
            aria-label="Search downloads and torrents"
            className="h-9 w-[190px] rounded-xl border border-line bg-noir-900/70 pl-9 pr-9 text-[12.5px] text-white placeholder:text-ink-faint transition-all duration-200 focus:border-ember/55 focus:outline-none focus:ring-2 focus:ring-ember/15 md:w-[230px] xl:w-[270px]"
            spellCheck={false}
          />
          {search ? (
            <button
              type="button"
              className="absolute right-2.5 top-1/2 -translate-y-1/2 text-ink-low hover:text-white"
              onClick={() => setSearch("")}
              aria-label="Clear search"
            >
              <X size={13} />
            </button>
          ) : (
            <span className="kbd pointer-events-none absolute right-2.5 top-1/2 hidden -translate-y-1/2 xl:inline-flex">/</span>
          )}
        </div>

        <div
          className="hidden h-9 items-center gap-2.5 rounded-xl border border-line bg-noir-900/60 px-3 text-[11.5px] md:flex"
          title={online ? "Live transfer speed" : "Network offline"}
        >
          <span
            className={cn(
              "h-2 w-2 rounded-full",
              !online ? "bg-amber-400" : active ? "bg-ember shadow-[0_0_8px_rgba(239,35,60,0.9)]" : "bg-emerald-400"
            )}
          />
          <span className="flex items-center gap-1 font-mono text-white tabular-nums">
            <ArrowDown size={12} className="text-ember-400" />
            {formatSpeed(down)}
          </span>
          <span className="flex items-center gap-1 font-mono text-ink-mid tabular-nums">
            <ArrowUp size={12} className="text-sky-400" />
            {formatSpeed(up)}
          </span>
        </div>

        <Dropdown
          widthClass="w-[340px]"
          button={(toggle, open) => (
            <button
              type="button"
              className={cn("icon-btn relative h-9 w-9 rounded-xl border border-line bg-noir-900/60", open && "bg-white/[0.08] text-white")}
              onClick={() => {
                toggle();
                if (!open) markRead();
              }}
              aria-label={`Notifications${unread ? `, ${unread} unread` : ""}`}
              title="Notifications"
            >
              <Bell size={16.5} />
              {unread > 0 && (
                <span className="absolute -right-0.5 -top-0.5 flex h-4 min-w-4 items-center justify-center rounded-full bg-ember px-1 text-[9.5px] font-bold text-white">
                  {unread > 9 ? "9+" : unread}
                </span>
              )}
            </button>
          )}
        >
          {() => (
            <div>
              <div className="flex items-center justify-between px-2.5 py-2">
                <span className="text-[12px] font-semibold text-white">Notifications</span>
                <div className="flex items-center gap-1">
                  <button type="button" className="rounded-md p-1 text-ink-low hover:bg-white/[0.06] hover:text-white" onClick={markRead} title="Mark all as read">
                    <CheckCheck size={14} />
                  </button>
                  <button type="button" className="rounded-md p-1 text-ink-low hover:bg-white/[0.06] hover:text-white" onClick={clearNotifications} title="Clear all">
                    <Trash2 size={14} />
                  </button>
                </div>
              </div>
              <div className="menu-sep" />
              {notifications.length === 0 ? (
                <div className="flex flex-col items-center gap-2 px-4 py-8 text-center">
                  <BellOff size={20} className="text-ink-faint" />
                  <span className="text-[12px] text-ink-low">Nothing yet</span>
                </div>
              ) : (
                <div className="max-h-[320px] overflow-y-auto">
                  {notifications.map((n) => (
                    <div key={n.id} className="flex items-start gap-2.5 rounded-lg px-2.5 py-2 hover:bg-white/[0.04]">
                      <div
                        className={cn(
                          "mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-md",
                          n.kind === "error" || n.kind === "warning"
                            ? "bg-ember/15 text-ember-400"
                            : n.kind === "success"
                              ? "bg-emerald-400/10 text-emerald-300"
                              : "bg-sky-400/10 text-sky-300"
                        )}
                      >
                        <CircleAlert size={13} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="text-[12px] font-medium text-white">{n.title}</div>
                        <div className="mt-0.5 break-words text-[11.5px] leading-snug text-ink-mid">{n.body}</div>
                        <div className="mt-1 text-[10.5px] text-ink-faint">{timeAgo(new Date(n.ts).toISOString())}</div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </Dropdown>

        <WindowControls />
      </div>
    </header>
  );
}
