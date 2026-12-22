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
      className={cn("toggle", disabled && "opacity-40 pointer-events-none")}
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
    <div className={cn("flex items-center justify-between gap-6 py-3 border-b border-line last:border-b-0", className)}>
      <div className="min-w-0">
        <div className="text-[13px] font-medium text-white">{title}</div>
        {description && <div className="mt-0.5 text-[11.5px] leading-relaxed text-ink-low">{description}</div>}
      </div>
      <div className="shrink-0 flex items-center gap-2">{children}</div>
    </div>
  );
}
