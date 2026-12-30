import type { ReactNode } from "react";
import { cn } from "../lib/format";

export type Tone = "accent" | "ok" | "warn" | "error" | "neutral";

const TONES: Record<Tone, string> = {
  accent: "border-accent/40 bg-accent/[0.08] text-accent",
  ok: "border-ok/40 bg-ok/[0.08] text-ok",
  warn: "border-warn/40 bg-warn/[0.08] text-warn",
  error: "border-error/45 bg-error/[0.09] text-error",
  neutral: "border-line bg-field text-ink-mid",
};

interface StatusPillProps {
  tone: Tone;
  children: ReactNode;
  dot?: boolean;
  className?: string;
}

/** Compact status chip: always colour + dot + word. */
export function StatusPill({ tone, children, dot = true, className }: StatusPillProps) {
  return (
    <span
      className={cn(
        "inline-flex h-5 shrink-0 items-center gap-1.5 whitespace-nowrap rounded-[3px] border px-1.5 text-[10px] font-medium leading-none",
        TONES[tone],
        className
      )}
    >
      {dot && <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-current" aria-hidden="true" />}
      {children}
    </span>
  );
}

export function downloadStatusTone(status: string): Tone {
  switch (status) {
    case "downloading":
      return "accent";
    case "queued":
      return "warn";
    case "completed":
      return "ok";
    case "paused":
    case "stopped":
      return "warn";
    case "failed":
      return "error";
    default:
      return "neutral";
  }
}

export function torrentStatusTone(status: string): Tone {
  switch (status) {
    case "downloading":
    case "checking":
    case "metadata":
      return "accent";
    case "seeding":
    case "completed":
      return "ok";
    case "paused":
    case "stopped":
      return "warn";
    case "error":
    case "failed":
      return "error";
    default:
      return "neutral";
  }
}

export function eventTone(event: string): Tone {
  if (event.includes("fail") || event === "error") return "error";
  if (event === "completed" || event === "verified" || event === "extracted") return "ok";
  if (event === "paused" || event === "stopped") return "warn";
  if (event === "added" || event === "restarted" || event === "resumed") return "accent";
  return "neutral";
}
