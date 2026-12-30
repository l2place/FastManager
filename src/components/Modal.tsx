import { X } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { cn } from "../lib/format";

type IconTone = "neutral" | "accent" | "danger" | "warn";

const ICON_TONES: Record<IconTone, string> = {
  neutral: "border-line bg-raised text-ink-mid",
  accent: "border-accent/35 bg-accent-soft text-accent",
  danger: "border-error/40 bg-error/[0.08] text-error",
  warn: "border-warn/40 bg-warn/[0.08] text-warn",
};

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title?: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
  iconBare?: boolean;
  iconTone?: IconTone;
  children: ReactNode;
  footer?: ReactNode;
  widthClass?: string;
  bodyClass?: string;
}

export function Modal({
  open,
  onClose,
  title,
  subtitle,
  icon,
  iconBare,
  iconTone = "neutral",
  children,
  footer,
  widthClass = "max-w-2xl",
  bodyClass,
}: ModalProps) {
  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, onClose]);

  if (!open) return null;

  return (
    <div
      className="modal-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
      role="dialog"
      aria-modal="true"
    >
      <div className={cn("modal", widthClass)}>
        {(title || icon) && (
          <div className="flex items-start justify-between gap-4 border-b border-line px-5 py-3.5">
            <div className="flex min-w-0 items-center gap-3">
              {icon &&
                (iconBare ? (
                  <div className="shrink-0">{icon}</div>
                ) : (
                  <div className={cn("flex h-9 w-9 shrink-0 items-center justify-center rounded-[3px] border", ICON_TONES[iconTone])}>
                    {icon}
                  </div>
                ))}
              <div className="min-w-0">
                <div className="font-mono text-[15px] font-bold leading-tight text-ink-hi">{title}</div>
                {subtitle && <div className="mt-1 text-[10.5px] leading-snug text-ink-low">{subtitle}</div>}
              </div>
            </div>
            <button
              type="button"
              className="icon-btn -mr-1.5 -mt-0.5 h-8 w-8 shrink-0"
              onClick={onClose}
              aria-label="Close dialog"
            >
              <X size={16} strokeWidth={1.5} />
            </button>
          </div>
        )}
        <div className={cn("relative flex-1 overflow-y-auto", bodyClass ?? "px-5 py-4")}>{children}</div>
        {footer && (
          <div className="flex items-center justify-end gap-2 border-t border-line bg-panel px-5 py-3">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
