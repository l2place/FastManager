import { cn } from "../lib/format";

/** Pixel twin-chevron brand mark (public/icons/logo-mark.png, generated from scripts/logo-source.png). */
export function LogoMark({ size = 34, className }: { size?: number; className?: string }) {
  return (
    <img
      src="/icons/logo-mark.png"
      width={size}
      height={size}
      className={cn("shrink-0 select-none", className)}
      alt=""
      draggable={false}
      aria-hidden="true"
    />
  );
}

export function Logo({
  size = 34,
  compact = false,
  subline = true,
}: {
  size?: number;
  compact?: boolean;
  subline?: boolean;
}) {
  return (
    <div className="flex min-w-0 items-center gap-2.5">
      <LogoMark size={size} />
      {!compact && (
        <div className="flex min-w-0 flex-col leading-none">
          <span className="whitespace-nowrap font-mono text-[15px] font-bold leading-none text-ink-hi">FastManager</span>
          {subline && (
            <span className="mt-1.5 whitespace-nowrap text-[9px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">
              Desktop Download Manager
            </span>
          )}
        </div>
      )}
    </div>
  );
}
