import { AlertCircle, CheckCircle2, Info, TriangleAlert, X } from "lucide-react";
import { useAppStore } from "../stores/appStore";

const ICONS = {
  success: CheckCircle2,
  error: AlertCircle,
  warning: TriangleAlert,
  info: Info,
};

const COLORS = {
  success: "text-emerald-300 border-emerald-400/25",
  error: "text-ember-400 border-ember/35",
  warning: "text-amber-300 border-amber-400/25",
  info: "text-sky-300 border-sky-400/25",
};

export function Toasts() {
  const toasts = useAppStore((s) => s.toasts);
  const dismiss = useAppStore((s) => s.dismissToast);
  if (toasts.length === 0) return null;
  return (
    <div className="pointer-events-none fixed bottom-4 right-4 z-[120] flex w-[340px] flex-col gap-2">
      {toasts.map((t) => {
        const Icon = ICONS[t.kind] ?? Info;
        return (
          <div
            key={t.id}
            className="pointer-events-auto flex items-start gap-3 rounded-xl border border-line-strong bg-noir-800/95 p-3 shadow-float backdrop-blur-xl animate-fade-up"
            role="status"
          >
            <div className={`mt-0.5 flex h-7 w-7 shrink-0 items-center justify-center rounded-lg border ${COLORS[t.kind] ?? COLORS.info} bg-white/[0.03]`}>
              <Icon size={15} />
            </div>
            <div className="min-w-0 flex-1">
              <div className="text-[12.5px] font-semibold text-white">{t.title}</div>
              {t.body && <div className="mt-0.5 break-words text-[11.5px] leading-relaxed text-ink-mid">{t.body}</div>}
            </div>
            <button type="button" className="icon-btn h-6 w-6 shrink-0" onClick={() => dismiss(t.id)} aria-label="Dismiss notification">
              <X size={13} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
