import { AlertTriangle, RefreshCw } from "lucide-react";
import { useEffect } from "react";
import { AddDownloadModal } from "./components/AddDownloadModal";
import { ClosePrompt } from "./components/ClosePrompt";
import { ConfirmDialog } from "./components/ConfirmDialog";
import { DownloadDetailModal } from "./components/DownloadDetailModal";
import { LogoMark } from "./components/Logo";
import { ShutdownPrompt } from "./components/ShutdownPrompt";
import { Sidebar } from "./components/Sidebar";
import { Titlebar } from "./components/Titlebar";
import { Toasts } from "./components/Toasts";
import { Topbar } from "./components/Topbar";
import { TorrentDetailModal } from "./components/TorrentDetailModal";
import { Downloads } from "./pages/Downloads";
import { Home } from "./pages/Home";
import { SettingsPage } from "./pages/Settings";
import { Torrents } from "./pages/Torrents";
import { WebsiteDownloader } from "./pages/WebsiteDownloader";
import { applyAccent } from "./lib/accent";
import { useAppStore } from "./stores/appStore";

function useAppearance() {
  const settings = useAppStore((s) => s.settings);
  useEffect(() => {
    if (!settings) return;
    const root = document.documentElement;
    applyAccent(settings.accentColor);
    root.classList.toggle("no-anim", !settings.animations);
    root.dataset.density = settings.layoutDensity;
  }, [settings]);
}

function Page() {
  const view = useAppStore((s) => s.view);
  switch (view.kind) {
    case "home":
      return <Home />;
    case "downloads":
      return <Downloads />;
    case "torrents":
      return <Torrents />;
    case "website":
      return <WebsiteDownloader />;
    case "settings":
      return <SettingsPage />;
    default:
      return <Home />;
  }
}

function Splash() {
  return (
    <div className="flex h-full w-full flex-col items-center justify-center gap-4">
      <LogoMark size={64} className="animate-pulse-soft" />
      <div className="text-[11px] text-ink-low">Opening FastManager…</div>
    </div>
  );
}

function FatalScreen({ message, onRetry }: { message: string; onRetry: () => void }) {
  return (
    <div className="flex h-full w-full items-center justify-center p-6">
      <div className="card w-full max-w-md p-5 text-center">
        <div className="mx-auto mb-3.5 flex h-10 w-10 items-center justify-center rounded-[3px] border border-error/40 bg-error/[0.08] text-error">
          <AlertTriangle size={16} strokeWidth={1.5} />
        </div>
        <div className="font-mono text-[15px] font-bold leading-tight text-ink-hi">FastManager could not reach its backend</div>
        <p className="mt-2 break-words text-[11.5px] leading-relaxed text-ink-mid">{message}</p>
        <button type="button" className="btn-primary mx-auto mt-4" onClick={onRetry}>
          <RefreshCw size={13} strokeWidth={1.5} /> Try again
        </button>
      </div>
    </div>
  );
}

export default function App() {
  const ready = useAppStore((s) => s.ready);
  const backendError = useAppStore((s) => s.backendError);
  const fatal = useAppStore((s) => s.fatal);
  const init = useAppStore((s) => s.init);
  useAppearance();

  useEffect(() => {
    init();
  }, [init]);

  const retry = () => {
    useAppStore.setState({ ready: false, backendError: null, fatal: null });
    init();
  };

  return (
    <div className="flex h-full w-full flex-col overflow-hidden bg-black text-ink-hi">
      <Titlebar />
      <ClosePrompt />

      {!ready ? (
        <div className="relative min-h-0 flex-1 overflow-hidden">
          <Splash />
        </div>
      ) : backendError || fatal ? (
        <div className="relative min-h-0 flex-1 overflow-hidden">
          <FatalScreen message={backendError ?? fatal ?? "Unknown error"} onRetry={retry} />
        </div>
      ) : (
        <div className="relative flex min-h-0 flex-1 overflow-hidden">
          <Sidebar />
          <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
            <Topbar />
            <main className="relative flex-1 overflow-y-auto bg-black">
              <div className="mx-auto w-full max-w-[1180px] px-5 py-5 lg:px-7">
                <Page />
              </div>
            </main>
          </div>
          <AddDownloadModal />
          <DownloadDetailModal />
          <TorrentDetailModal />
          <ConfirmDialog />
          <ShutdownPrompt />
          <Toasts />
        </div>
      )}
    </div>
  );
}
