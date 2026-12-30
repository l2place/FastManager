const PANEL_RGB: [number, number, number] = [10, 10, 10];

export const DEFAULT_ACCENT = "#5865F2";
export const ACCENT_PRESETS = [
  { name: "Blurple", value: "#5865F2" },
  { name: "Blue", value: "#3B82F6" },
  { name: "Cyan", value: "#22D3EE" },
  { name: "Violet", value: "#8B5CF6" },
  { name: "Rose", value: "#F43F5E" },
  { name: "Amber", value: "#F59E0B" },
] as const;

/** Old Ember Noir defaults that should boot on Blurple once after the redesign. */
const LEGACY_ACCENTS = new Set(["#EF233C", "#E11D48", "#DC2626", "#FF2D55"]);

export function normalizeAccent(hex: string | null | undefined): string {
  const clean = (hex ?? "").trim().toUpperCase();
  if (!/^#[0-9A-F]{6}$/.test(clean)) return DEFAULT_ACCENT;
  if (LEGACY_ACCENTS.has(clean)) return DEFAULT_ACCENT;
  return clean;
}

export function hexToRgb(hex: string): [number, number, number] {
  const clean = normalizeAccent(hex).replace("#", "");
  const num = parseInt(clean.slice(0, 6), 16);
  if (isNaN(num)) return [88, 101, 242];
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function mix(rgb: [number, number, number], target: [number, number, number], t: number): [number, number, number] {
  return rgb.map((v, i) => Math.round(v + (target[i] - v) * t)) as [number, number, number];
}

function triple(rgb: [number, number, number]): string {
  return `${rgb[0]} ${rgb[1]} ${rgb[2]}`;
}

export function applyAccent(hex: string) {
  const root = document.documentElement;
  const rgb = hexToRgb(hex);
  // Soft fill is the accent laid over the panel colour at ~9% (blurple -> #11121F).
  const soft = mix(PANEL_RGB, rgb, 0.09);
  const hover = mix(rgb, [0, 0, 0], 0.19);
  const pressed = mix(rgb, [0, 0, 0], 0.34);
  root.style.setProperty("--accent-rgb", triple(rgb));
  root.style.setProperty("--accent-soft-rgb", triple(soft));
  root.style.setProperty("--accent-hover-rgb", triple(hover));
  root.style.setProperty("--accent-pressed-rgb", triple(pressed));
}
