import {
  Check,
  Clipboard,
  Database,
  FolderOpen,
  Github,
  KeyRound,
  Loader2,
  Palette,
  Plug,
  RefreshCw,
  RotateCcw,
  Save,
  Trash2,
  Wrench,
} from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import { FolderField } from "../components/FolderField";
import { StatusPill } from "../components/StatusPill";
import { SettingRow, Toggle } from "../components/Toggle";
import { ACCENT_PRESETS, DEFAULT_ACCENT, applyAccent } from "../lib/accent";
import { cn, formatBytes } from "../lib/format";
import { api } from "../services/api";
import { useAppStore } from "../stores/appStore";
import type { Settings } from "../types";

type TabId = "general" | "downloads" | "advanced";

const TABS: { id: TabId; label: string }[] = [
  { id: "general", label: "General" },
  { id: "downloads", label: "Download & Seed" },
  { id: "advanced", label: "Advanced" },
];

function NumInput({
  value,
  onChange,
  min,
  max,
  step,
  suffix,
  width = 90,
}: {
  value: number;
  onChange: (v: number) => void;
  min?: number;
  max?: number;
  step?: number;
  suffix?: string;
  width?: number;
}) {
  return (
    <div className="flex items-center gap-1.5">
      <input
        type="number"
        className="input h-8 py-0 text-right font-mono"
        style={{ width }}
        value={Number.isFinite(value) ? value : 0}
        min={min}
        max={max}
        step={step}
        onChange={(e) => onChange(e.target.value === "" ? 0 : Number(e.target.value))}
      />
      {suffix && <span className="whitespace-nowrap text-[10.5px] text-ink-low">{suffix}</span>}
    </div>
  );
}

function Section({ title, subtitle, children }: { title: string; subtitle?: string; children: React.ReactNode }) {
  return (
    <section className="rounded-[4px] border border-line bg-panel px-4 py-3.5">
      <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h2 className="text-[11px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">{title}</h2>
        {subtitle && <span className="text-[10.5px] text-ink-low">{subtitle}</span>}
      </div>
      <div className="mt-2.5 border-t border-line">{children}</div>
    </section>
  );
}

export function SettingsPage() {
  const settings = useAppStore((s) => s.settings);
  const appInfo = useAppStore((s) => s.appInfo);
  const snapshot = useAppStore((s) => s.snapshot);
  const browserConfig = useAppStore((s) => s.browserConfig);
  const applySettings = useAppStore((s) => s.applySettings);
  const refreshMeta = useAppStore((s) => s.refreshMeta);
  const refreshSnapshot = useAppStore((s) => s.refreshSnapshot);
  const pushToast = useAppStore((s) => s.pushToast);
  const run = useAppStore((s) => s.run);

  const [tab, setTab] = useState<TabId>("general");
  const [draft, setDraft] = useState<Settings | null>(settings);
  const [saving, setSaving] = useState(false);
  const [proxyPassword, setProxyPassword] = useState("");
  const [showToken, setShowToken] = useState(false);
  const [maintBusy, setMaintBusy] = useState<string | null>(null);
  const [arming, setArming] = useState(false);

  const savedJson = useMemo(() => (settings ? JSON.stringify(settings) : ""), [settings]);
  const draftJson = useMemo(() => (draft ? JSON.stringify(draft) : ""), [draft]);
  const dirty = !!draft && draftJson !== savedJson;

  useEffect(() => {
    if (settings && !dirty) setDraft(settings);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [savedJson]);

  useEffect(() => {
    if (settings && draft === null) setDraft(settings);
  }, [settings, draft]);

  // Live accent preview while editing; restore saved colour on leave.
  useEffect(() => {
    if (!draft) return;
    applyAccent(draft.accentColor);
    return () => {
      applyAccent(settings?.accentColor ?? DEFAULT_ACCENT);
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [draft?.accentColor]);

  if (!settings || !draft) return null;

  const set = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    setDraft((d) => (d ? { ...d, [key]: value } : d));

  const save = async () => {
    setSaving(true);
    try {
      let next: Settings;
      if (proxyPassword.trim() !== "") {
        next = await api.updateSettings(draft);
        next = await api.setProxyPassword(proxyPassword);
        setProxyPassword("");
      } else {
        next = await api.updateSettings(draft);
      }
      applySettings(next);
      setDraft(next);
      await refreshMeta();
      pushToast("success", "Settings saved");
    } catch (e) {
      pushToast("error", "Could not save settings", e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const discard = () => {
    setDraft(settings);
    setProxyPassword("");
  };

  const rotateToken = async () => {
    try {
      const cfg = await api.rotateBrowserToken();
      await refreshMeta();
      setDraft((d) => (d ? { ...d, browserToken: cfg.token } : d));
      pushToast("success", "Token rotated", "Paste the new token in your browser extension.");
    } catch (e) {
      pushToast("error", "Could not rotate token", e instanceof Error ? e.message : String(e));
    }
  };

  const restartBridge = async () => {
    try {
      const cfg = await api.restartBrowserBridge();
      await refreshMeta();
      pushToast(cfg.running ? "success" : "warning", cfg.running ? `Bridge listening on ${cfg.url}` : "Bridge offline", cfg.running ? undefined : "Port may be in use.");
    } catch (e) {
      pushToast("error", "Could not restart bridge", e instanceof Error ? e.message : String(e));
    }
  };

  const runMaint = async (action: string) => {
    setMaintBusy(action);
    try {
      const report = await api.runMaintenance(action);
      pushToast("success", "Done", report.detail);
      await refreshMeta();
    } catch (e) {
      pushToast("error", "Maintenance failed", e instanceof Error ? e.message : String(e));
    } finally {
      setMaintBusy(null);
    }
  };

  const toggleShutdown = async (armed: boolean) => {
    setArming(true);
    try {
      await api.armAutoShutdown(armed);
      await refreshSnapshot();
      pushToast(armed ? "info" : "info", armed ? "Auto-shutdown armed" : "Auto-shutdown off");
    } catch (e) {
      pushToast("error", "Could not update auto-shutdown", e instanceof Error ? e.message : String(e));
    } finally {
      setArming(false);
    }
  };

  const armed = snapshot?.stats.shutdownArmed ?? false;
  const customAccent = !ACCENT_PRESETS.some((a) => a.value.toLowerCase() === draft.accentColor.toLowerCase());

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-end justify-between gap-3">
        <h1 className="font-mono text-[18px] font-bold leading-tight text-ink-hi">Settings</h1>
        <div className="flex items-center gap-2">
          {dirty && <StatusPill tone="warn">Unsaved changes</StatusPill>}
          <button type="button" className="btn-secondary" onClick={discard} disabled={!dirty || saving}>
            <RotateCcw size={13} strokeWidth={1.5} /> Discard
          </button>
          <button type="button" className="btn-primary" onClick={save} disabled={!dirty || saving}>
            {saving ? <Loader2 size={13} className="animate-spin" /> : <Save size={13} strokeWidth={1.5} />}
            {saving ? "Saving…" : "Save changes"}
          </button>
        </div>
      </div>

      <div className="segmented">
        {TABS.map((t) => (
          <button
            key={t.id}
            type="button"
            data-active={tab === t.id}
            onClick={() => setTab(t.id)}
          >
            {t.label}
          </button>
        ))}
      </div>

      {/* ───────── General ───────── */}
      {tab === "general" && (
        <div className="space-y-3.5 animate-fade-in">
          <Section title="Folders" subtitle="Where new downloads and torrents are saved.">
            <div className="space-y-4 py-3">
              <FolderField
                label="Downloads folder"
                value={draft.defaultDownloadDir}
                onChange={(v) => set("defaultDownloadDir", v)}
                hint="Category subfolders are created here when auto-organize is on."
              />
              <FolderField
                label="Torrents folder"
                value={draft.defaultTorrentDir}
                onChange={(v) => set("defaultTorrentDir", v)}
              />
              <button
                type="button"
                className="btn-secondary btn-sm"
                onClick={() => api.openFolder(draft.defaultDownloadDir).catch(() => pushToast("error", "Folder does not exist yet"))}
              >
                <FolderOpen size={13} strokeWidth={1.5} /> Open downloads folder
              </button>
            </div>
          </Section>

          <Section title="Downloads" subtitle="How new files are named and organized.">
            <SettingRow title="Sort files by type" description="Put new downloads into Videos, Music, Documents, Archives, Software or Images folders.">
              <Toggle checked={draft.autoOrganize} onChange={(v) => set("autoOrganize", v)} label="Sort by type" />
            </SettingRow>
            <SettingRow title="If a file already exists" description="Checked when the download finishes, so files are never replaced silently.">
              <select className="select h-8 w-[248px] py-0" value={draft.overwritePolicy} onChange={(e) => set("overwritePolicy", e.target.value)}>
                <option value="rename">Keep both (add a number)</option>
                <option value="skip">Skip the new file</option>
                <option value="overwrite">Replace the old file</option>
              </select>
            </SettingRow>
            <SettingRow title="Notifications" description="Show a popup when a download finishes or fails.">
              <Toggle checked={draft.notifications} onChange={(v) => set("notifications", v)} label="Notifications" />
            </SettingRow>
            <SettingRow title="Launch on startup" description="Start FastManager when you sign in to the computer.">
              <Toggle checked={draft.launchOnStartup} onChange={(v) => set("launchOnStartup", v)} label="Launch on startup" />
            </SettingRow>
          </Section>

          <Section title="Auto-shutdown" subtitle="Power off the computer when all downloads finish.">
            <SettingRow title="Shut down when everything is done" description="You will get a confirmation prompt with a countdown before the shutdown starts.">
              <Toggle checked={armed} onChange={toggleShutdown} disabled={arming} label="Auto-shutdown" />
            </SettingRow>
          </Section>

          <Section title="Window" subtitle="What happens when you close FastManager.">
            <SettingRow title="When closing FastManager" description="Keep downloads and seeding running from the system tray, quit, or ask every time.">
              <select
                className="select h-8 w-[196px] py-0"
                value={draft.closeBehavior}
                onChange={(e) => set("closeBehavior", e.target.value)}
              >
                <option value="ask">Ask every time</option>
                <option value="tray">Run in background</option>
                <option value="quit">Quit FastManager</option>
              </select>
            </SettingRow>
          </Section>
        </div>
      )}

      {/* ───────── Download & Seed ───────── */}
      {tab === "downloads" && (
        <div className="space-y-3.5 animate-fade-in">
          <Section title="Queue" subtitle="How many downloads run at once.">
            <SettingRow title="Active downloads at once" description="Other downloads wait in line (1–20).">
              <NumInput value={draft.maxActiveDownloads} onChange={(v) => set("maxActiveDownloads", Math.min(20, Math.max(1, v)))} min={1} max={20} suffix="files" />
            </SettingRow>
            <SettingRow title="Connections per download" description="Splits large files into parallel chunks when the server supports it (1–32).">
              <NumInput value={draft.maxConnectionsPerDownload} onChange={(v) => set("maxConnectionsPerDownload", Math.min(32, Math.max(1, v)))} min={1} max={32} suffix="chunks" />
            </SettingRow>
            <SettingRow title="Run downloads" description="Parallel runs several at once. Sequential runs one at a time.">
              <div className="segmented">
                <button type="button" data-active={draft.queueMode === "parallel"} onClick={() => set("queueMode", "parallel")}>Parallel</button>
                <button type="button" data-active={draft.queueMode === "sequential"} onClick={() => set("queueMode", "sequential")}>One at a time</button>
              </div>
            </SettingRow>
            <SettingRow title="New download priority" description="Used unless you change the priority on a download.">
              <select className="select h-8 w-[150px] py-0" value={draft.defaultPriority} onChange={(e) => set("defaultPriority", Number(e.target.value))}>
                <option value={0}>High</option>
                <option value={1}>Normal</option>
                <option value={2}>Low</option>
              </select>
            </SettingRow>
          </Section>

          <Section title="Speed limits" subtitle="0 means unlimited. Applies right away.">
            <SettingRow title="Maximum download speed" description="Shared by all downloads and torrents.">
              <NumInput value={draft.globalDownLimitKbps} onChange={(v) => set("globalDownLimitKbps", Math.max(0, v))} min={0} suffix="KB/s" width={104} />
            </SettingRow>
            <SettingRow title="Maximum upload speed" description="Limits torrent seeding upload.">
              <NumInput value={draft.globalUpLimitKbps} onChange={(v) => set("globalUpLimitKbps", Math.max(0, v))} min={0} suffix="KB/s" width={104} />
            </SettingRow>
          </Section>

          <Section title="Seeding" subtitle="Upload finished torrents to other people.">
            <SettingRow title="Seed after download finishes" description="Keep sharing once a torrent is complete.">
              <Toggle checked={draft.seedAfterComplete} onChange={(v) => set("seedAfterComplete", v)} label="Seed after finish" />
            </SettingRow>
            <SettingRow title="Stop seeding at ratio" description="Stop when you have uploaded this many times what you downloaded.">
              <NumInput value={draft.seedRatioLimit} onChange={(v) => set("seedRatioLimit", Math.max(0, v))} min={0} step={0.1} suffix="ratio" width={86} />
            </SettingRow>
            <SettingRow title="Stop seeding after" description="Stop after this many minutes of seeding.">
              <NumInput value={draft.seedTimeLimitMinutes} onChange={(v) => set("seedTimeLimitMinutes", Math.max(0, v))} min={0} suffix="min" />
            </SettingRow>
            <SettingRow title="Torrent upload limit" description="0 = use the global upload limit.">
              <NumInput value={draft.torrentUpLimitKbps} onChange={(v) => set("torrentUpLimitKbps", Math.max(0, v))} min={0} suffix="KB/s" width={104} />
            </SettingRow>
            <SettingRow title="Torrent download limit" description="0 = use the global download limit.">
              <NumInput value={draft.torrentDownLimitKbps} onChange={(v) => set("torrentDownLimitKbps", Math.max(0, v))} min={0} suffix="KB/s" width={104} />
            </SettingRow>
          </Section>

          <details className="rounded-[4px] border border-line bg-panel px-4 py-3.5">
            <summary className="cursor-pointer text-[11px] font-medium uppercase tracking-[0.1em] text-ink-low transition-colors duration-150 hover:text-ink-hi">
              Advanced torrent options
            </summary>
            <div className="mt-2.5 border-t border-line">
              <SettingRow title="Peers per torrent" description="Maximum connected peers (10–2000).">
                <NumInput value={draft.maxPeersPerTorrent} onChange={(v) => set("maxPeersPerTorrent", Math.min(2000, Math.max(10, v)))} min={10} max={2000} suffix="peers" />
              </SettingRow>
              <SettingRow title="Listening port" description="0 picks a free port automatically.">
                <NumInput value={draft.torrentPort} onChange={(v) => set("torrentPort", Math.min(65535, Math.max(0, v)))} min={0} max={65535} suffix="port" />
              </SettingRow>
              <SettingRow title="DHT" description="Find peers without a tracker.">
                <Toggle checked={draft.enableDht} onChange={(v) => set("enableDht", v)} label="DHT" />
              </SettingRow>
              <SettingRow title="HTTP trackers">
                <Toggle checked={draft.enableHttpTrackers} onChange={(v) => set("enableHttpTrackers", v)} label="HTTP trackers" />
              </SettingRow>
              <SettingRow title="UDP trackers">
                <Toggle checked={draft.enableUdpTrackers} onChange={(v) => set("enableUdpTrackers", v)} label="UDP trackers" />
              </SettingRow>
              <SettingRow title="Peer exchange (PEX)" description="Always active in the torrent engine.">
                <Toggle checked={true} onChange={() => {}} disabled label="PEX" />
              </SettingRow>
            </div>
          </details>
        </div>
      )}

      {/* ───────── Advanced ───────── */}
      {tab === "advanced" && (
        <div className="space-y-3.5 animate-fade-in">
          <Section title="Browser extension" subtitle="Send downloads from Chrome, Edge, Brave or Firefox.">
            <div className="py-3">
              <div className="flex items-center justify-between gap-3 rounded-[3px] border border-line bg-raised px-3 py-2.5">
                <span className="flex items-center gap-2 text-[13px] font-medium text-ink-hi">
                  <Plug size={14} strokeWidth={1.5} className="text-accent" /> Browser connection
                </span>
                <StatusPill tone={browserConfig?.running ? "ok" : "error"}>
                  {browserConfig?.running ? `Active on port ${browserConfig.port}` : "Off"}
                </StatusPill>
              </div>
            </div>
            <SettingRow title="Enable browser connection" description="Runs a local-only helper on 127.0.0.1 for the browser extension.">
              <Toggle checked={draft.browserIntegration} onChange={(v) => set("browserIntegration", v)} label="Browser connection" />
            </SettingRow>
            <SettingRow title="Take over browser downloads" description="Matching files are handed to FastManager instead of the browser.">
              <Toggle checked={draft.browserIntercept} onChange={(v) => set("browserIntercept", v)} label="Intercept downloads" />
            </SettingRow>
            <SettingRow title="Port" description="Must match the port in the extension.">
              <div className="flex items-center gap-2">
                <NumInput value={draft.browserPort} onChange={(v) => set("browserPort", Math.min(65535, Math.max(1024, v)))} min={1024} max={65535} suffix="port" />
                <button type="button" className="btn-secondary btn-sm" onClick={restartBridge}>
                  <RefreshCw size={13} strokeWidth={1.5} /> Restart
                </button>
              </div>
            </SettingRow>
            <div className="flex flex-wrap items-center justify-between gap-3 py-3">
              <div className="min-w-0">
                <div className="text-[13px] font-medium text-ink-hi">Access token</div>
                <div className="mt-1.5 max-w-[360px] truncate rounded-[3px] border border-line bg-field px-2.5 py-1.5 font-mono text-[11px] text-ink-mid selectable">
                  {showToken ? draft.browserToken : "•".repeat(36)}
                </div>
              </div>
              <div className="flex items-center gap-1.5">
                <button type="button" className="btn-ghost btn-sm" onClick={() => setShowToken((v) => !v)}>{showToken ? "Hide" : "Show"}</button>
                <button
                  type="button"
                  className="btn-ghost btn-sm"
                  onClick={() => navigator.clipboard?.writeText(draft.browserToken).then(() => pushToast("success", "Token copied")).catch(() => pushToast("error", "Clipboard unavailable"))}
                >
                  <Clipboard size={13} strokeWidth={1.5} /> Copy
                </button>
                <button type="button" className="btn-secondary btn-sm" onClick={rotateToken}>
                  <KeyRound size={13} strokeWidth={1.5} /> New token
                </button>
              </div>
            </div>
            <div className="pb-3 text-[10.5px] leading-relaxed text-ink-low">
              Load the extension from <span className="font-mono text-ink-mid">browser-extension/chrome</span> (Chrome, Edge, Brave) or
              <span className="font-mono text-ink-mid"> browser-extension/firefox</span>, then paste the URL and token in its options.
            </div>
          </Section>

          <Section title="Proxy &amp; connection" subtitle="Optional. Applies to new requests and torrent traffic.">
            <SettingRow title="Proxy" description="Off connects directly.">
              <select className="select h-8 w-[170px] py-0" value={draft.proxyMode} onChange={(e) => set("proxyMode", e.target.value)}>
                <option value="off">Off</option>
                <option value="http">HTTP proxy</option>
                <option value="socks5">SOCKS5 proxy</option>
              </select>
            </SettingRow>
            {draft.proxyMode !== "off" && (
              <div className="grid grid-cols-2 gap-3 border-b border-line py-3 sm:grid-cols-4">
                <div className="col-span-2">
                  <label className="label" htmlFor="proxy-host">Host</label>
                  <input id="proxy-host" className="input font-mono" placeholder="127.0.0.1" value={draft.proxyHost} onChange={(e) => set("proxyHost", e.target.value)} spellCheck={false} />
                </div>
                <div>
                  <label className="label" htmlFor="proxy-port">Port</label>
                  <input id="proxy-port" type="number" className="input font-mono" value={draft.proxyPort} onChange={(e) => set("proxyPort", Number(e.target.value) || 0)} />
                </div>
                <div>
                  <label className="label" htmlFor="proxy-user">Username</label>
                  <input id="proxy-user" className="input" value={draft.proxyUsername} onChange={(e) => set("proxyUsername", e.target.value)} spellCheck={false} autoComplete="off" />
                </div>
                <div className="col-span-2">
                  <label className="label" htmlFor="proxy-pass">Password (leave blank to keep)</label>
                  <input id="proxy-pass" type="password" className="input" value={proxyPassword} onChange={(e) => setProxyPassword(e.target.value)} autoComplete="new-password" />
                </div>
                <div className="col-span-2 flex items-end pb-1">
                  <button type="button" className="btn-ghost btn-sm" onClick={async () => { try { const next = await api.setProxyPassword(null); applySettings(next); setDraft({ ...next }); setProxyPassword(""); pushToast("success", "Proxy password cleared"); } catch { pushToast("error", "Could not clear password"); } }}>
                    Clear saved password
                  </button>
                </div>
              </div>
            )}
            <SettingRow title="Connection timeout" description="Seconds to wait when connecting.">
              <NumInput value={draft.connectionTimeout} onChange={(v) => set("connectionTimeout", Math.min(300, Math.max(3, v)))} min={3} max={300} suffix="sec" />
            </SettingRow>
            <SettingRow title="IP version" description="Auto uses both IPv4 and IPv6.">
              <select className="select h-8 w-[150px] py-0" value={draft.ipVersion} onChange={(e) => set("ipVersion", e.target.value)}>
                <option value="auto">Auto</option>
                <option value="ipv4">IPv4 only</option>
                <option value="ipv6">IPv6 only</option>
              </select>
            </SettingRow>
          </Section>

          <Section title="Appearance">
            <div className="border-b border-line py-3">
              <div className="text-[13px] font-medium text-ink-hi">Accent colour</div>
              <div className="mt-2.5 flex flex-wrap items-center gap-2">
                {ACCENT_PRESETS.map((a) => {
                  const selected = draft.accentColor.toLowerCase() === a.value.toLowerCase();
                  return (
                    <button
                      key={a.value}
                      type="button"
                      aria-pressed={selected}
                      className={cn(
                        "inline-flex h-9 items-center gap-2 rounded-[3px] border px-2.5 text-[13px] font-medium transition-colors duration-150",
                        selected
                          ? "border-accent/50 bg-accent-soft text-ink-hi"
                          : "border-line bg-raised text-ink-mid hover:border-line-strong hover:bg-field-hover hover:text-ink-hi"
                      )}
                      onClick={() => set("accentColor", a.value)}
                    >
                      <span className="h-3.5 w-3.5 rounded-[3px] border border-white/10" style={{ background: a.value }} />
                      {a.name}
                      {selected && <Check size={12} strokeWidth={2} className="text-accent" />}
                    </button>
                  );
                })}
                <label
                  className={cn(
                    "inline-flex h-9 cursor-pointer items-center gap-2 rounded-[3px] border px-2.5 text-[13px] font-medium transition-colors duration-150",
                    customAccent
                      ? "border-accent/50 bg-accent-soft text-ink-hi"
                      : "border-line bg-raised text-ink-mid hover:border-line-strong hover:bg-field-hover hover:text-ink-hi"
                  )}
                >
                  <Palette size={13} strokeWidth={1.5} /> Custom
                  <input
                    type="color"
                    className="h-[18px] w-6 cursor-pointer rounded-[3px] border border-line bg-transparent p-0"
                    value={draft.accentColor}
                    onChange={(e) => set("accentColor", e.target.value.toUpperCase())}
                    aria-label="Custom accent colour"
                  />
                  {customAccent && <Check size={12} strokeWidth={2} className="text-accent" />}
                </label>
              </div>
            </div>
            <SettingRow title="Animations" description="Fade and glow effects. System reduced-motion is always respected.">
              <Toggle checked={draft.animations} onChange={(v) => set("animations", v)} label="Animations" />
            </SettingRow>
            <SettingRow title="Row spacing" description="Compact fits more downloads on screen.">
              <div className="segmented">
                <button type="button" data-active={draft.layoutDensity === "comfortable"} onClick={() => set("layoutDensity", "comfortable")}>Comfortable</button>
                <button type="button" data-active={draft.layoutDensity === "compact"} onClick={() => set("layoutDensity", "compact")}>Compact</button>
              </div>
            </SettingRow>
          </Section>

          <Section title="Maintenance" subtitle={appInfo ? `FastManager v${appInfo.version} · database ${formatBytes(appInfo.databaseSize)}` : undefined}>
            <div className="grid grid-cols-2 gap-2.5 py-3 xl:grid-cols-4">
              {[
                { action: "vacuum", label: "Compact database", icon: Database },
                { action: "clear_history", label: "Clear log history", icon: Trash2 },
                { action: "clear_completed", label: "Clear completed list", icon: Wrench },
                { action: "clear_temp", label: "Clean temp files", icon: Trash2 },
              ].map((m) => (
                <button
                  key={m.action}
                  type="button"
                  disabled={maintBusy !== null}
                  onClick={() => runMaint(m.action)}
                  className="inline-flex h-9 items-center justify-center gap-2 rounded-[3px] border border-line bg-raised px-3 text-[13px] font-medium text-ink-mid transition-colors duration-150 hover:border-line-strong hover:bg-field-hover hover:text-ink-hi disabled:pointer-events-none disabled:opacity-50"
                >
                  {maintBusy === m.action ? <Loader2 size={13} className="animate-spin" /> : <m.icon size={13} strokeWidth={1.5} />}
                  {m.label}
                </button>
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-3 border-t border-line py-3 text-[10.5px] text-ink-low">
              {appInfo && (
                <span className="truncate font-mono" title={appInfo.dataDir}>{appInfo.dataDir}</span>
              )}
              <button
                type="button"
                className="btn-ghost btn-sm ml-auto"
                onClick={() => appInfo && api.openFolder(appInfo.dataDir).catch(() => pushToast("error", "Could not open folder"))}
              >
                <FolderOpen size={13} strokeWidth={1.5} /> Open app folder
              </button>
            </div>
            <div className="flex flex-wrap items-center gap-2 text-[10.5px] text-ink-low">
              <span>
                FastManager v{appInfo?.version ?? "1.0.0"} · MIT License · © 2026 l2place
              </span>
              <button
                type="button"
                className="btn-ghost btn-sm ml-auto"
                onClick={() => run(() => api.openExternalUrl("https://github.com/l2place/FastManager"), { errorTitle: "Could not open GitHub" })}
                title="Open the FastManager repository on GitHub"
              >
                <Github size={13} strokeWidth={1.5} /> l2place/FastManager
              </button>
            </div>
          </Section>
        </div>
      )}
    </div>
  );
}
