/** Color math for the theme: pure, so it is testable without a DOM. */
export type Rgb = [number, number, number];
export type Hsv = [h: number, s: number, v: number];

/** The colors the user picks. Every other color token is derived from these. */
export interface ThemeColors {
  accent: string;
  background: string;
  text: string;
  meterLow: string;
  meterMid: string;
  meterHigh: string;
  mute: string;
  solo: string;
}

/** Must match src/styles/tokens.css (checked by color.test.ts). */
export const DEFAULT_COLORS: ThemeColors = {
  accent: "#ffb020",
  background: "#121317",
  text: "#e8eaed",
  meterLow: "#2bd96a",
  meterMid: "#f5b800",
  meterHigh: "#ff453a",
  mute: "#e5484d",
  solo: "#ffb224",
};

export const COLOR_KEYS = Object.keys(DEFAULT_COLORS) as (keyof ThemeColors)[];

/** "#abc", "abc", "#AABBCC" → "#aabbcc"; null when it is not a color. */
export function normalizeHex(s: unknown): string | null {
  if (typeof s !== "string") return null;
  const m = /^#?([0-9a-f]{3}|[0-9a-f]{6})$/i.exec(s.trim());
  if (!m) return null;
  const h = m[1]!.toLowerCase();
  return "#" + (h.length === 3 ? [...h].map((c) => c + c).join("") : h);
}

export function hexToRgb(hex: string): Rgb {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function rgbToHex(rgb: Rgb): string {
  return "#" + rgb.map((c) => Math.round(c).toString(16).padStart(2, "0")).join("");
}

/** Hue 0–360, saturation and value 0–1. */
export function hexToHsv(hex: string): Hsv {
  const [r, g, b] = hexToRgb(hex).map((c) => c / 255) as Rgb;
  const max = Math.max(r, g, b);
  const d = max - Math.min(r, g, b);
  let h = 0;
  if (d > 0) {
    if (max === r) h = ((g - b) / d + 6) % 6;
    else if (max === g) h = (b - r) / d + 2;
    else h = (r - g) / d + 4;
  }
  return [h * 60, max === 0 ? 0 : d / max, max];
}

export function hsvToHex([h, s, v]: Hsv): string {
  const f = (n: number) => {
    const k = (n + h / 60) % 6;
    return 255 * (v - v * s * Math.max(0, Math.min(k, 4 - k, 1)));
  };
  return rgbToHex([f(5), f(3), f(1)]);
}

export function mix(a: string, b: string, t: number): string {
  const x = hexToRgb(a);
  const y = hexToRgb(b);
  return rgbToHex(x.map((c, i) => c + (y[i]! - c) * t) as Rgb);
}

function luminance(hex: string): number {
  const [r, g, b] = hexToRgb(hex).map((c) => {
    const x = c / 255;
    return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4;
  }) as Rgb;
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

/** WCAG contrast ratio, 1–21. */
export function contrast(a: string, b: string): number {
  const x = luminance(a);
  const y = luminance(b);
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
}

/** Whichever of near-black / white reads better on `hex`. */
export function inkOn(hex: string): string {
  return contrast(hex, "#101010") >= contrast(hex, "#ffffff") ? "#101010" : "#ffffff";
}

/** `hex`, moved toward black or white just far enough to be read as text. */
export function readableOn(hex: string, background: string): string {
  const ink = inkOn(background);
  for (let t = 0; t < 1; t += 0.1) {
    const c = mix(hex, ink, t);
    if (contrast(c, background) >= 4.5) return c;
  }
  return ink;
}

/** Below this the mixer, and the panel that would fix it, cannot be read. */
export const MIN_TEXT_CONTRAST = 3;

export function parseColors(raw: unknown): ThemeColors {
  const saved = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const out = { ...DEFAULT_COLORS };
  for (const k of COLOR_KEYS) out[k] = normalizeHex(saved[k]) ?? out[k];
  return out;
}

/** CSS custom properties to set over tokens.css. A color left at its default
 *  overrides nothing, so the stock theme stays exactly as designed. */
export function themeVars(c: ThemeColors): Record<string, string> {
  const vars: Record<string, string> = {};
  const changed = (k: keyof ThemeColors) => c[k] !== DEFAULT_COLORS[k];

  if (changed("accent")) {
    vars["--accent"] = c.accent;
    vars["--accent-hi"] = mix(c.accent, "#ffffff", 0.25);
    vars["--accent-lo"] = mix(c.accent, "#000000", 0.2);
    vars["--accent-glow"] = `rgba(${hexToRgb(c.accent).join(", ")}, 0.14)`;
    vars["--on-accent"] = inkOn(c.accent);
  }

  if (changed("background")) {
    const light = inkOn(c.background) === "#101010";
    const ink = light ? "#000000" : "#ffffff";
    const raise = (t: number) => mix(c.background, ink, t);
    vars["--bg-0"] = mix(c.background, "#000000", light ? 0.12 : 0.42);
    vars["--bg-1"] = c.background;
    vars["--bg-2"] = raise(0.022);
    vars["--bg-3"] = raise(0.055);
    vars["--bg-4"] = raise(0.095);
    vars["--border-0"] = raise(light ? 0.16 : 0.088);
    vars["--border-1"] = raise(light ? 0.26 : 0.15);
    vars["--ink"] = hexToRgb(ink).join(", ");
  }

  if (changed("background") || changed("text")) {
    const text = contrast(c.text, c.background) >= MIN_TEXT_CONTRAST ? c.text : inkOn(c.background);
    vars["--text-1"] = text;
    vars["--text-2"] = mix(text, c.background, 0.28);
    vars["--text-3"] = mix(text, c.background, 0.46);
  }

  if (changed("meterLow")) vars["--meter-green"] = c.meterLow;
  if (changed("meterMid")) vars["--meter-amber"] = c.meterMid;
  if (changed("meterHigh")) {
    vars["--meter-red"] = c.meterHigh;
    vars["--clip"] = c.meterHigh;
  }
  if (changed("mute")) {
    vars["--mute"] = c.mute;
    vars["--on-mute"] = inkOn(c.mute);
  }
  if (changed("solo")) {
    vars["--solo"] = c.solo;
    vars["--on-solo"] = inkOn(c.solo);
  }
  return vars;
}

const preset = (name: string, c: Partial<ThemeColors> = {}) => ({ name, colors: { ...DEFAULT_COLORS, ...c } });

export const PRESETS: { name: string; colors: ThemeColors }[] = [
  preset("Amber"),
  preset("Ice", { accent: "#4cc2ff", background: "#0f141b", meterLow: "#35c9d6" }),
  preset("Potato", { accent: "#6fd3a8", background: "#1c2730", text: "#dfe9ee" }),
  preset("Violet", { accent: "#b18cff", background: "#15121d", meterLow: "#7c8cff", meterMid: "#d77bff" }),
  preset("Crimson", { accent: "#ff5c6c", background: "#171012", solo: "#ffd166" }),
  preset("Light", {
    accent: "#b85c00",
    background: "#eceef1",
    text: "#1b1d21",
    meterLow: "#14994a",
    meterMid: "#c98a00",
    meterHigh: "#d92d20",
  }),
];
