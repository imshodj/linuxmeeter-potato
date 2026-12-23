import { describe, expect, it } from "vitest";
import { DEFAULT_LOOK, defaultStripColor, parseLook, STRIP_COLORS } from "./look";

describe("look", () => {
  it("falls back to defaults on missing or bad storage", () => {
    expect(parseLook(null)).toEqual(DEFAULT_LOOK);
    expect(parseLook({ meters: "neon", shaded: "yes", colors: { "s:1": "red", "b:A1": "#ABC" } })).toEqual({
      ...DEFAULT_LOOK,
      colors: { "b:A1": "#aabbcc" },
    });
  });
  it("keeps the flat look when chosen", () => {
    const flat = { meters: "flat", shaded: false, stripColors: false, colors: {} } as const;
    expect(parseLook(JSON.parse(JSON.stringify(flat)))).toEqual(flat);
  });
  it("gives each of the eight inputs and each of the eight outputs its own color", () => {
    expect(new Set([1, 2, 3, 4, 5, 6, 7, 8].map((i) => defaultStripColor(`s:${i}`))).size).toBe(STRIP_COLORS.length);
    const outs = (["A1", "A2", "A3", "A4", "A5", "B1", "B2", "B3"] as const).map((b) => defaultStripColor(`b:${b}`));
    expect(new Set(outs).size).toBe(STRIP_COLORS.length);
    expect(defaultStripColor("s:1")).not.toBe(outs[0]);
  });
});
