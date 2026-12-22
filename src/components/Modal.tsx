import { X } from "lucide-react";
import { useEffect, type ReactNode } from "react";
import { cn } from "../lib/format";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  title?: ReactNode;
  subtitle?: ReactNode;
  icon?: ReactNode;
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
        <div className="pointer-events-none absolute inset-x-0 top-0 h-24 bg-gradient-to-b from-ember/[0.08] to-transparent" />
        {(title || icon) && (
          <div className="relative flex items-start justify-between gap-4 border-b border-line px-5 py-4">
            <div className="flex items-center gap-3 min-w-0">
              {icon && (
                <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl border border-ember/30 bg-ember/10 text-ember-400">
                  {icon}
                </div>
              )}
              <div className="min-w-0">
                <div className="font-display text-[16px] font-bold tracking-[-0.01em] text-white">{title}</div>
                {subtitle && <div className="mt-0.5 text-[12px] text-ink-low">{subtitle}</div>}
              </div>
            </div>
            <button type="button" className="icon-btn shrink-0" onClick={onClose} aria-label="Close dialog">
              <X size={17} />
            </button>
          </div>
        )}
        <div className={cn("relative flex-1 overflow-y-auto", bodyClass ?? "px-5 py-4")}>{children}</div>
        {footer && (
          <div className="relative flex items-center justify-end gap-2 border-t border-line bg-black/20 px-5 py-3.5">
            {footer}
          </div>
        )}
      </div>
    </div>
  );
}
