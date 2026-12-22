import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

interface EmptyStateProps {
  icon: LucideIcon;
  title: string;
  description?: string;
  action?: ReactNode;
  compact?: boolean;
}

export function EmptyState({ icon: Icon, title, description, action, compact }: EmptyStateProps) {
  return (
    <div
      className={`flex flex-col items-center justify-center rounded-2xl border border-dashed border-line text-center ${
        compact ? "py-8 px-4" : "py-14 px-6"
      }`}
    >
      <div className="relative mb-4">
        <div className="absolute inset-0 rounded-2xl bg-ember/25 blur-xl" aria-hidden="true" />
        <div className="relative flex h-12 w-12 items-center justify-center rounded-2xl border border-line-strong bg-noir-800 text-ember-400">
          <Icon size={22} strokeWidth={1.75} />
        </div>
      </div>
      <div className="font-display text-[15px] font-bold text-white">{title}</div>
      {description && <p className="mt-1.5 max-w-sm text-[12.5px] leading-relaxed text-ink-low">{description}</p>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}
