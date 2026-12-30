import { AlertCircle, CheckCircle2, Info, TriangleAlert, X } from "lucide-react";
import { cn } from "../lib/format";
import { useAppStore } from "../stores/appStore";

const TONES = {
  success: {
    icon: CheckCircle2,
    tile: "border-ok/40 bg-ok/[0.08] text-ok",
    card: "border-ok/40",
  },
  error: {
    icon: AlertCircle,
    tile: "border-error/45 bg-error/[0.09] text-error",
    card: "border-error/45",
  },
  warning: {
    icon: TriangleAlert,
    tile: "border-warn/40 bg-warn/[0.08] text-warn",
    card: "border-warn/40",
  },
  info: {
    icon: Info,
    tile: "border-accent/40 bg-accent-soft text-accent",
    card: "border-line-strong",
  },
} as const;

export function Toasts() {
  const toasts = useAppStore((s) => s.toasts);
  const dismiss = useAppStore((s) => s.dismissToast);
  if (toasts.length === 0) return null;
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[120] flex w-[340px] flex-col gap-2">
      {toasts.map((t) => {
        const tone = TONES[t.kind as keyof typeof TONES] ?? TONES.info;
        const Icon = tone.icon;
        return (
          <div
            key={t.id}
            className={cn("pointer-events-auto flex animate-fade-in items-start gap-3 rounded-[4px] border bg-raised p-3", tone.card)}
            role="status"
          >
            <div className={cn("mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-[3px] border", tone.tile)}>
              <Icon size={14} strokeWidth={1.5} />
            </div>
            <div className="min-w-0 flex-1">
              <div className="text-[12px] font-medium leading-snug text-ink-hi">{t.title}</div>
              {t.body && <div className="mt-0.5 break-words text-[10.5px] leading-relaxed text-ink-mid">{t.body}</div>}
            </div>
            <button
              type="button"
              className="icon-btn -mr-1 -mt-1 h-7 w-7 shrink-0"
              onClick={() => dismiss(t.id)}
              aria-label="Dismiss notification"
            >
              <X size={13} strokeWidth={1.5} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
