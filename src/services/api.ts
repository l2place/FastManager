import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import * as mock from "./mock";
import type {
  AddDownloadRequest,
  AddTorrentRequest,
  AppInfo,
  AppSnapshot,
  BrowserConfig,
  BrowserEvent,
  BulkResult,
  Category,
  CategoryInput,
  Download,
  DuplicateInfo,
  ExtractResult,
  HistoryEvent,
  MaintenanceReport,
  NetSample,
  NetworkDiagnostics,
  NotificationPayload,
  OpenTorrentRequest,
  PeerInfo,
  Schedule,
  ScheduleInput,
  Settings,
  Torrent,
  TorrentFile,
  TorrentView,
} from "../types";

export const isTauri =
  typeof window !== "undefined" &&
  ("__TAURI_INTERNALS__" in window || "__TAURI__" in window);

export const USE_MOCK = !isTauri && import.meta.env.VITE_MOCK === "1";

export async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (USE_MOCK) return mock.mockInvoke<T>(cmd, args);
  if (!isTauri) {
    throw new Error(
      "The FastManager backend is not reachable from a plain browser. Start the desktop app with `npm run tauri dev`."
    );
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    const message =
      typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
    throw new Error(message);
  }
}

export async function onEvent<T>(
  event: string,
  cb: (payload: T) => void
): Promise<UnlistenFn> {
  if (USE_MOCK) return mock.mockListen(event, cb);
  if (!isTauri) return () => {};
  return listen<T>(event, (e) => cb(e.payload));
}

export async function pickDirectory(title: string, defaultPath?: string): Promise<string | null> {
  if (USE_MOCK) return (await mock.mockInvoke<string | null>("pick_directory", { defaultPath })) ?? null;
  if (!isTauri) return null;
  const result = await openDialog({ directory: true, multiple: false, title, defaultPath });
  return typeof result === "string" ? result : null;
}

export async function pickFile(title: string, filters?: { name: string; extensions: string[] }[]): Promise<string | null> {
  if (USE_MOCK) return (await mock.mockInvoke<string | null>("pick_file", {})) ?? null;
  if (!isTauri) return null;
  const result = await openDialog({ directory: false, multiple: false, title, filters });
  return typeof result === "string" ? result : null;
}

export const api = {
  // Snapshot / info
  getSnapshot: () => call<AppSnapshot>("get_snapshot"),
  getSettings: () => call<Settings>("get_settings"),
  updateSettings: (settings: Settings) => call<Settings>("update_settings", { settings }),
  setProxyPassword: (password: string | null) =>
    call<Settings>("set_proxy_password", { password }),
  setQueueMode: (mode: string) => call<Settings>("set_queue_mode", { mode }),
  setMaxActiveDownloads: (max: number) => call<Settings>("set_max_active_downloads", { max }),
  setGlobalLimits: (downKbps: number, upKbps: number) =>
    call<Settings>("set_global_limits", { downKbps, upKbps }),
  getAppInfo: () => call<AppInfo>("get_app_info"),

  // Direct downloads
  addDownload: (req: AddDownloadRequest) => call<Download>("add_download", { req }),
  listDownloads: () => call<Download[]>("list_downloads"),
  getDownload: (id: string) => call<Download>("get_download", { id }),
  getDownloadLogs: (id: string) => call<HistoryEvent[]>("get_download_logs", { id }),
  getRecentEvents: (limit?: number) => call<HistoryEvent[]>("get_recent_events", { limit }),
  pauseDownload: (id: string) => call<void>("pause_download", { id }),
  resumeDownload: (id: string) => call<void>("resume_download", { id }),
  stopDownload: (id: string) => call<void>("stop_download", { id }),
  restartDownload: (id: string) => call<void>("restart_download", { id }),
  deleteDownload: (id: string, deleteFile: boolean) =>
    call<void>("delete_download", { id, deleteFile }),
  setDownloadPriority: (id: string, priority: number) =>
    call<void>("set_download_priority", { id, priority }),
  setDownloadSpeedLimit: (id: string, limitBps: number | null) =>
    call<Download>("set_download_speed_limit", { id, limitBps }),
  renameDownload: (id: string, newName: string) =>
    call<Download>("rename_download", { id, newName }),
  changeDownloadDestination: (id: string, destDir: string) =>
    call<Download>("change_download_destination", { id, destDir }),
  verifyDownload: (id: string) => call<Download>("verify_download", { id }),
  checkDuplicate: (url: string) => call<DuplicateInfo>("check_duplicate", { url }),
  bulkDownloadAction: (ids: string[], action: string) =>
    call<BulkResult>("bulk_download_action", { ids, action }),

  // Website extractor
  extractWebsiteLinks: (url: string, probe = true) =>
    call<ExtractResult>("extract_website_links", { url, probe }),
  downloadExtractedLinks: (pageUrl: string, urls: string[], destDir?: string | null) =>
    call<BulkResult>("download_extracted_links", { pageUrl, urls, destDir }),

  // Files
  extractArchive: (path: string, destDir?: string | null) =>
    call<string>("extract_archive", { path, destDir }),

  // Torrent peers
  lookupTorrentPeers: (id: string, refresh = true) =>
    call<PeerInfo[]>("lookup_torrent_peers", { id, refresh }),
  openContainingFolder: (id?: string, path?: string) =>
    call<void>("open_containing_folder", { id, path }),
  openDownloadFile: (id: string) => call<void>("open_download_file", { id }),
  openFolder: (path?: string | null) => call<void>("open_folder", { path }),
  openExternalUrl: (url: string) => call<void>("open_external_url", { url }),

  // Torrents
  addTorrent: (req: AddTorrentRequest) => call<Torrent>("add_torrent", { req }),
  takePendingTorrent: () => call<OpenTorrentRequest | null>("take_pending_torrent"),
  hideToTray: () => call<void>("hide_to_tray"),
  quitApp: () => call<void>("quit_app"),
  listTorrents: () => call<TorrentView[]>("list_torrents"),
  getTorrent: (id: string) => call<TorrentView>("get_torrent", { id }),
  pauseTorrent: (id: string) => call<void>("pause_torrent", { id }),
  resumeTorrent: (id: string) => call<void>("resume_torrent", { id }),
  retryTorrent: (id: string) => call<void>("retry_torrent", { id }),
  removeTorrent: (id: string, deleteFiles: boolean) =>
    call<void>("remove_torrent", { id, deleteFiles }),
  setTorrentFiles: (id: string, files: number[]) =>
    call<Torrent>("set_torrent_files", { id, files }),
  verifyTorrent: (id: string) => call<void>("verify_torrent", { id }),
  getTorrentFiles: (id: string) => call<TorrentFile[]>("get_torrent_files", { id }),
  openTorrentLocation: (id: string) => call<void>("open_torrent_location", { id }),

  // Categories
  listCategories: () => call<Category[]>("list_categories"),
  createCategory: (input: CategoryInput) => call<Category>("create_category", { input }),
  updateCategory: (id: string, input: CategoryInput) =>
    call<Category>("update_category", { id, input }),
  deleteCategory: (id: string) => call<void>("delete_category", { id }),

  // Scheduler
  listSchedules: () => call<Schedule[]>("list_schedules"),
  saveSchedule: (input: ScheduleInput) => call<Schedule>("save_schedule", { input }),
  deleteSchedule: (id: string) => call<void>("delete_schedule", { id }),
  toggleSchedule: (id: string, enabled: boolean) =>
    call<Schedule>("toggle_schedule", { id, enabled }),
  armAutoShutdown: (armed: boolean) => call<boolean>("arm_auto_shutdown", { armed }),
  confirmShutdown: () => call<string>("confirm_shutdown"),
  cancelShutdown: () => call<string>("cancel_shutdown"),

  // Browser bridge
  getBrowserConfig: () => call<BrowserConfig>("get_browser_config"),
  rotateBrowserToken: () => call<BrowserConfig>("rotate_browser_token"),
  restartBrowserBridge: () => call<BrowserConfig>("restart_browser_bridge"),
  getBrowserEvents: (limit?: number) => call<BrowserEvent[]>("get_browser_events", { limit }),

  // Network
  getNetworkHistory: (limit?: number) => call<NetSample[]>("get_network_history", { limit }),
  clearNetworkStats: () => call<number>("clear_network_stats"),
  getNetworkDiagnostics: () => call<NetworkDiagnostics>("get_network_diagnostics"),

  // Maintenance
  runMaintenance: (action: string) =>
    call<MaintenanceReport>("run_maintenance", { action }),
};

export type { UnlistenFn, NotificationPayload };
