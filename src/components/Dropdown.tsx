import { useEffect, useRef, useState, type ReactNode } from "react";
import { cn } from "../lib/format";

interface DropdownProps {
  button: (toggle: () => void, open: boolean) => ReactNode;
  children: (close: () => void) => ReactNode;
  align?: "left" | "right";
  widthClass?: string;
  className?: string;
  menuClass?: string;
}

/** Click-outside / Escape aware dropdown menu. */
export function Dropdown({ button, children, align = "right", widthClass, className, menuClass }: DropdownProps) {
  const [open, setOpen] = useState(false);
  const ref = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const onDown = (e: MouseEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) setOpen(false);
    };
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", onDown);
    document.addEventListener("keydown", onKey);
    return () => {
      document.removeEventListener("mousedown", onDown);
      document.removeEventListener("keydown", onKey);
    };
  }, [open]);

  return (
    <div className={cn("relative", className)} ref={ref}>
      {button(() => setOpen((v) => !v), open)}
      {open && (
        <div
          className={cn(
            "menu",
            align === "right" ? "right-0 top-full mt-1.5" : "left-0 top-full mt-1.5",
            widthClass,
            menuClass
          )}
          role="menu"
        >
          {children(() => setOpen(false))}
        </div>
      )}
    </div>
  );
}
