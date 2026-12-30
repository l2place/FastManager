import { ArrowDownToLine, Minus, X } from "lucide-react";
import { api, isTauri } from "../services/api";

const HIT =
  "group relative flex h-9 w-10 items-center justify-center outline-none focus-visible:outline focus-visible:outline-2 focus-visible:outline-offset-[-2px] focus-visible:outline-accent";
const FILL =
  "pointer-events-none absolute inset-x-0.5 inset-y-1 rounded-[3px] transition-colors duration-150";

/** Native window controls for the frameless, fixed-size Tauri window. */
export function WindowControls() {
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
    <div className="no-drag flex h-full items-center">
      <button
        type="button"
        className={`${HIT} text-ink-mid`}
        onClick={() => act((w) => w.minimize())}
        aria-label="Minimize window"
        title="Minimize"
      >
        <span className={`${FILL} group-hover:bg-field-hover`} aria-hidden="true" />
        <Minus size={14} strokeWidth={1.5} className="relative transition-colors duration-150 group-hover:text-ink-hi" />
      </button>
      <button
        type="button"
        className={`${HIT} text-ink-mid`}
        onClick={() => {
          if (isTauri) void api.hideToTray().catch(() => {});
        }}
        aria-label="Run in background"
        title="Run in background"
      >
        <span className={`${FILL} group-hover:bg-field-hover`} aria-hidden="true" />
        <ArrowDownToLine size={14} strokeWidth={1.5} className="relative transition-colors duration-150 group-hover:text-ink-hi" />
      </button>
      <button
        type="button"
        className={`${HIT} text-ink-mid`}
        onClick={() => act((w) => w.close())}
        aria-label="Close window"
        title="Close"
      >
        <span className={`${FILL} group-hover:bg-error/[0.22]`} aria-hidden="true" />
        <X size={15} strokeWidth={1.5} className="relative transition-colors duration-150 group-hover:text-error" />
      </button>
    </div>
  );
}
