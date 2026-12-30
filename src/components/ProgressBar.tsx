import { cn } from "../lib/format";

interface ProgressBarProps {
  value: number; // 0..100
  status?: string;
  className?: string;
  thin?: boolean;
}

export function ProgressBar({ value, status, className, thin }: ProgressBarProps) {
  const clamped = Math.min(100, Math.max(0, value));
  const failed = status === "failed" || status === "error";
  const done = status === "completed" || status === "seeding";
  const warned = status === "paused" || status === "stopped" || status === "queued";
  return (
    <div
      className={cn("progress-track", thin && "h-[3px]", className)}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(clamped)}
    >
      <div
        className={cn(
          "progress-fill",
          failed ? "is-failed" : done ? "is-done" : warned ? "is-warn" : "is-active"
        )}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}
