import { cn } from "../lib/format";

interface ProgressBarProps {
  value: number; // 0..100
  status?: string;
  className?: string;
  thin?: boolean;
}

export function ProgressBar({ value, status, className, thin }: ProgressBarProps) {
  const clamped = Math.min(100, Math.max(0, value));
  const active = status === "downloading" || status === "seeding" || status === "checking";
  const done = status === "completed";
  const failed = status === "failed" || status === "error";
  return (
    <div
      className={cn("progress-track", thin && "h-1", className)}
      role="progressbar"
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(clamped)}
    >
      <div
        className={cn("progress-fill", active && "is-active", done && "is-done", failed && "is-failed")}
        style={{ width: `${clamped}%` }}
      />
    </div>
  );
}
