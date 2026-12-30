// Types mirror the Rust DTOs (serde rename_all = "camelCase").

export type DownloadStatus =
  | "queued"
  | "downloading"
  | "paused"
  | "stopped"
  | "completed"
  | "failed";

export interface Download {
  id: string;
  url: string;
  finalUrl: string | null;
  filename: string;
  destDir: string;
  filePath: string;
  tempPath: string;
  kind: string;
  status: DownloadStatus | string;
  totalSize: number | null;
  downloaded: number;
  speed: number;
  priority: number;
  category: string;
  mime: string | null;
  resumable: boolean;
  connections: number;
  segmentsJson: string | null;
  etag: string | null;
  lastModified: string | null;
  checksum: string | null;
  sha256: string | null;
  error: string | null;
  retries: number;
  maxRetries: number;
  retryInterval: number;
  speedLimit: number | null;
  createdAt: string;
  startedAt: string | null;
  completedAt: string | null;
  updatedAt: string;
  referer: string | null;
  source: string;
}

export interface AddDownloadRequest {
  url: string;
  destDir?: string | null;
  filename?: string | null;
  priority?: number | null;
  category?: string | null;
  checksum?: string | null;
  maxRetries?: number | null;
  retryInterval?: number | null;
  speedLimit?: number | null;
  connections?: number | null;
  referer?: string | null;
  source?: string | null;
  start?: boolean | null;
}

export interface DuplicateInfo {
  duplicate: boolean;
  downloadId: string | null;
  status: string | null;
  fileExists: boolean;
}

export interface TorrentFile {
  index: number;
  path: string;
  size: number;
  selected: boolean;
  progress: number;
}

export interface Torrent {
  id: string;
  name: string;
  infoHash: string;
  magnet: string | null;
  torrentFilePath: string | null;
  destDir: string;
  status: string;
  paused: boolean;
  totalSize: number;
  downloaded: number;
  uploaded: number;
  progress: number;
  ratio: number;
  filesJson: string | null;
  onlyFiles: string | null;
  trackersJson: string | null;
  addedAt: string;
  completedAt: string | null;
  seedingSince: string | null;
  error: string | null;
  source: string;
}

export interface PeerInfo {
  address: string;
  ip: string;
  port: number;
  client: string | null;
  connection: string | null;
  direction: string | null;
  private: boolean;
  located: boolean;
  country: string | null;
  countryCode: string | null;
  region: string | null;
  city: string | null;
  isp: string | null;
  lat: number | null;
  lon: number | null;
}

export interface TorrentView extends Torrent {
  downloadSpeed: number;
  uploadSpeed: number;
  seeders: number;
  peers: number;
  connections: number;
  eta: number | null;
  trackerStatus: string;
  trackers: string[];
  files: TorrentFile[];
  outputFolder: string;
  sessionId: number | null;
  connectedPeers: PeerInfo[];
}

export interface AddTorrentRequest {
  source: string;
  kind: "magnet" | "file" | "url" | "auto";
  destDir?: string | null;
  onlyFiles?: number[] | null;
  paused?: boolean | null;
  initialPeers?: string[] | null;
}

export interface ExtractedLink {
  url: string;
  filename: string;
  ext: string;
  kind: string;
  size: number | null;
  contentType: string | null;
  source: string;
  category: string;
}

export interface ExtractResult {
  pageUrl: string;
  pageTitle: string;
  links: ExtractedLink[];
  totalCandidates: number;
  duplicatesRemoved: number;
  probed: boolean;
}

export interface Category {
  id: string;
  name: string;
  extensions: string[];
  folder: string;
  icon: string;
  isBuiltin: boolean;
  sortOrder: number;
  count: number;
}

export interface CategoryInput {
  id?: string | null;
  name: string;
  extensions: string[];
  folder: string;
  icon?: string | null;
}

export interface Schedule {
  id: string;
  name: string;
  enabled: boolean;
  action: string;
  runAt: string | null;
  timeOfDay: string | null;
  days: string | null;
  downloadId: string | null;
  url: string | null;
  destDir: string | null;
  downKbps: number | null;
  upKbps: number | null;
  lastRun: string | null;
  createdAt: string;
}

export interface ScheduleInput {
  id?: string | null;
  name: string;
  enabled?: boolean | null;
  action: string;
  runAt?: string | null;
  timeOfDay?: string | null;
  days?: string | null;
  downloadId?: string | null;
  url?: string | null;
  destDir?: string | null;
  downKbps?: number | null;
  upKbps?: number | null;
}

export interface NetSample {
  ts: number;
  downSpeed: number;
  upSpeed: number;
  activeConnections: number;
}

export interface StatsSummary {
  activeDownloads: number;
  queuedDownloads: number;
  completedDownloads: number;
  pausedDownloads: number;
  failedDownloads: number;
  totalDownloaded: number;
  totalUploaded: number;
  downloadSpeed: number;
  uploadSpeed: number;
  activeConnections: number;
  torrentActive: number;
  torrentSeeding: number;
  torrentCompleted: number;
  torrentTotalSize: number;
  torrentDownloaded: number;
  torrentSeeders: number;
  torrentPeers: number;
  torrentDownloadSpeed: number;
  torrentUploadSpeed: number;
  freeDiskBytes: number;
  totalDiskBytes: number;
  shutdownArmed: boolean;
  browserRunning: boolean;
  browserPort: number;
  updatedAt: number;
}

export interface AppSnapshot {
  downloads: Download[];
  torrents: TorrentView[];
  history: NetSample[];
  stats: StatsSummary;
}

export interface HistoryEvent {
  id: number;
  downloadId: string | null;
  torrentId: string | null;
  event: string;
  detail: string | null;
  createdAt: string;
}

export interface BrowserEvent {
  id: number;
  ts: string;
  source: string;
  action: string;
  url: string | null;
  status: string;
}

export interface BrowserConfig {
  port: number;
  token: string;
  running: boolean;
  url: string;
  interceptEnabled: boolean;
  supportedExtensions: string[];
}

export interface AppInfo {
  name: string;
  version: string;
  tagline: string;
  dataDir: string;
  databasePath: string;
  databaseSize: number;
  defaultDownloadDir: string;
  defaultTorrentDir: string;
  os: string;
  arch: string;
  browserApiUrl: string;
  browserToken: string;
  browserRunning: boolean;
  torrentListenPort: number | null;
  dhtEnabled: boolean;
}

export interface MaintenanceReport {
  action: string;
  detail: string;
  freedBytes: number;
  removedRows: number;
}

export interface BulkResult {
  succeeded: string[];
  failed: [string, string][];
}

export interface NotificationPayload {
  kind: string;
  title: string;
  body: string;
  entityId: string | null;
  ts: number;
}

export interface NetworkDiagnostics {
  dnsOk: boolean;
  dnsMs: number;
  tcpOk: boolean;
  tcpMs: number;
  proxyConfigured: boolean;
  proxyReachable: boolean | null;
  ipVersion: string;
  localAddresses: string[];
  publicIp: string | null;
  error: string | null;
}

export interface Settings {
  language: string;
  launchOnStartup: boolean;
  startMinimized: boolean;
  notifications: boolean;
  defaultDownloadDir: string;

  maxActiveDownloads: number;
  maxConnectionsPerDownload: number;
  defaultPriority: number;
  retryCount: number;
  retryInterval: number;
  queueMode: "parallel" | "sequential" | string;
  autoOrganize: boolean;
  overwritePolicy: "rename" | "overwrite" | "skip" | string;
  autoExtract: boolean;
  verifyIntegrity: boolean;
  tempDir: string;
  keepTempOnFailure: boolean;

  maxPeersPerTorrent: number;
  torrentPort: number;
  enableDht: boolean;
  enablePex: boolean;
  enableHttpTrackers: boolean;
  enableUdpTrackers: boolean;
  seedAfterComplete: boolean;
  seedRatioLimit: number;
  seedTimeLimitMinutes: number;
  torrentUpLimitKbps: number;
  torrentDownLimitKbps: number;
  defaultTorrentDir: string;

  proxyMode: "off" | "http" | "socks5" | string;
  proxyHost: string;
  proxyPort: number;
  proxyUsername: string;
  connectionTimeout: number;
  ipVersion: "auto" | "ipv4" | "ipv6" | string;
  globalDownLimitKbps: number;
  globalUpLimitKbps: number;
  autoReconnect: boolean;

  browserIntegration: boolean;
  browserIntercept: boolean;
  browserSupportedExtensions: string[];
  browserPort: number;
  browserToken: string;

  theme: string;
  accentColor: string;
  animations: boolean;
  particles: boolean;
  layoutDensity: "comfortable" | "compact" | string;

  logLevel: string;
  shutdownWhenDone: boolean;
  closeBehavior: "ask" | "tray" | "quit" | string;
}

export type ViewId =
  | { kind: "home" }
  | { kind: "downloads"; filter: string }
  | { kind: "torrents" }
  | { kind: "website" }
  | { kind: "settings" };

export interface AppNotification {
  id: string;
  kind: string;
  title: string;
  body: string;
  ts: number;
  entityId?: string | null;
  read?: boolean;
}

export interface OpenTorrentRequest {
  source: string;
  kind: "file" | "magnet" | string;
  label: string;
}

export interface ToastItem {
  id: string;
  kind: "success" | "error" | "info" | "warning";
  title: string;
  body?: string;
}
