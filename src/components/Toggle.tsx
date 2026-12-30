import { cn } from "../lib/format";

interface ToggleProps {
  checked: boolean;
  onChange: (v: boolean) => void;
  disabled?: boolean;
  label?: string;
}

export function Toggle({ checked, onChange, disabled, label }: ToggleProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      data-on={checked}
      className={cn("toggle", disabled && "pointer-events-none opacity-40")}
      onClick={() => onChange(!checked)}
    />
  );
}

interface SettingRowProps {
  title: string;
  description?: string;
  children: React.ReactNode;
  className?: string;
}

export function SettingRow({ title, description, children, className }: SettingRowProps) {
  return (
    <div className={cn("flex items-center justify-between gap-6 border-b border-line py-3 last:border-b-0", className)}>
      <div className="min-w-0">
        <div className="text-[13px] font-medium text-ink-hi">{title}</div>
        {description && <div className="mt-1 text-[10.5px] leading-relaxed text-ink-low">{description}</div>}
      </div>
      <div className="flex shrink-0 items-center gap-2">{children}</div>
    </div>
  );
}
