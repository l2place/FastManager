import { create } from "zustand";
import { api, onEvent, USE_MOCK } from "../services/api";
import type {
  AppInfo,
  AppNotification,
  AppSnapshot,
  BrowserConfig,
  Category,
  OpenTorrentRequest,
  NotificationPayload,
  Schedule,
  Settings,
  ToastItem,
  ViewId,
  HistoryEvent,
} from "../types";

export type AddTab = "direct" | "torrent" | "website";
export type DetailTab = "details" | "logs";

export interface ConfirmOptions {
  title: string;
  message: string;
  confirmLabel?: string;
  cancelLabel?: string;
  danger?: boolean;
  onConfirm: () => unknown | Promise<unknown>;
}

interface AppStore {
  ready: boolean;
  backendError: string | null;
  fatal: string | null;
  snapshot: AppSnapshot | null;
  settings: Settings | null;
  categories: Category[];
  schedules: Schedule[];
  browserConfig: BrowserConfig | null;
  appInfo: AppInfo | null;
  notifications: AppNotification[];
  toasts: ToastItem[];
  view: ViewId;
  search: string;
  addOpen: boolean;
  addTab: AddTab;
  addPresetUrl: string | null;
  addTorrentPreset: OpenTorrentRequest | null;
  selectedDownloadId: string | null;
  detailTab: DetailTab;
  selectedTorrentId: string | null;
  shutdownPrompt: { deadlineMs: number; completed: number } | null;
  confirm: ConfirmOptions | null;
  sidebarCollapsed: boolean;

  init: () => Promise<void>;
  setView: (view: ViewId) => void;
  setSearch: (q: string) => void;
  openAdd: (tab?: AddTab, url?: string | null) => void;
  openIncomingTorrent: (req: OpenTorrentRequest) => void;
  closeAdd: () => void;
  setAddTab: (tab: AddTab) => void;
  refreshSnapshot: () => Promise<void>;
  refreshMeta: () => Promise<void>;
  applySettings: (s: Settings) => void;
  pushNotification: (n: Omit<AppNotification, "id"> & { id?: string }) => void;
  markNotificationsRead: () => void;
  clearNotifications: () => void;
  pushToast: (kind: ToastItem["kind"], title: string, body?: string) => void;
  dismissToast: (id: string) => void;
  openDownloadDetail: (id: string, tab?: DetailTab) => void;
  closeDownloadDetail: () => void;
  openTorrentDetail: (id: string) => void;
  closeTorrentDetail: () => void;
  setShutdownPrompt: (p: { deadlineMs: number; completed: number } | null) => void;
  askConfirm: (opts: ConfirmOptions) => void;
  closeConfirm: () => void;
  toggleSidebar: () => void;
  run: (
    action: () => Promise<unknown>,
    opts?: { success?: string; errorTitle?: string; silent?: boolean }
  ) => Promise<boolean>;
}

let eventsBound = false;
let toastSeq = 0;
let notifSeq = 0;

/** Lightweight hash deep-links (#/downloads/all, #/settings, …). */
export function viewToHash(view: ViewId): string {
  switch (view.kind) {
    case "downloads":
      return `#/downloads/${view.filter}`;
    case "home":
      return "#/home";
    default:
      return `#/${view.kind}`;
  }
}

function parseHash(hash: string): ViewId | null {
  const clean = hash.replace(/^#\/?/, "").trim();
  if (!clean) return null;
  const [head, ...rest] = clean.split("/");
  if (head === "downloads") {
    const filter = decodeURIComponent(rest.join("/") || "all");
    return { kind: "downloads", filter: ["all", "downloading", "completed", "paused", "failed"].includes(filter) ? filter : "all" };
  }
  if (head === "home" || head === "dashboard") return { kind: "home" };
  if (["torrents", "website", "settings"].includes(head)) {
    return { kind: head } as ViewId;
  }
  // Retired pages fall back to Settings.
  if (head === "scheduler" || head === "bandwidth") return { kind: "settings" };
  return null;
}

const initialView: ViewId =
  (typeof window !== "undefined" && parseHash(window.location.hash)) || { kind: "home" };

function notificationFromEvent(e: HistoryEvent): AppNotification | null {
  if (e.event === "completed") {
    return {
      id: `ev-${e.id}`,
      kind: "success",
      title: "Download complete",
      body: e.detail ?? "Transfer finished",
      ts: Date.parse(e.createdAt) || Date.now(),
      entityId: e.downloadId,
    };
  }
  if (e.event === "failed") {
    return {
      id: `ev-${e.id}`,
      kind: "error",
      title: "Download failed",
      body: e.detail ?? "Transfer failed",
      ts: Date.parse(e.createdAt) || Date.now(),
      entityId: e.downloadId,
    };
  }
  if (e.event === "torrent-completed") {
    return {
      id: `ev-${e.id}`,
      kind: "success",
      title: "Torrent complete",
      body: e.detail ?? "Torrent finished",
      ts: Date.parse(e.createdAt) || Date.now(),
      entityId: e.torrentId,
    };
  }
  if (e.event === "schedule" || e.event === "schedule-failed") {
    return {
      id: `ev-${e.id}`,
      kind: e.event === "schedule" ? "info" : "error",
      title: e.event === "schedule" ? "Scheduled task ran" : "Scheduled task failed",
      body: e.detail ?? "",
      ts: Date.parse(e.createdAt) || Date.now(),
    };
  }
  return null;
}

export const useAppStore = create<AppStore>((set, get) => ({
  ready: false,
  backendError: null,
  fatal: null,
  snapshot: null,
  settings: null,
  categories: [],
  schedules: [],
  browserConfig: null,
  appInfo: null,
  notifications: [],
  toasts: [],
  view: initialView,
  search: "",
  addOpen: false,
  addTab: "direct",
  addPresetUrl: null,
  addTorrentPreset: null,
  selectedDownloadId: null,
  detailTab: "details",
  selectedTorrentId: null,
  shutdownPrompt: null,
  confirm: null,
  sidebarCollapsed: false,

  init: async () => {
    try {
      const [snapshot, settings, categories, schedules, browserConfig, appInfo, events] =
        await Promise.all([
          api.getSnapshot(),
          api.getSettings(),
          api.listCategories(),
          api.listSchedules(),
          api.getBrowserConfig().catch(() => null),
          api.getAppInfo().catch(() => null),
          api.getRecentEvents(40).catch(() => [] as HistoryEvent[]),
        ]);
      const seen = new Set<string>();
      const notifications: AppNotification[] = [];
      for (const e of events) {
        const n = notificationFromEvent(e);
        if (n && !seen.has(n.id)) {
          seen.add(n.id);
          notifications.push(n);
        }
      }
      set({
        ready: true,
        backendError: null,
        snapshot,
        settings,
        categories,
        schedules,
        browserConfig,
        appInfo,
        notifications: notifications.slice(0, 30),
      });

      if (!eventsBound) {
        eventsBound = true;
        // Deep links: react to manual hash edits / back-forward navigation.
        if (typeof window !== "undefined") {
          window.addEventListener("hashchange", () => {
            const next = parseHash(window.location.hash);
            if (next) set({ view: next, search: "" });
          });
        }
        await onEvent<AppSnapshot>("fm://tick", (snap) => {
          set({ snapshot: snap, backendError: null });
        });
        await onEvent<string>("fm://incoming-torrent", () => {
          get().setView({ kind: "torrents" });
          void get().refreshSnapshot();
        });
        await onEvent<NotificationPayload>("fm://notification", (p) => {
          const kind = p.kind === "error" ? "error" : p.kind === "warning" ? "warning" : p.kind === "success" ? "success" : "info";
          get().pushNotification({
            id: `n-${++notifSeq}`,
            kind,
            title: p.title,
            body: p.body,
            ts: p.ts || Date.now(),
            entityId: p.entityId,
          });
          const settings = get().settings;
          if (!settings || settings.notifications) {
            get().pushToast(kind, p.title, p.body);
          }
        });
        await onEvent<{ deadlineMs: number; completed: number }>("fm://shutdown-prompt", (p) => {
          set({ shutdownPrompt: p });
        });
        await onEvent<unknown>("fm://shutdown-cancelled", () => {
          set({ shutdownPrompt: null });
        });
        await onEvent<string>("fm://fatal", (msg) => {
          set({ fatal: String(msg) });
        });
        await onEvent<OpenTorrentRequest>("fm://open-torrent", (req) => {
          get().openIncomingTorrent(req);
          void api.takePendingTorrent().catch(() => null);
        });
        const pendingTorrent = await api.takePendingTorrent().catch(() => null);
        if (pendingTorrent) get().openIncomingTorrent(pendingTorrent);
      }
    } catch (e) {
      set({
        ready: true,
        backendError: e instanceof Error ? e.message : String(e),
      });
    }
  },

  setView: (view) => {
    set({ view, search: "" });
    try {
      if (typeof window !== "undefined") {
        window.history.replaceState(null, "", viewToHash(view));
      }
    } catch {
      // hash updates are best-effort
    }
  },
  setSearch: (q) => set({ search: q }),
  openAdd: (tab = "direct", url = null) =>
    set({ addOpen: true, addTab: tab, addPresetUrl: url, addTorrentPreset: null }),
  openIncomingTorrent: (req) =>
    set({ addOpen: true, addTab: "torrent", addPresetUrl: null, addTorrentPreset: req }),
  closeAdd: () => set({ addOpen: false, addPresetUrl: null, addTorrentPreset: null }),
  setAddTab: (tab) => set({ addTab: tab }),

  refreshSnapshot: async () => {
    try {
      const snapshot = await api.getSnapshot();
      set({ snapshot });
    } catch {
      // ticker keeps the snapshot fresh; ignore transient refresh errors
    }
  },

  refreshMeta: async () => {
    try {
      const [settings, categories, schedules, browserConfig, appInfo] = await Promise.all([
        api.getSettings(),
        api.listCategories(),
        api.listSchedules(),
        api.getBrowserConfig().catch(() => null),
        api.getAppInfo().catch(() => null),
      ]);
      set({ settings, categories, schedules, browserConfig, appInfo });
    } catch {
      // ignore
    }
  },

  applySettings: (s) => set({ settings: s }),

  pushNotification: (n) =>
    set((state) => ({
      notifications: [
        { ...n, id: n.id ?? `n-${++notifSeq}`, read: false },
        ...state.notifications,
      ].slice(0, 50),
    })),
  markNotificationsRead: () =>
    set((state) => ({
      notifications: state.notifications.map((n) => ({ ...n, read: true })),
    })),
  clearNotifications: () => set({ notifications: [] }),

  pushToast: (kind, title, body) => {
    const id = `t-${++toastSeq}`;
    set((state) => ({
      toasts: [...state.toasts.slice(-3), { id, kind, title, body }],
    }));
    setTimeout(() => {
      set((state) => ({ toasts: state.toasts.filter((t) => t.id !== id) }));
    }, 5200);
  },
  dismissToast: (id) =>
    set((state) => ({ toasts: state.toasts.filter((t) => t.id !== id) })),

  openDownloadDetail: (id, tab = "details") =>
    set({ selectedDownloadId: id, detailTab: tab, selectedTorrentId: null }),
  closeDownloadDetail: () => set({ selectedDownloadId: null }),
  openTorrentDetail: (id) => set({ selectedTorrentId: id, selectedDownloadId: null }),
  closeTorrentDetail: () => set({ selectedTorrentId: null }),

  setShutdownPrompt: (p) => set({ shutdownPrompt: p }),
  askConfirm: (opts) => set({ confirm: opts }),
  closeConfirm: () => set({ confirm: null }),
  toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),

  run: async (action, opts) => {
    try {
      await action();
      if (opts?.success) {
        get().pushToast("success", opts.success);
      }
      return true;
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      if (!opts?.silent) {
        get().pushToast("error", opts?.errorTitle ?? "Action failed", msg);
      }
      return false;
    }
  },
}));

export const MOCK_MODE = USE_MOCK;
