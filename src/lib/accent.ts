/** Applies the accent palette to CSS custom properties (set as "r, g, b" triples
 * so Tailwind opacity modifiers like bg-ember/15 keep working). */
export function hexToRgb(hex: string): [number, number, number] {
  const clean = hex.replace("#", "").trim();
  const full = clean.length === 3 ? clean.split("").map((c) => c + c).join("") : clean;
  const num = parseInt(full.slice(0, 6), 16);
  if (isNaN(num)) return [239, 35, 60];
  return [(num >> 16) & 255, (num >> 8) & 255, num & 255];
}

function mix(rgb: [number, number, number], target: [number, number, number], t: number): [number, number, number] {
  return rgb.map((v, i) => Math.round(v + (target[i] - v) * t)) as [number, number, number];
}

export function applyAccent(hex: string) {
  const root = document.documentElement;
  const rgb = hexToRgb(hex);
  const soft = mix(rgb, [255, 255, 255], 0.2);
  const hover = mix(rgb, [0, 0, 0], 0.2);
  root.style.setProperty("--accent-rgb", `${rgb[0]}, ${rgb[1]}, ${rgb[2]}`);
  root.style.setProperty("--accent-soft-rgb", `${soft[0]}, ${soft[1]}, ${soft[2]}`);
  root.style.setProperty("--accent-hover-rgb", `${hover[0]}, ${hover[1]}, ${hover[2]}`);
}
