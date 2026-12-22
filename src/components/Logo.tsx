import { useId } from "react";
import { cn } from "../lib/format";

export function LogoMark({ size = 34, className }: { size?: number; className?: string }) {
  const id = useId().replace(/:/g, "");
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className={cn("shrink-0 drop-shadow-[0_0_14px_rgba(239,35,60,0.35)]", className)}
      aria-hidden="true"
    >
      <defs>
        <linearGradient id={`bg-${id}`} x1="0" y1="0" x2="0" y2="64" gradientUnits="userSpaceOnUse">
          <stop stopColor="#1E080B" />
          <stop offset="1" stopColor="#060606" />
        </linearGradient>
        <linearGradient id={`mk-${id}`} x1="0" y1="14" x2="0" y2="56" gradientUnits="userSpaceOnUse">
          <stop stopColor="#FF4757" />
          <stop offset="0.55" stopColor="#EF233C" />
          <stop offset="1" stopColor="#B31223" />
        </linearGradient>
      </defs>
      <rect width="64" height="64" rx="15" fill={`url(#bg-${id})`} />
      <rect x="0.75" y="0.75" width="62.5" height="62.5" rx="14.25" stroke="rgba(255,255,255,0.08)" strokeWidth="1.5" fill="none" />
      <path d="M15 17L32 34L49 17V25.5L32 42.5L15 25.5V17Z" fill={`url(#mk-${id})`} />
      <path d="M15 31.5L32 48.5L49 31.5V40L32 57L15 40V31.5Z" fill={`url(#mk-${id})`} />
    </svg>
  );
}

export function Logo({ size = 34, compact = false }: { size?: number; compact?: boolean }) {
  return (
    <div className="flex items-center gap-2.5 min-w-0">
      <LogoMark size={size} />
      {!compact && (
        <div className="flex flex-col leading-none min-w-0">
          <span className="font-display text-[17px] font-extrabold tracking-[-0.03em] text-white whitespace-nowrap">
            Fast<span className="text-ember-400">Manager</span>
          </span>
          <span className="mt-1 text-[8px] font-semibold uppercase tracking-[0.16em] text-ink-low whitespace-nowrap">
            Desktop Download Manager
          </span>
        </div>
      )}
    </div>
  );
}
