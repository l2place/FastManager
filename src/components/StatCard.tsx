import type { LucideIcon } from "lucide-react";
import type { ReactNode } from "react";

interface StatCardProps {
  label: string;
  value: ReactNode;
  sub?: ReactNode;
  icon: LucideIcon;
  accent?: boolean;
}

export function StatCard({ label, value, sub, icon: Icon, accent }: StatCardProps) {
  return (
    <div className="card density-pad flex items-start justify-between gap-3 p-4">
      <div className="min-w-0">
        <div className="text-[11.5px] font-medium text-ink-low">{label}</div>
        <div className="mt-1.5 font-display text-[22px] font-extrabold leading-none tracking-[-0.02em] text-white tabular-nums">
          {value}
        </div>
        {sub && <div className="mt-1.5 truncate text-[11px] text-ink-low">{sub}</div>}
      </div>
      <div
        className={`flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border ${
          accent ? "border-ember/30 bg-ember/10 text-ember-400" : "border-line bg-white/[0.03] text-ink-mid"
        }`}
      >
        <Icon size={15.5} strokeWidth={1.9} />
      </div>
    </div>
  );
}
