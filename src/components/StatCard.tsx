import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import { cn } from "../lib/format";

interface StatCardProps {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  icon: LucideIcon;
  accent?: boolean;
}

export function StatCard({ label, value, sub, icon: Icon, accent }: StatCardProps) {
  return (
    <div className="stat-card density-pad flex items-start justify-between gap-2.5 p-3.5">
      <div className="min-w-0">
        <div className="text-[10.5px] font-medium uppercase leading-[1.35] tracking-[0.08em] text-ink-low">{label}</div>
        <div className="mt-2 font-mono text-[20px] font-bold leading-none text-ink-hi tabular-nums">{value}</div>
        {sub && <div className="mt-2 text-[10.5px] leading-snug text-ink-low">{sub}</div>}
      </div>
      <div
        className={cn(
          "flex h-7 w-7 shrink-0 items-center justify-center rounded-[3px] border",
          accent ? "border-accent/35 bg-accent-soft text-accent" : "border-line bg-field text-ink-mid"
        )}
      >
        <Icon size={14} strokeWidth={1.5} />
      </div>
    </div>
  );
}
