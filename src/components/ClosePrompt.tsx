import { ArrowDownToLine, Power } from "lucide-react";
import { useEffect, useState } from "react";
import { api, isTauri } from "../services/api";
import { useAppStore } from "../stores/appStore";
import { Modal } from "./Modal";
import { Toggle } from "./Toggle";

/**
 * Intercepts the window close request so closing can either hide FastManager
 * to the system tray (keeping downloads and seeding alive) or exit fully.
 */
export function ClosePrompt() {
  const [open, setOpen] = useState(false);
  const [remember, setRemember] = useState(false);
  const [busy, setBusy] = useState<"tray" | "quit" | null>(null);
  const pushToast = useAppStore((s) => s.pushToast);
  const applySettings = useAppStore((s) => s.applySettings);

  useEffect(() => {
    if (!isTauri) return;
    let unlisten: (() => void) | undefined;
    let disposed = false;
    import("@tauri-apps/api/window")
      .then(async ({ getCurrentWindow }) => {
        if (disposed) return;
        unlisten = await getCurrentWindow().onCloseRequested((event) => {
          event.preventDefault();
          const behavior = useAppStore.getState().settings?.closeBehavior ?? "ask";
          if (behavior === "tray") {
            void api.hideToTray().catch(() => {});
            return;
          }
          if (behavior === "quit") {
            void api.quitApp().catch(() => {});
            return;
          }
          setRemember(false);
          setOpen(true);
        });
      })
      .catch(() => {
        // ignore in browser preview
      });
    return () => {
      disposed = true;
      if (unlisten) unlisten();
    };
  }, []);

  const choose = async (action: "tray" | "quit") => {
    if (busy) return;
    setBusy(action);
    const settings = useAppStore.getState().settings;
    if (remember && settings) {
      try {
        const next = await api.updateSettings({ ...settings, closeBehavior: action });
        applySettings(next);
      } catch (e) {
        pushToast("error", "Could not save close preference", e instanceof Error ? e.message : String(e));
      }
    }
    setBusy(null);
    setOpen(false);
    if (action === "tray") {
      await api.hideToTray().catch(() => {});
    } else {
      await api.quitApp().catch(() => {});
    }
  };

  return (
    <Modal
      open={open}
      onClose={() => !busy && setOpen(false)}
      title="Close FastManager"
      icon={<Power size={16} strokeWidth={1.5} />}
      iconTone="accent"
      widthClass="max-w-md"
      footer={
        <>
          <button type="button" className="btn-secondary" onClick={() => choose("tray")} disabled={busy !== null}>
            <ArrowDownToLine size={13} strokeWidth={1.5} />
            {busy === "tray" ? "Moving to tray…" : "Run in background"}
          </button>
          <button type="button" className="btn-danger" onClick={() => choose("quit")} disabled={busy !== null}>
            <Power size={13} strokeWidth={1.5} />
            {busy === "quit" ? "Quitting…" : "Quit FastManager"}
          </button>
        </>
      }
    >
      <p className="text-[12.5px] leading-relaxed text-ink-mid">
        Keep FastManager running in the system tray so downloads and seeding continue, or quit completely.
      </p>
      <div className="mt-4 flex items-center justify-between gap-4 rounded-[3px] border border-line bg-raised px-3 py-2.5">
        <div className="min-w-0">
          <div className="text-[12.5px] font-medium text-ink-hi">Remember my choice</div>
          <div className="mt-0.5 text-[10.5px] leading-relaxed text-ink-low">
            Use this action every time FastManager closes. You can change it later in Settings.
          </div>
        </div>
        <Toggle checked={remember} onChange={setRemember} label="Remember my choice" />
      </div>
    </Modal>
  );
}
