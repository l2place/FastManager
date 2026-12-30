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
      className={`flex flex-col items-center justify-center rounded-[4px] border border-dashed border-line bg-panel text-center ${
        compact ? "px-4 py-8" : "px-6 py-14"
      }`}
    >
      <div className="mb-3.5 flex h-10 w-10 items-center justify-center rounded-[3px] border border-line bg-raised text-ink-mid">
        <Icon size={16} strokeWidth={1.5} />
      </div>
      <div className="text-[13px] font-medium text-ink-hi">{title}</div>
      {description && <p className="mt-1.5 max-w-sm text-[11px] leading-relaxed text-ink-low">{description}</p>}
      {action && <div className="mt-4">{action}</div>}
    </div>
  );
}
