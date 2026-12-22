/** @type {import('tailwindcss').Config} */
export default {
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        noir: {
          950: "#050505",
          900: "#0A0A0A",
          850: "#0D0D0D",
          800: "#101010",
          750: "#131313",
          700: "#151515",
          600: "#1C1C1E",
          500: "#26262A",
        },
        ember: {
          DEFAULT: "rgb(var(--accent-rgb) / <alpha-value>)",
          600: "rgb(var(--accent-hover-rgb) / <alpha-value>)",
          700: "#A8121F",
          400: "rgb(var(--accent-soft-rgb) / <alpha-value>)",
        },
        ink: {
          hi: "#FFFFFF",
          mid: "#A1A1AA",
          low: "#71717A",
          faint: "#52525B",
        },
        line: "rgba(255,255,255,0.08)",
        "line-strong": "rgba(255,255,255,0.14)",
      },
      fontFamily: {
        display: ["Manrope", "Inter", "system-ui", "sans-serif"],
        sans: ["Inter", "system-ui", "-apple-system", "Segoe UI", "sans-serif"],
        mono: ["JetBrains Mono", "Cascadia Code", "Consolas", "monospace"],
      },
      boxShadow: {
        glow: "0 0 24px -4px color-mix(in srgb, var(--accent) 55%, transparent)",
        "glow-sm": "0 0 12px -2px color-mix(in srgb, var(--accent) 50%, transparent)",
        "glow-lg": "0 0 60px -10px color-mix(in srgb, var(--accent) 65%, transparent)",
        card: "0 18px 40px -24px rgba(0,0,0,0.9), inset 0 1px 0 rgba(255,255,255,0.03)",
        float: "0 24px 60px -20px rgba(0,0,0,0.85)",
      },
      keyframes: {
        "fade-up": {
          "0%": { opacity: "0", transform: "translateY(10px)" },
          "100%": { opacity: "1", transform: "translateY(0)" },
        },
        "fade-in": {
          "0%": { opacity: "0" },
          "100%": { opacity: "1" },
        },
        "scale-in": {
          "0%": { opacity: "0", transform: "scale(0.97) translateY(6px)" },
          "100%": { opacity: "1", transform: "scale(1) translateY(0)" },
        },
        shimmer: {
          "0%": { transform: "translateX(-100%)" },
          "100%": { transform: "translateX(260%)" },
        },
        "pulse-soft": {
          "0%, 100%": { opacity: "1" },
          "50%": { opacity: "0.55" },
        },
        "border-spin": {
          "0%": { backgroundPosition: "0% 50%" },
          "100%": { backgroundPosition: "200% 50%" },
        },
        "float-slow": {
          "0%, 100%": { transform: "translateY(0)" },
          "50%": { transform: "translateY(-6px)" },
        },
      },
      animation: {
        "fade-up": "fade-up 0.45s cubic-bezier(0.16, 1, 0.3, 1) both",
        "fade-in": "fade-in 0.25s ease-out both",
        "scale-in": "scale-in 0.22s cubic-bezier(0.16, 1, 0.3, 1) both",
        shimmer: "shimmer 1.8s linear infinite",
        "pulse-soft": "pulse-soft 1.8s ease-in-out infinite",
        "border-spin": "border-spin 3.5s linear infinite",
        "float-slow": "float-slow 5s ease-in-out infinite",
      },
    },
  },
  plugins: [],
};
