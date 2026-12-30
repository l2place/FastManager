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

function notificationTone(kind: string): string {
  if (kind === "error") return "border-error/40 bg-error/[0.08] text-error";
  if (kind === "warning") return "border-warn/40 bg-warn/[0.08] text-warn";
  if (kind === "success") return "border-ok/40 bg-ok/[0.08] text-ok";
  return "border-accent/40 bg-accent/[0.08] text-accent";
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
    <header className="relative z-30 flex h-12 shrink-0 items-center gap-3 border-b border-line bg-panel px-5 lg:px-7">
      <span className="truncate text-[15px] font-bold leading-none text-ink-hi">{titleFor(view)}</span>

      <div className="ml-auto flex shrink-0 items-center gap-2">
        <div className="relative hidden sm:block">
          <Search size={14} strokeWidth={1.5} className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-ink-low" />
          <input
            ref={inputRef}
            type="text"
            value={search}
            onChange={(e) => onSearchChange(e.target.value)}
            placeholder="Search…"
            aria-label="Search downloads and torrents"
            className="h-9 w-[196px] rounded-[3px] border border-line bg-field pl-9 pr-9 font-mono text-[13px] text-ink-hi placeholder:text-ink-low transition-colors duration-150 hover:border-line-strong hover:bg-field-hover focus:border-accent focus:bg-field-hover focus:outline-none focus:ring-1 focus:ring-accent md:w-[224px] xl:w-[260px]"
            spellCheck={false}
          />
          {search ? (
            <button
              type="button"
              className="absolute right-1.5 top-1/2 flex h-6 w-6 -translate-y-1/2 items-center justify-center rounded-[3px] text-ink-low transition-colors duration-150 hover:bg-field-hover hover:text-ink-hi"
              onClick={() => setSearch("")}
              aria-label="Clear search"
            >
              <X size={13} strokeWidth={1.5} />
            </button>
          ) : (
            <span className="kbd pointer-events-none absolute right-2 top-1/2 -translate-y-1/2">/</span>
          )}
        </div>

        <div
          className="hidden h-9 items-center gap-2.5 rounded-[3px] border border-line bg-field px-2.5 text-[11px] md:flex"
          title={online ? "Live transfer speed" : "Network offline"}
        >
          <span
            className={cn(
              "h-1.5 w-1.5 shrink-0 rounded-full",
              !online ? "bg-warn" : active ? "bg-accent" : "bg-ok"
            )}
            aria-hidden="true"
          />
          <span className="flex items-center gap-1 font-mono text-ink-hi tabular-nums">
            <ArrowDown size={12} strokeWidth={1.5} className="text-accent" />
            {formatSpeed(down)}
          </span>
          <span className="h-3 w-px bg-line" aria-hidden="true" />
          <span className="flex items-center gap-1 font-mono text-ink-mid tabular-nums">
            <ArrowUp size={12} strokeWidth={1.5} className="text-ink-low" />
            {formatSpeed(up)}
          </span>
        </div>

        <Dropdown
          widthClass="w-[340px]"
          button={(toggle, open) => (
            <button
              type="button"
              className={cn(
                "relative flex h-9 w-9 items-center justify-center rounded-[3px] border border-line bg-field text-ink-mid transition-colors duration-150 hover:bg-field-hover hover:text-ink-hi",
                open && "bg-field-hover text-ink-hi"
              )}
              onClick={() => {
                toggle();
                if (!open) markRead();
              }}
              aria-label={`Notifications${unread ? `, ${unread} unread` : ""}`}
              title="Notifications"
            >
              <Bell size={15} strokeWidth={1.5} />
              {unread > 0 && (
                <span className="absolute -right-1 -top-1 flex h-4 min-w-[16px] items-center justify-center rounded-[3px] bg-accent px-1 text-[9px] font-bold leading-none text-white">
                  {unread > 9 ? "9+" : unread}
                </span>
              )}
            </button>
          )}
        >
          {() => (
            <div>
              <div className="flex items-center justify-between px-2 py-1.5">
                <span className="text-[12px] font-medium text-ink-hi">Notifications</span>
                <div className="flex items-center gap-1">
                  <button type="button" className="icon-btn h-7 w-7" onClick={markRead} title="Mark all as read">
                    <CheckCheck size={14} strokeWidth={1.5} />
                  </button>
                  <button type="button" className="icon-btn h-7 w-7" onClick={clearNotifications} title="Clear all">
                    <Trash2 size={14} strokeWidth={1.5} />
                  </button>
                </div>
              </div>
              <div className="menu-sep" />
              {notifications.length === 0 ? (
                <div className="flex flex-col items-center gap-2 px-4 py-8 text-center">
                  <BellOff size={16} strokeWidth={1.5} className="text-ink-low" />
                  <span className="text-[11px] text-ink-low">Nothing yet</span>
                </div>
              ) : (
                <div className="max-h-[320px] space-y-0.5 overflow-y-auto">
                  {notifications.map((n) => (
                    <div key={n.id} className="flex items-start gap-2.5 rounded-[3px] px-2 py-2 transition-colors duration-150 hover:bg-field">
                      <div
                        className={cn(
                          "mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-[3px] border",
                          notificationTone(n.kind)
                        )}
                      >
                        <CircleAlert size={12} strokeWidth={1.5} />
                      </div>
                      <div className="min-w-0 flex-1">
                        <div className="text-[12px] font-medium text-ink-hi">{n.title}</div>
                        <div className="mt-0.5 break-words text-[11px] leading-snug text-ink-mid">{n.body}</div>
                        <div className="mt-1 text-[10px] text-ink-low">{timeAgo(new Date(n.ts).toISOString())}</div>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          )}
        </Dropdown>
      </div>
    </header>
  );
}
