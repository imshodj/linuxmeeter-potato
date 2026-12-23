import { describe, expect, it } from "vitest";
import { applyPreset, matchPreset, PRESETS } from "./presets";
import type { StripState } from "./types";

const preset = (id: string) => PRESETS.find((p) => p.id === id)!;

function strip(kind: "hardware" | "virtual"): StripState {
  return {
    id: 1,
    kind,
    label: "Mic",
    hwKey: kind === "hardware" ? "alsa_input.x" : null,
    online: true,
    gainDb: 0,
    mute: false,
    solo: false,
    mono: false,
    fx: false,
    routes: { A1: false, A2: false, A3: false, A4: false, A5: false, B1: true, B2: false, B3: false },
    gate: { enabled: false, thresholdDb: -40, attackMs: 20, releaseMs: 100, holdMs: 50 },
    comp: { enabled: false, thresholdDb: -18, ratio: 4, attackMs: 20, releaseMs: 100, makeupDb: 0 },
    eq: {
      enabled: true,
      bands: [
        { kind: "low_shelf", freqHz: 100, gainDb: 0, q: 0.7 },
        { kind: "peak", freqHz: 400, gainDb: 0, q: 1 },
        { kind: "peak", freqHz: 2500, gainDb: 0, q: 1 },
        { kind: "high_shelf", freqHz: 8000, gainDb: 0, q: 0.7 },
        { kind: "low_shelf", freqHz: 300, gainDb: 4, q: 0.7 },
        { kind: "peak", freqHz: 400, gainDb: 0, q: 0.8 },
        { kind: "peak", freqHz: 3000, gainDb: 0, q: 0.8 },
        { kind: "high_shelf", freqHz: 3500, gainDb: 0, q: 0.7 },
      ],
    },
    denoise: { enabled: false, amount: 100, voiceGate: 0, graceMs: 200 },
    deess: { enabled: false, thresholdDb: -30, freqHz: 6000, ratio: 6 },
    bass: { enabled: false, freqHz: 36, gainDb: 6, headroom: true },
  };
}

describe("input presets", () => {
  it("never touch the voice-color pad's bands", () => {
    const s = strip("hardware");
    for (const p of PRESETS) {
      const r = applyPreset(s, p, true);
      expect(r.eq.bands.slice(4)).toEqual(s.eq.bands.slice(4));
      expect(r.eq.bands.slice(0, 4)).toEqual(p.bands);
    }
  });

  it("keep the EQ on while the color pad is doing something, even on FLAT", () => {
    expect(applyPreset(strip("hardware"), preset("flat"), true).eq.enabled).toBe(true);
    const plain = strip("hardware");
    plain.eq.bands[4]!.gainDb = 0;
    expect(applyPreset(plain, preset("flat"), true).eq.enabled).toBe(false);
  });

  it("only switch DENOISE on hardware strips that have the plugin", () => {
    expect(applyPreset(strip("hardware"), preset("voice"), true).denoise.enabled).toBe(true);
    expect(applyPreset(strip("hardware"), preset("voice"), false).denoise.enabled).toBe(false);
    expect(applyPreset(strip("virtual"), preset("voice"), true).denoise.enabled).toBe(false);
  });

  it("keep the strip's own denoise grace time", () => {
    const s = strip("hardware");
    s.denoise.graceMs = 500;
    expect(applyPreset(s, preset("broadcast"), true).denoise.graceMs).toBe(500);
  });

  it("are recognised once applied, whatever the key order", () => {
    for (const p of PRESETS) {
      const s = strip("hardware");
      const r = applyPreset(s, p, true);
      // Keys arrive in a different order from the backend.
      const { makeupDb, ...rest } = r.comp;
      const applied = { ...s, ...r, comp: { makeupDb, ...rest } };
      expect(matchPreset(applied, true)).toBe(p.id);
    }
    const tweaked = { ...strip("hardware"), ...applyPreset(strip("hardware"), preset("voice"), true) };
    tweaked.comp = { ...tweaked.comp, ratio: 5 };
    expect(matchPreset(tweaked, true)).toBe(null);
  });
});
