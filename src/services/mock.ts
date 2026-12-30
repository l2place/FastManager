// Dev-only mock backend used when the UI runs in a plain browser with VITE_MOCK=1.
// The production desktop build always talks to the Rust backend through Tauri.
import type {
  AppSnapshot,
  BrowserConfig,
  BrowserEvent,
  Category,
  Download,
  NetSample,
  Settings,
  TorrentView,
  Schedule,
  HistoryEvent,
  StatsSummary,
} from "../types";

type Listener = (payload: unknown) => void;

const listeners = new Map<string, Set<Listener>>();
const now = () => new Date().toISOString();
const uid = () => Math.random().toString(36).slice(2, 10) + Date.now().toString(36);
const MB = 1024 * 1024;
const GB = 1024 * MB;

function emit(event: string, payload: unknown) {
  listeners.get(event)?.forEach((cb) => cb(payload));
}

export function mockListen<T>(event: string, cb: (payload: T) => void) {
  if (!listeners.has(event)) listeners.set(event, new Set());
  listeners.get(event)!.add(cb as Listener);
  return () => {
    listeners.get(event)?.delete(cb as Listener);
  };
}

const base = now();

let downloads: Download[] = [
  mkDownload({
    id: "dl-1",
    url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso",
    filename: "ubuntu-24.04.2-desktop-amd64.iso",
    totalSize: 5.8 * GB,
    downloaded: 2.1 * GB,
    speed: 34 * MB,
    status: "downloading",
    category: "software",
    connections: 8,
    resumable: true,
  }),
  mkDownload({
    id: "dl-2",
    url: "https://cdn.example.net/packs/studio-raw-photo-pack.zip",
    filename: "studio-raw-photo-pack.zip",
    totalSize: 1.4 * GB,
    downloaded: 640 * MB,
    speed: 11 * MB,
    status: "downloading",
    category: "archives",
    connections: 6,
    resumable: true,
  }),
  mkDownload({
    id: "dl-3",
    url: "https://files.example.org/reports/annual-report-2026.pdf",
    filename: "annual-report-2026.pdf",
    totalSize: 12 * MB,
    downloaded: 0,
    speed: 0,
    status: "queued",
    category: "documents",
    connections: 4,
    resumable: true,
  }),
  mkDownload({
    id: "dl-4",
    url: "https://docs.example.org/career/resume-final-v4.docx",
    filename: "resume-final-v4.docx",
    totalSize: 356 * 1024,
    downloaded: 356 * 1024,
    speed: 0,
    status: "completed",
    category: "documents",
    connections: 4,
    resumable: true,
    completed: true,
  }),
  mkDownload({
    id: "dl-5",
    url: "https://mirror.example.net/blender/release/Blender4.2/blender-4.2.0-windows-x64.zip",
    filename: "blender-4.2.0-windows-x64.zip",
    totalSize: 340 * MB,
    downloaded: 340 * MB,
    speed: 0,
    status: "completed",
    category: "archives",
    connections: 8,
    resumable: true,
    completed: true,
  }),
  mkDownload({
    id: "dl-6",
    url: "https://media.example.com/samples/interstellar-4k-sample.mkv",
    filename: "interstellar-4k-sample.mkv",
    totalSize: 1.2 * GB,
    downloaded: 480 * MB,
    speed: 0,
    status: "paused",
    category: "videos",
    connections: 8,
    resumable: true,
  }),
  mkDownload({
    id: "dl-7",
    url: "https://drivers.example.com/chipset/driver-package.exe",
    filename: "driver-package.exe",
    totalSize: 84 * MB,
    downloaded: 12 * MB,
    speed: 0,
    status: "failed",
    category: "software",
    connections: 4,
    resumable: false,
    error: "Server responded 503 Service Unavailable",
  }),
  mkDownload({
    id: "dl-8",
    url: "https://example.com/music/slow-dawn.flac",
    filename: "slow-dawn.flac",
    totalSize: 48 * MB,
    downloaded: 48 * MB,
    speed: 0,
    status: "completed",
    category: "music",
    connections: 4,
    resumable: true,
    completed: true,
  }),
];

function mkDownload(
  partial: Partial<Download> & { id: string; url: string; filename: string; completed?: boolean }
): Download {
  const totalSize = partial.totalSize ?? null;
  const completed = !!partial.completed;
  const { completed: _completed, ...rest } = partial;
  void _completed;
  return {
    finalUrl: partial.url,
    destDir: "C:\\Users\\laplace\\Downloads\\FastManager",
    filePath: `C:\\Users\\laplace\\Downloads\\FastManager\\${partial.filename}`,
    tempPath: `C:\\Users\\laplace\\Downloads\\FastManager\\.fm-${partial.id}.part`,
    kind: "http",
    status: "queued",
    totalSize,
    downloaded: 0,
    speed: 0,
    priority: 1,
    category: "other",
    mime: null,
    resumable: true,
    connections: 8,
    segmentsJson: null,
    etag: null,
    lastModified: null,
    checksum: null,
    sha256: null,
    error: null,
    retries: 0,
    maxRetries: 4,
    retryInterval: 3,
    speedLimit: null,
    createdAt: completed ? new Date(Date.parse(base) - 86400000).toISOString() : base,
    startedAt: completed ? base : null,
    completedAt: completed ? base : null,
    updatedAt: base,
    referer: null,
    source: "app",
    ...rest,
  } as Download;
}

let torrents: TorrentView[] = [
  mkTorrent({
    id: "tor-1",
    name: "sintel-4k-open-movie.mkv",
    infoHash: "8f3c1d9ab7e24c0fa5b6d1e9c3a27b4d6e8f0a1c",
    magnet: "magnet:?xt=urn:btih:8f3c1d9ab7e24c0fa5b6d1e9c3a27b4d6e8f0a1c&dn=sintel-4k-open-movie.mkv",
    status: "downloading",
    progress: 0.42,
    totalSize: 1.6 * GB,
    source: "magnet",
    downloadSpeed: 6.4 * MB,
    uploadSpeed: 210 * 1024,
    seeders: 22,
    peers: 15,
    connections: 19,
    connectedPeers: [
      peer({ ip: "185.220.101.34", port: 51413, client: "qBittorrent 5.0.2", connection: "tcp", direction: "outgoing", located: true, country: "Germany", countryCode: "DE", region: "Hesse", city: "Frankfurt am Main", isp: "Hetzner Online GmbH", lat: 50.1109, lon: 8.6821 }),
      peer({ ip: "89.234.157.254", port: 6881, client: "Transmission 4.0.5", connection: "utp", direction: "incoming", located: true, country: "Netherlands", countryCode: "NL", region: "North Holland", city: "Amsterdam", isp: "BIT BV", lat: 52.3676, lon: 4.9041 }),
      peer({ ip: "142.250.72.14", port: 49152, client: "libtorrent 2.0.9", connection: "tcp", direction: "outgoing", located: true, country: "United States", countryCode: "US", region: "California", city: "Mountain View", isp: "Google LLC", lat: 37.3861, lon: -122.0838 }),
      peer({ ip: "73.45.180.22", port: 51413, client: "Deluge 2.1.1", connection: "tcp", direction: "incoming", located: false }),
      peer({ ip: "192.168.1.42", port: 6881, client: "qBittorrent 5.0.2", connection: "tcp", direction: "incoming", private: true, located: true, country: "Local network", countryCode: "LAN" }),
    ],
  }),
  mkTorrent({
    id: "tor-2",
    name: "debian-13.1.0-amd64-netinst.iso",
    infoHash: "c1a4e7f29b3d8065a2f4c7e1b9d3068a5f2c4e71",
    magnet: "magnet:?xt=urn:btih:c1a4e7f29b3d8065a2f4c7e1b9d3068a5f2c4e71&dn=debian-13.1.0-amd64-netinst.iso",
    status: "seeding",
    progress: 1,
    totalSize: 690 * MB,
    source: "magnet",
    completed: true,
    downloadSpeed: 0,
    uploadSpeed: 420 * 1024,
    seeders: 14,
    peers: 6,
    connections: 9,
    connectedPeers: [
      peer({ ip: "77.91.68.12", port: 51413, client: "qBittorrent 4.6.7", connection: "tcp", direction: "incoming", located: true, country: "Romania", countryCode: "RO", region: "Bucharest", city: "Bucharest", isp: "M247 Europe SRL", lat: 44.4268, lon: 26.1025 }),
      peer({ ip: "45.83.220.10", port: 6881, client: "Tixati 3.29", connection: "utp", direction: "outgoing", located: false }),
    ],
  }),
  mkTorrent({
    id: "tor-3",
    name: "arch-linux-2026.12-x86_64.iso",
    infoHash: "5e2b9c7d1f4a8e3b6c0d2f9a7e1b4c8d3f6a9e2b",
    magnet: null,
    status: "paused",
    paused: true,
    progress: 0.18,
    totalSize: 1.3 * GB,
    source: "file",
    downloadSpeed: 0,
    uploadSpeed: 0,
    seeders: 0,
    peers: 0,
    connections: 0,
  }),
];

function mkTorrent(
  partial: Partial<TorrentView> & { id: string; name: string; completed?: boolean }
): TorrentView {
  const total = partial.totalSize ?? GB;
  const progress = partial.progress ?? 0;
  const completed = !!partial.completed;
  const { completed: _completed, ...rest } = partial;
  void _completed;
  const files = [
    { index: 0, path: `${partial.name}`, size: total, selected: true, progress: Math.round(total * progress) },
    { index: 1, path: "subtitles/english.srt", size: 84 * 1024, selected: true, progress: Math.round(84 * 1024 * progress) },
  ];
  return {
    infoHash: "",
    magnet: null,
    torrentFilePath: partial.source === "file" ? `C:\\torrents\\${partial.id}.torrent` : null,
    destDir: "C:\\Users\\laplace\\Downloads\\FastManager\\Torrents",
    status: "downloading",
    paused: false,
    totalSize: total,
    downloaded: Math.round(total * progress),
    uploaded: progress >= 1 ? Math.round(total * 0.62) : 24 * MB,
    progress,
    ratio: progress >= 1 ? 0.62 : 0.05,
    filesJson: null,
    onlyFiles: null,
    trackersJson: null,
    addedAt: base,
    completedAt: completed ? base : null,
    seedingSince: completed ? base : null,
    error: null,
    source: "magnet",
    downloadSpeed: 0,
    uploadSpeed: 0,
    seeders: 0,
    peers: 0,
    connections: 0,
    eta: partial.status === "downloading" ? 560 : null,
    trackerStatus: "3 tracker(s) · peer discovery active",
    trackers: [
      "udp://tracker.opentrackr.org:1337/announce",
      "udp://open.demonii.com:1337/announce",
      "https://tracker.example.org/announce",
    ],
    files,
    outputFolder: "C:\\Users\\laplace\\Downloads\\FastManager\\Torrents",
    sessionId: 1,
    connectedPeers: [],
    ...rest,
  } as TorrentView;
}

function peer(
  p: Partial<TorrentView["connectedPeers"][number]> & { ip: string; port: number }
): TorrentView["connectedPeers"][number] {
  const { ip, port, ...rest } = p;
  return {
    address: `${ip}:${port}`,
    ip,
    port,
    client: null,
    connection: "tcp",
    direction: "outgoing",
    private: false,
    located: false,
    country: null,
    countryCode: null,
    region: null,
    city: null,
    isp: null,
    lat: null,
    lon: null,
    ...rest,
  };
}

let settings: Settings = {
  language: "en",
  launchOnStartup: false,
  startMinimized: false,
  notifications: true,
  defaultDownloadDir: "C:\\Users\\laplace\\Downloads\\FastManager",
  maxActiveDownloads: 3,
  maxConnectionsPerDownload: 8,
  defaultPriority: 1,
  retryCount: 4,
  retryInterval: 3,
  queueMode: "parallel",
  autoOrganize: true,
  overwritePolicy: "rename",
  autoExtract: false,
  verifyIntegrity: true,
  tempDir: "",
  keepTempOnFailure: true,
  maxPeersPerTorrent: 100,
  torrentPort: 0,
  enableDht: true,
  enablePex: true,
  enableHttpTrackers: true,
  enableUdpTrackers: true,
  seedAfterComplete: true,
  seedRatioLimit: 1.5,
  seedTimeLimitMinutes: 0,
  torrentUpLimitKbps: 0,
  torrentDownLimitKbps: 0,
  defaultTorrentDir: "C:\\Users\\laplace\\Downloads\\FastManager",
  proxyMode: "off",
  proxyHost: "",
  proxyPort: 8080,
  proxyUsername: "",
  connectionTimeout: 30,
  ipVersion: "auto",
  globalDownLimitKbps: 0,
  globalUpLimitKbps: 0,
  autoReconnect: true,
  browserIntegration: true,
  browserIntercept: true,
  browserSupportedExtensions: ["zip", "rar", "7z", "pdf", "exe", "msi", "mp4", "mkv", "mp3", "torrent"],
  browserPort: 17777,
  browserToken: "c4f1a9e27b3d8065a2f4c7e1b9d3068a5f2c4e71b0d9",
  theme: "workbench",
  accentColor: "#5865F2",
  animations: true,
  particles: false,
  layoutDensity: "comfortable",
  logLevel: "info",
  shutdownWhenDone: false,
  closeBehavior: "ask",
};

let categories: Category[] = [
  ["videos", "Videos", "video", ["mp4", "mkv", "avi", "mov", "webm"]],
  ["music", "Music", "music", ["mp3", "flac", "wav", "aac", "ogg", "m4a"]],
  ["documents", "Documents", "document", ["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "txt", "epub"]],
  ["archives", "Archives", "archive", ["zip", "rar", "7z", "tar", "gz", "iso"]],
  ["software", "Software", "package", ["exe", "msi", "apk", "dmg", "deb", "rpm", "appimage"]],
  ["images", "Images", "image", ["jpg", "jpeg", "png", "gif", "webp", "svg", "avif"]],
].map(([id, name, icon, exts], i) => ({
  id: id as string,
  name: name as string,
  icon: icon as string,
  extensions: exts as string[],
  folder: name as string,
  isBuiltin: true,
  sortOrder: i,
  count: downloads.filter((d) => d.category === id).length,
}));

categories.push({
  id: "books",
  name: "Books",
  extensions: ["epub", "mobi", "azw3"],
  folder: "Books",
  icon: "folder",
  isBuiltin: false,
  sortOrder: 10,
  count: 0,
});

let schedules: Schedule[] = [
  {
    id: "sch-1",
    name: "Nightly bandwidth cap",
    enabled: true,
    action: "set_bandwidth",
    runAt: null,
    timeOfDay: "23:30",
    days: "1,2,3,4,5",
    downloadId: null,
    url: null,
    destDir: null,
    downKbps: 2048,
    upKbps: 512,
    lastRun: null,
    createdAt: base,
  },
  {
    id: "sch-2",
    name: "Pause everything at midnight",
    enabled: false,
    action: "pause_all",
    runAt: null,
    timeOfDay: "00:00",
    days: "",
    downloadId: null,
    url: null,
    destDir: null,
    downKbps: null,
    upKbps: null,
    lastRun: null,
    createdAt: base,
  },
];

let browserEvents: BrowserEvent[] = [
  { id: 1, ts: base, source: "chrome", action: "download", url: "https://releases.ubuntu.com/24.04.2/ubuntu-24.04.2-desktop-amd64.iso", status: "queued" },
  { id: 2, ts: base, source: "firefox", action: "magnet", url: "magnet:?xt=urn:btih:8f3c1d9ab7e24c0fa5b6d1e9c3a27b4d6e8f0a1c", status: "queued" },
  { id: 3, ts: base, source: "edge", action: "download", url: "https://drivers.example.com/chipset/driver-package.exe", status: "error" },
];

let history: NetSample[] = Array.from({ length: 60 }, (_, i) => {
  const t = Date.now() - (60 - i) * 1000;
  const wave = Math.sin(i / 6) * 0.35 + Math.sin(i / 2.3) * 0.12;
  return {
    ts: t,
    downSpeed: Math.max(0, Math.round((38 + wave * 22) * MB)),
    upSpeed: Math.max(0, Math.round((0.6 + Math.sin(i / 5) * 0.25) * MB)),
    activeConnections: 18 + Math.round(Math.sin(i / 4) * 4),
  };
});

let shutdownArmed = false;
let logs: Record<string, HistoryEvent[]> = {};
let logSeq = 1;
function addLog(downloadId: string | null, event: string, detail: string | null = null, torrentId: string | null = null) {
  const row: HistoryEvent = { id: logSeq++, downloadId, torrentId, event, detail, createdAt: now() };
  if (downloadId) {
    logs[downloadId] = [row, ...(logs[downloadId] ?? [])];
  }
  return row;
}

function stats(): StatsSummary {
  const active = downloads.filter((d) => d.status === "downloading");
  const down = active.reduce((a, d) => a + d.speed, 0);
  const t = torrents.find((x) => x.id === "tor-1");
  return {
    activeDownloads: active.length,
    queuedDownloads: downloads.filter((d) => d.status === "queued").length,
    completedDownloads: downloads.filter((d) => d.status === "completed").length,
    pausedDownloads: downloads.filter((d) => d.status === "paused" || d.status === "stopped").length,
    failedDownloads: downloads.filter((d) => d.status === "failed").length,
    totalDownloaded:
      downloads.reduce((a, d) => a + d.downloaded, 0) + torrents.reduce((a, x) => a + x.downloaded, 0),
    totalUploaded: torrents.reduce((a, x) => a + x.uploaded, 0),
    downloadSpeed: down + (t?.downloadSpeed ?? 0),
    uploadSpeed: torrents.reduce((a, x) => a + x.uploadSpeed, 0),
    activeConnections: history[history.length - 1]?.activeConnections ?? 0,
    torrentActive: torrents.filter((x) => !x.paused && x.status !== "completed").length,
    torrentSeeding: torrents.filter((x) => x.status === "seeding").length,
    torrentCompleted: torrents.filter((x) => x.completedAt).length,
    torrentTotalSize: torrents.reduce((a, x) => a + x.totalSize, 0),
    torrentDownloaded: torrents.reduce((a, x) => a + x.downloaded, 0),
    torrentSeeders: torrents.reduce((a, x) => a + x.seeders, 0),
    torrentPeers: torrents.reduce((a, x) => a + x.peers, 0),
    torrentDownloadSpeed: t?.downloadSpeed ?? 0,
    torrentUploadSpeed: torrents.reduce((a, x) => a + x.uploadSpeed, 0),
    freeDiskBytes: 312 * GB,
    totalDiskBytes: 1024 * GB,
    shutdownArmed,
    browserRunning: settings.browserIntegration,
    browserPort: settings.browserPort,
    updatedAt: Date.now(),
  };
}

function snapshot(): AppSnapshot {
  return {
    downloads: downloads.map((d) => ({ ...d })),
    torrents: torrents.map((t) => ({
      ...t,
      files: t.files.map((f) => ({ ...f })),
      connectedPeers: t.connectedPeers.map((p) => ({ ...p })),
    })),
    history: history.map((h) => ({ ...h })),
    stats: stats(),
  };
}

// ── Simulation tick ──
setInterval(() => {
  let changed = false;
  for (const d of downloads) {
    if (d.status === "downloading") {
      const wobble = 0.85 + Math.random() * 0.3;
      d.speed = Math.round((d.speed || 20 * MB) * wobble);
      d.downloaded += d.speed;
      d.updatedAt = now();
      if (d.totalSize && d.downloaded >= d.totalSize) {
        d.downloaded = d.totalSize;
        d.status = "completed";
        d.speed = 0;
        d.completedAt = now();
        addLog(d.id, "completed", `${d.filename} finished`);
        emit("fm://notification", {
          kind: "success",
          title: "Download complete",
          body: d.filename,
          entityId: d.id,
          ts: Date.now(),
        });
      }
      changed = true;
    } else if (d.status === "queued") {
      const active = downloads.filter((x) => x.status === "downloading").length;
      if (active < settings.maxActiveDownloads) {
        d.status = "downloading";
        d.speed = 18 * MB;
        d.startedAt = now();
        addLog(d.id, "started", "Download started");
        changed = true;
      }
    }
  }
  for (const t of torrents) {
    if (t.status === "downloading") {
      t.downloadSpeed = Math.round(t.downloadSpeed * (0.85 + Math.random() * 0.3));
      t.uploadSpeed = Math.round(t.uploadSpeed * (0.85 + Math.random() * 0.3));
      t.downloaded = Math.min(t.totalSize, t.downloaded + t.downloadSpeed);
      t.progress = t.totalSize > 0 ? t.downloaded / t.totalSize : 0;
      t.ratio = (t.uploaded + t.downloaded * 0.01) / Math.max(1, t.downloaded);
      t.seeders = Math.max(1, t.seeders + (Math.random() > 0.7 ? (Math.random() > 0.5 ? 1 : -1) : 0));
      t.peers = Math.max(1, t.peers + (Math.random() > 0.7 ? (Math.random() > 0.5 ? 1 : -1) : 0));
      t.eta = t.downloadSpeed > 0 ? Math.round((t.totalSize - t.downloaded) / t.downloadSpeed) : null;
      t.files[0].progress = t.downloaded;
      if (t.progress >= 1) {
        t.progress = 1;
        t.status = "seeding";
        t.completedAt = now();
        t.eta = null;
        addLog(null, "torrent-completed", t.name, t.id);
      }
      changed = true;
    } else if (t.status === "seeding") {
      t.uploaded += t.uploadSpeed;
      t.ratio = t.uploaded / Math.max(1, t.downloaded);
    }
  }
  // Slight jitter for paused/stopped torrent sample values.
  const s = stats();
  history.push({
    ts: Date.now(),
    downSpeed: s.downloadSpeed,
    upSpeed: s.uploadSpeed,
    activeConnections: 16 + Math.round(Math.random() * 6),
  });
  if (history.length > 120) history.shift();
  if (changed || true) emit("fm://tick", snapshot());
}, 1000);

function findDownload(id: string) {
  const d = downloads.find((x) => x.id === id);
  if (!d) throw new Error("Download not found");
  return d;
}
function findTorrent(id: string) {
  const t = torrents.find((x) => x.id === id);
  if (!t) throw new Error("Torrent not found");
  return t;
}

const wait = (ms = 140) => new Promise((r) => setTimeout(r, ms));

export async function mockInvoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  await wait(40);
  const a = (args ?? {}) as Record<string, any>;
  switch (cmd) {
    case "get_snapshot":
      return snapshot() as unknown as T;
    case "get_stats":
      return stats() as unknown as T;
    case "get_settings":
      return { ...settings } as unknown as T;
    case "update_settings": {
      settings = { ...settings, ...a.settings };
      return { ...settings } as unknown as T;
    }
    case "set_proxy_password":
      return { ...settings } as unknown as T;
    case "set_queue_mode":
      settings.queueMode = a.mode;
      return { ...settings } as unknown as T;
    case "set_max_active_downloads":
      settings.maxActiveDownloads = a.max;
      return { ...settings } as unknown as T;
    case "set_global_limits":
      settings.globalDownLimitKbps = a.downKbps;
      settings.globalUpLimitKbps = a.upKbps;
      return { ...settings } as unknown as T;
    case "get_app_info":
      return {
        name: "FastManager",
        version: "1.0.0",
        tagline: "Desktop download manager.",
        dataDir: "C:\\Users\\laplace\\AppData\\Roaming\\com.fastmanager.desktop",
        databasePath: "C:\\Users\\laplace\\AppData\\Roaming\\com.fastmanager.desktop\\fastmanager.db",
        databaseSize: 2_411_724,
        defaultDownloadDir: settings.defaultDownloadDir,
        defaultTorrentDir: settings.defaultTorrentDir,
        os: "windows",
        arch: "x86_64",
        browserApiUrl: `http://127.0.0.1:${settings.browserPort}`,
        browserToken: settings.browserToken,
        browserRunning: settings.browserIntegration,
        torrentListenPort: 51423,
        dhtEnabled: settings.enableDht,
      } as unknown as T;
    case "add_download": {
      const req = a.req;
      const name = req.filename || decodeURIComponent(String(req.url).split("/").pop() || "download.bin");
      const ext = (name.split(".").pop() || "").toLowerCase();
      const catMap: Record<string, string> = {
        pdf: "documents", doc: "documents", docx: "documents", xls: "documents", xlsx: "documents", txt: "documents", epub: "documents",
        zip: "archives", rar: "archives", "7z": "archives", tar: "archives", gz: "archives", iso: "archives",
        exe: "software", msi: "software", apk: "software", dmg: "software", deb: "software",
        mp4: "videos", mkv: "videos", avi: "videos", mov: "videos", webm: "videos",
        mp3: "music", flac: "music", wav: "music", m4a: "music", ogg: "music",
        jpg: "images", jpeg: "images", png: "images", gif: "images", webp: "images", svg: "images",
      };
      const d = mkDownload({
        id: "dl-" + uid(),
        url: req.url,
        filename: name,
        totalSize: Math.round((8 + Math.random() * 120) * MB),
        downloaded: 0,
        speed: 0,
        status: req.start === false ? "paused" : "queued",
        category: req.category || catMap[ext] || "other",
        destDir: req.destDir || settings.defaultDownloadDir,
        filePath: `${req.destDir || settings.defaultDownloadDir}\\${name}`,
        tempPath: `${req.destDir || settings.defaultDownloadDir}\\.fm-${uid()}.part`,
      });
      addLog(d.id, "added", `${req.url} → ${d.filePath}`);
      downloads = [d, ...downloads];
      return { ...d } as unknown as T;
    }
    case "get_download":
      return { ...findDownload(a.id) } as unknown as T;
    case "get_download_logs":
      return (logs[a.id] ?? [
        { id: 900, downloadId: a.id, torrentId: null, event: "added", detail: "Queued from the desktop app", createdAt: base },
      ]) as unknown as T;
    case "get_recent_events":
      return Object.values(logs).flat() as unknown as T;
    case "pause_download": {
      const d = findDownload(a.id);
      d.status = "paused";
      d.speed = 0;
      addLog(d.id, "paused");
      return undefined as unknown as T;
    }
    case "resume_download": {
      const d = findDownload(a.id);
      d.status = "queued";
      d.error = null;
      addLog(d.id, "resumed");
      return undefined as unknown as T;
    }
    case "stop_download": {
      const d = findDownload(a.id);
      d.status = "stopped";
      d.speed = 0;
      return undefined as unknown as T;
    }
    case "restart_download": {
      const d = findDownload(a.id);
      d.status = "queued";
      d.downloaded = 0;
      d.speed = 0;
      d.error = null;
      d.completedAt = null;
      return undefined as unknown as T;
    }
    case "delete_download":
      downloads = downloads.filter((d) => d.id !== a.id);
      return undefined as unknown as T;
    case "set_download_priority": {
      findDownload(a.id).priority = a.priority;
      return undefined as unknown as T;
    }
    case "set_download_speed_limit": {
      const d = findDownload(a.id);
      d.speedLimit = a.limitBps;
      return { ...d } as unknown as T;
    }
    case "rename_download": {
      const d = findDownload(a.id);
      d.filename = a.newName;
      return { ...d } as unknown as T;
    }
    case "change_download_destination": {
      const d = findDownload(a.id);
      d.destDir = a.destDir;
      return { ...d } as unknown as T;
    }
    case "verify_download": {
      const d = findDownload(a.id);
      d.sha256 = "9f2c4e71b0d9c4f1a9e27b3d8065a2f4c7e1b9d3068a5f2c4e71b0d9a1b2c3d4";
      return { ...d } as unknown as T;
    }
    case "check_duplicate": {
      const found = downloads.find((d) => d.url === a.url);
      return {
        duplicate: !!found,
        downloadId: found?.id ?? null,
        status: found?.status ?? null,
        fileExists: found?.status === "completed",
      } as unknown as T;
    }
    case "bulk_download_action": {
      const succeeded: string[] = [];
      for (const id of a.ids as string[]) {
        const d = downloads.find((x) => x.id === id);
        if (!d) continue;
        if (a.action === "pause") { d.status = "paused"; d.speed = 0; }
        else if (a.action === "resume") { d.status = "queued"; d.error = null; }
        else if (a.action === "delete" || a.action === "delete_with_file") downloads = downloads.filter((x) => x.id !== id);
        succeeded.push(id);
      }
      return { succeeded, failed: [] } as unknown as T;
    }
    case "extract_website_links": {
      const baseUrl = String(a.url).replace(/\/$/, "");
      const host = new URL(String(a.url)).host;
      return {
        pageUrl: a.url,
        pageTitle: "Example — Downloads & Resources",
        totalCandidates: 9,
        duplicatesRemoved: 2,
        probed: true,
        links: [
          { url: `${baseUrl}/files/product-brochure-2026.pdf`, filename: "product-brochure-2026.pdf", ext: "pdf", kind: "pdf", size: 4_821_004, contentType: "application/pdf", source: "link", category: "documents" },
          { url: `${baseUrl}/downloads/source-code-v2.4.zip`, filename: "source-code-v2.4.zip", ext: "zip", kind: "archive", size: 88_214_332, contentType: "application/zip", source: "link", category: "archives" },
          { url: `${baseUrl}/downloads/installer-win-x64.exe`, filename: "installer-win-x64.exe", ext: "exe", kind: "software", size: 142_606_336, contentType: "application/octet-stream", source: "link", category: "software" },
          { url: `${baseUrl}/media/launch-keynote.mp4`, filename: "launch-keynote.mp4", ext: "mp4", kind: "video", size: 318_767_104, contentType: "video/mp4", source: "link", category: "videos" },
          { url: `${baseUrl}/media/podcast-episode-12.mp3`, filename: "podcast-episode-12.mp3", ext: "mp3", kind: "audio", size: 42_991_616, contentType: "audio/mpeg", source: "link", category: "music" },
          { url: `${baseUrl}/assets/hero-banner.png`, filename: "hero-banner.png", ext: "png", kind: "image", size: 1_204_224, contentType: "image/png", source: "image", category: "images" },
          { url: `${baseUrl}/data/dataset-2026.csv`, filename: "dataset-2026.csv", ext: "csv", kind: "document", size: 77_221_888, contentType: "text/csv", source: "link", category: "documents" },
        ],
      } as unknown as T;
    }
    case "download_extracted_links": {
      const ids: string[] = [];
      for (const url of a.urls as string[]) {
        const name = decodeURIComponent(url.split("/").pop() || "file");
        const d = mkDownload({
          id: "dl-" + uid(),
          url,
          filename: name,
          totalSize: Math.round((4 + Math.random() * 80) * MB),
          downloaded: 0,
          status: "queued",
          category: name.endsWith(".pdf") ? "documents" : name.endsWith(".mp4") ? "videos" : "archives",
          destDir: a.destDir || settings.defaultDownloadDir,
          filePath: `${a.destDir || settings.defaultDownloadDir}\\${name}`,
          tempPath: `${a.destDir || settings.defaultDownloadDir}\\.fm-${uid()}.part`,
          referer: a.pageUrl,
          source: "website",
        });
        downloads = [d, ...downloads];
        ids.push(d.id);
      }
      return { succeeded: ids, failed: [] } as unknown as T;
    }
    case "add_torrent": {
      const req = a.req;
      const magnet = String(req.source).startsWith("magnet:") ? req.source : null;
      const t = mkTorrent({
        id: "tor-" + uid(),
        name: magnet ? "new-magnet-download" : String(req.source).split(/[\\/]/).pop() || "Torrent",
        magnet,
        source: String(req.source).startsWith("magnet:") ? "magnet" : "file",
        status: req.paused ? "paused" : "downloading",
        paused: !!req.paused,
        progress: 0,
        downloadSpeed: 2 * MB,
        totalSize: 800 * MB,
      });
      torrents = [t, ...torrents];
      return {
        id: t.id, name: t.name, infoHash: "", magnet: t.magnet, torrentFilePath: null, destDir: t.destDir,
        status: t.status, paused: t.paused, totalSize: t.totalSize, downloaded: 0, uploaded: 0, progress: 0, ratio: 0,
        filesJson: null, onlyFiles: null, trackersJson: null, addedAt: t.addedAt, completedAt: null, seedingSince: null,
        error: null, source: t.source,
      } as unknown as T;
    }
    case "list_torrents":
      return torrents as unknown as T;
    case "get_torrent":
      return findTorrent(a.id) as unknown as T;
    case "pause_torrent": {
      const t = findTorrent(a.id);
      t.paused = true;
      t.status = "paused";
      t.downloadSpeed = 0;
      t.uploadSpeed = 0;
      return undefined as unknown as T;
    }
    case "resume_torrent": {
      const t = findTorrent(a.id);
      t.paused = false;
      t.status = t.progress >= 1 ? "seeding" : "downloading";
      t.downloadSpeed = t.progress >= 1 ? 0 : 5 * MB;
      t.uploadSpeed = 180 * 1024;
      return undefined as unknown as T;
    }
    case "retry_torrent": {
      const t = findTorrent(a.id);
      t.error = null;
      t.status = t.paused ? "paused" : t.progress >= 1 ? "seeding" : "downloading";
      t.downloadSpeed = t.status === "downloading" ? 4 * MB : 0;
      t.uploadSpeed = t.status === "seeding" ? 180 * 1024 : 0;
      return undefined as unknown as T;
    }
    case "remove_torrent":
      torrents = torrents.filter((t) => t.id !== a.id);
      return undefined as unknown as T;
    case "set_torrent_files": {
      const t = findTorrent(a.id);
      const set = new Set<number>(a.files);
      t.files = t.files.map((f) => ({ ...f, selected: set.has(f.index) }));
      return t as unknown as T;
    }
    case "verify_torrent":
      return undefined as unknown as T;
    case "get_torrent_files":
      return findTorrent(a.id).files as unknown as T;
    case "lookup_torrent_peers": {
      const t = findTorrent(a.id);
      const pool = [
        { country: "Germany", cc: "DE", region: "Bavaria", city: "Nuremberg", isp: "Contabo GmbH", lat: 49.4521, lon: 11.0767 },
        { country: "France", cc: "FR", region: "Ile-de-France", city: "Paris", isp: "Free SAS", lat: 48.8566, lon: 2.3522 },
        { country: "Sweden", cc: "SE", region: "Stockholm", city: "Stockholm", isp: "Bahnhof AB", lat: 59.3293, lon: 18.0686 },
        { country: "Canada", cc: "CA", region: "Quebec", city: "Montreal", isp: "OVH SAS", lat: 45.5019, lon: -73.5674 },
        { country: "Japan", cc: "JP", region: "Tokyo", city: "Tokyo", isp: "NTT Communications", lat: 35.6762, lon: 139.6503 },
      ];
      t.connectedPeers = t.connectedPeers.map((p, i) => {
        if (p.private) return p;
        if (p.located && !a.refresh) return p;
        const g = pool[(i + p.port) % pool.length];
        return { ...p, located: true, country: g.country, countryCode: g.cc, region: g.region, city: g.city, isp: g.isp, lat: g.lat, lon: g.lon };
      });
      return t.connectedPeers.map((p) => ({ ...p })) as unknown as T;
    }
    case "list_categories":
      return categories.map((c) => ({ ...c, count: downloads.filter((d) => d.category === c.id).length })) as unknown as T;
    case "create_category": {
      const c: Category = {
        id: a.input.name.toLowerCase().replace(/[^a-z0-9]+/g, "-"),
        name: a.input.name,
        extensions: a.input.extensions,
        folder: a.input.folder,
        icon: a.input.icon || "folder",
        isBuiltin: false,
        sortOrder: categories.length,
        count: 0,
      };
      categories = [...categories, c];
      return c as unknown as T;
    }
    case "update_category": {
      categories = categories.map((c) => (c.id === a.id ? { ...c, ...a.input, id: a.id } : c));
      return categories.find((c) => c.id === a.id) as unknown as T;
    }
    case "delete_category":
      categories = categories.filter((c) => c.id !== a.id || c.isBuiltin);
      return undefined as unknown as T;
    case "list_schedules":
      return schedules as unknown as T;
    case "save_schedule": {
      const input = a.input;
      if (input.id) {
        schedules = schedules.map((s) => (s.id === input.id ? { ...s, ...input, lastRun: null } : s));
        return schedules.find((s) => s.id === input.id) as unknown as T;
      }
      const s: Schedule = {
        id: "sch-" + uid(),
        name: input.name,
        enabled: input.enabled ?? true,
        action: input.action,
        runAt: input.runAt || null,
        timeOfDay: input.timeOfDay || null,
        days: input.days || null,
        downloadId: null,
        url: input.url || null,
        destDir: input.destDir || null,
        downKbps: input.downKbps ?? null,
        upKbps: input.upKbps ?? null,
        lastRun: null,
        createdAt: now(),
      };
      schedules = [s, ...schedules];
      return s as unknown as T;
    }
    case "delete_schedule":
      schedules = schedules.filter((s) => s.id !== a.id);
      return undefined as unknown as T;
    case "toggle_schedule": {
      schedules = schedules.map((s) => (s.id === a.id ? { ...s, enabled: a.enabled } : s));
      return schedules.find((s) => s.id === a.id) as unknown as T;
    }
    case "arm_auto_shutdown":
      shutdownArmed = !!a.armed;
      return shutdownArmed as unknown as T;
    case "confirm_shutdown":
      shutdownArmed = false;
      return "Shutdown scheduled (mock)" as unknown as T;
    case "cancel_shutdown":
      shutdownArmed = false;
      return "Auto-shutdown disarmed" as unknown as T;
    case "get_browser_config":
      return {
        port: settings.browserPort,
        token: settings.browserToken,
        running: settings.browserIntegration,
        url: `http://127.0.0.1:${settings.browserPort}`,
        interceptEnabled: settings.browserIntercept,
        supportedExtensions: settings.browserSupportedExtensions,
      } as unknown as T;
    case "rotate_browser_token":
      settings.browserToken = "tok-" + uid() + uid();
      return {
        port: settings.browserPort,
        token: settings.browserToken,
        running: settings.browserIntegration,
        url: `http://127.0.0.1:${settings.browserPort}`,
        interceptEnabled: settings.browserIntercept,
        supportedExtensions: settings.browserSupportedExtensions,
      } as unknown as T;
    case "restart_browser_bridge":
      return mockInvoke<T>("get_browser_config");
    case "get_browser_events":
      return browserEvents as unknown as T;
    case "get_network_history":
      return history as unknown as T;
    case "clear_network_stats":
      return history.length as unknown as T;
    case "get_network_diagnostics":
      return {
        dnsOk: true, dnsMs: 18, tcpOk: true, tcpMs: 31, proxyConfigured: settings.proxyMode !== "off",
        proxyReachable: null, ipVersion: settings.ipVersion, localAddresses: ["192.168.1.24"],
        publicIp: "203.0.113.42", error: null,
      } as unknown as T;
    case "run_maintenance":
      return { action: a.action, detail: "Maintenance task completed", freedBytes: 4_194_304, removedRows: 12 } as unknown as T;
    case "pick_directory":
      return "C:\\Users\\laplace\\Downloads\\FastManager" as unknown as T;
    case "pick_file":
      return "C:\\torrents\\arch-linux-2026.12-x86_64.torrent" as unknown as T;
    case "open_containing_folder":
    case "open_download_file":
    case "open_folder":
    case "open_external_url":
    case "open_torrent_location":
    case "extract_archive":
      return undefined as unknown as T;
    default:
      throw new Error(`Mock backend: command '${cmd}' is not implemented`);
  }
}
