/**
 * One-click input presets: gate, compressor, de-esser, AI denoise and the
 * four EQ-panel bands together. The voice-color pad's bands (4–7) are never
 * touched, so a preset keeps whatever color the pad has dialed in.
 */
import type { CompParams, DeessParams, DenoiseParams, EqBand, EqParams, GateParams, StripState } from "./types";

export type PresetId = "voice" | "broadcast" | "podcast" | "music" | "flat";

export interface Preset {
  id: PresetId;
  label: string;
  title: string;
  gate: GateParams;
  comp: CompParams;
  deess: DeessParams;
  /** Only applied on hardware strips with the plugin installed. */
  denoise: Pick<DenoiseParams, "enabled" | "amount" | "voiceGate">;
  /** The four user EQ bands (0–3). */
  bands: EqBand[];
}

const gateOff: GateParams = { enabled: false, thresholdDb: -40, attackMs: 20, releaseMs: 100, holdMs: 50 };
const compOff: CompParams = { enabled: false, thresholdDb: -18, ratio: 4, attackMs: 20, releaseMs: 100, makeupDb: 0 };
const deessOff: DeessParams = { enabled: false, thresholdDb: -30, freqHz: 6000, ratio: 6 };

const flatBands: EqBand[] = [
  { kind: "low_shelf", freqHz: 100, gainDb: 0, q: 0.7 },
  { kind: "peak", freqHz: 400, gainDb: 0, q: 1 },
  { kind: "peak", freqHz: 2500, gainDb: 0, q: 1 },
  { kind: "high_shelf", freqHz: 8000, gainDb: 0, q: 0.7 },
];

export const PRESETS: Preset[] = [
  {
    id: "voice",
    label: "CLEAN VOICE",
    title: "AI noise removal, gentle compression and de-essing, rumble trimmed",
    gate: gateOff,
    comp: { enabled: true, thresholdDb: -20, ratio: 3, attackMs: 10, releaseMs: 120, makeupDb: 3 },
    deess: { enabled: true, thresholdDb: -30, freqHz: 6000, ratio: 6 },
    denoise: { enabled: true, amount: 100, voiceGate: 0 },
    bands: [
      { kind: "low_shelf", freqHz: 100, gainDb: -6, q: 0.7 },
      { kind: "peak", freqHz: 300, gainDb: -2, q: 1 },
      { kind: "peak", freqHz: 3000, gainDb: 2, q: 1 },
      { kind: "high_shelf", freqHz: 10000, gainDb: 1.5, q: 0.7 },
    ],
  },
  {
    id: "broadcast",
    label: "BROADCAST",
    title: "Radio-style: AI voice gate, firm compression, warm lows and presence",
    gate: { enabled: true, thresholdDb: -45, attackMs: 5, releaseMs: 150, holdMs: 100 },
    comp: { enabled: true, thresholdDb: -24, ratio: 4, attackMs: 5, releaseMs: 80, makeupDb: 6 },
    deess: { enabled: true, thresholdDb: -28, freqHz: 6500, ratio: 6 },
    denoise: { enabled: true, amount: 100, voiceGate: 50 },
    bands: [
      { kind: "low_shelf", freqHz: 120, gainDb: 3, q: 0.7 },
      { kind: "peak", freqHz: 400, gainDb: -3, q: 1.2 },
      { kind: "peak", freqHz: 3500, gainDb: 3, q: 1 },
      { kind: "high_shelf", freqHz: 10000, gainDb: 2, q: 0.7 },
    ],
  },
  {
    id: "podcast",
    label: "PODCAST",
    title: "Natural spoken word: light denoise and compression, tamed sibilance",
    gate: gateOff,
    comp: { enabled: true, thresholdDb: -20, ratio: 2.5, attackMs: 15, releaseMs: 150, makeupDb: 3 },
    deess: { enabled: true, thresholdDb: -32, freqHz: 6000, ratio: 4 },
    denoise: { enabled: true, amount: 80, voiceGate: 0 },
    bands: [
      { kind: "low_shelf", freqHz: 80, gainDb: -4, q: 0.7 },
      { kind: "peak", freqHz: 250, gainDb: -1.5, q: 1 },
      { kind: "peak", freqHz: 2500, gainDb: 1.5, q: 1 },
      { kind: "high_shelf", freqHz: 8000, gainDb: 0, q: 0.7 },
    ],
  },
  {
    id: "music",
    label: "MUSIC",
    title: "For instruments and playback: no denoise or gate, gentle glue compression",
    gate: gateOff,
    comp: { enabled: true, thresholdDb: -12, ratio: 2, attackMs: 30, releaseMs: 200, makeupDb: 1 },
    deess: deessOff,
    denoise: { enabled: false, amount: 100, voiceGate: 0 },
    bands: flatBands,
  },
  {
    id: "flat",
    label: "FLAT",
    title: "Everything off: the input as it comes in",
    gate: gateOff,
    comp: compOff,
    deess: deessOff,
    denoise: { enabled: false, amount: 100, voiceGate: 0 },
    bands: flatBands,
  },
];

export interface PresetResult {
  gate: GateParams;
  comp: CompParams;
  deess: DeessParams;
  /** Unchanged unless the strip can denoise. */
  denoise: DenoiseParams;
  eq: EqParams;
}

/** The strip's settings with `preset` applied. */
export function applyPreset(strip: StripState, preset: Preset, denoiseAvailable: boolean): PresetResult {
  const bands: EqBand[] = strip.eq.bands.map((b, i) => ({ ...(i < 4 ? preset.bands[i] : b) }) as EqBand);
  const canDenoise = strip.kind === "hardware" && denoiseAvailable;
  return {
    gate: { ...preset.gate },
    comp: { ...preset.comp },
    deess: { ...preset.deess },
    denoise: canDenoise ? { ...strip.denoise, ...preset.denoise } : { ...strip.denoise },
    // On whenever any band (user or color pad) does something.
    eq: { enabled: bands.some((b) => b.gainDb !== 0), bands },
  };
}

/** Deep equality that ignores key order (backend and preset objects differ). */
function same(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null) return false;
  if (Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a);
  const kb = Object.keys(b);
  if (ka.length !== kb.length) return false;
  return ka.every((k) => same((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]));
}

/** Which preset the strip matches exactly, if any (highlights its button). */
export function matchPreset(strip: StripState, denoiseAvailable: boolean): PresetId | null {
  for (const p of PRESETS) {
    const r = applyPreset(strip, p, denoiseAvailable);
    if (
      same(r.gate, strip.gate) &&
      same(r.comp, strip.comp) &&
      same(r.deess, strip.deess) &&
      same(r.denoise, strip.denoise) &&
      same(r.eq.bands.slice(0, 4), strip.eq.bands.slice(0, 4))
    ) {
      return p.id;
    }
  }
  return null;
}
