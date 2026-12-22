import { Minus, Square, X, Copy } from "lucide-react";
import { useEffect, useState } from "react";
import { isTauri } from "../services/api";

/** Native window controls for the frameless Tauri window. */
export function WindowControls() {
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauri) return;
    let win: any;
    let unlisten: (() => void) | undefined;
    (async () => {
      try {
        const mod = await import("@tauri-apps/api/window");
        win = mod.getCurrentWindow();
        setMaximized(await win.isMaximized());
        unlisten = await win.onResized(async () => {
          try {
            setMaximized(await win.isMaximized());
          } catch {
            // window may be closing
          }
        });
      } catch {
        // ignore in browser preview
      }
    })();
    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const act = async (fn: (w: any) => Promise<unknown>) => {
    if (!isTauri) return;
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      await fn(getCurrentWindow());
    } catch {
      // ignore
    }
  };

  if (!isTauri) return null;

  return (
    <div className="no-drag flex items-center gap-0.5">
      <button
        type="button"
        className="flex h-8 w-9 items-center justify-center rounded-lg text-ink-mid transition-colors hover:bg-white/[0.07] hover:text-white"
        onClick={() => act((w) => w.minimize())}
        aria-label="Minimize window"
        title="Minimize"
      >
        <Minus size={15} />
      </button>
      <button
        type="button"
        className="flex h-8 w-9 items-center justify-center rounded-lg text-ink-mid transition-colors hover:bg-white/[0.07] hover:text-white"
        onClick={() => act((w) => w.toggleMaximize())}
        aria-label={maximized ? "Restore window" : "Maximize window"}
        title={maximized ? "Restore" : "Maximize"}
      >
        {maximized ? <Copy size={13} className="-scale-x-100" /> : <Square size={12.5} />}
      </button>
      <button
        type="button"
        className="flex h-8 w-9 items-center justify-center rounded-lg text-ink-mid transition-colors hover:bg-ember hover:text-white"
        onClick={() => act((w) => w.close())}
        aria-label="Close window"
        title="Close"
      >
        <X size={16} />
      </button>
    </div>
  );
}
