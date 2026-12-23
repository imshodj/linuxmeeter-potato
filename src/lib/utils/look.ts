/** Look preferences: pure, so they are testable without a DOM. */
import type { BusId } from "../types";
import { normalizeHex } from "./color";

export const METER_STYLES = ["flat", "smooth", "led"] as const;
export type MeterStyle = (typeof METER_STYLES)[number];
export type StripKey = `s:${number}` | `b:${BusId}`;

/** Offered for strips. No red: that means muted or clipping. */
export const STRIP_COLORS = ["#4cc2ff", "#35d0ba", "#8bd450", "#f2c53d", "#ff9447", "#ff7ab8", "#c08cff", "#8094ff"];

export interface Look {
  meters: MeterStyle;
  /** Shaded fader caps and knobs, and a lit fader track. */
  shaded: boolean;
  stripColors: boolean;
  /** Picked colors; a strip without one gets its default. */
  colors: Record<string, string>;
}

export const DEFAULT_LOOK: Look = { meters: "smooth", shaded: true, stripColors: true, colors: {} };

export function parseLook(raw: unknown): Look {
  const o = (raw && typeof raw === "object" ? raw : {}) as Record<string, unknown>;
  const flag = (v: unknown, d: boolean) => (typeof v === "boolean" ? v : d);
  const colors: Record<string, string> = {};
  for (const [k, v] of Object.entries(o.colors && typeof o.colors === "object" ? o.colors : {})) {
    const hex = normalizeHex(v);
    if (hex) colors[k] = hex;
  }
  return {
    meters: METER_STYLES.find((m) => m === o.meters) ?? DEFAULT_LOOK.meters,
    shaded: flag(o.shaded, DEFAULT_LOOK.shaded),
    stripColors: flag(o.stripColors, DEFAULT_LOOK.stripColors),
    colors,
  };
}

/** Inputs walk the palette from the start, outputs from halfway, so the first
 *  input and the first output never match. */
export function defaultStripColor(key: StripKey): string {
  const id = key.slice(2);
  const n = STRIP_COLORS.length;
  const i = key.startsWith("s:") ? Number(id) - 1 : ["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"].indexOf(id) + n / 2;
  return STRIP_COLORS[((i % n) + n) % n] ?? STRIP_COLORS[0]!;
}
