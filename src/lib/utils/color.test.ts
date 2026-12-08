import { describe, expect, it } from "vitest";
import css from "../../styles/tokens.css?raw";
import {
  contrast,
  DEFAULT_COLORS,
  hexToHsv,
  hsvToHex,
  normalizeHex,
  parseColors,
  PRESETS,
  themeVars,
} from "./color";

describe("color", () => {
  it("normalizes what people type and rejects the rest", () => {
    expect(normalizeHex(" #ABC ")).toBe("#aabbcc");
    expect(normalizeHex("12aB9f")).toBe("#12ab9f");
    for (const bad of ["", "#12", "#12345", "red", "#gggggg", null, 5]) expect(normalizeHex(bad)).toBeNull();
  });

  it("round-trips hex through HSV", () => {
    for (const hex of ["#000000", "#ffffff", "#ff0000", "#00ff00", "#0000ff", "#ff00ff", "#123456", "#ffb020"])
      expect(hsvToHex(hexToHsv(hex))).toBe(hex);
    expect(hsvToHex([360, 1, 1])).toBe("#ff0000");
  });

  it("falls back per color when storage is damaged", () => {
    expect(parseColors(null)).toEqual(DEFAULT_COLORS);
    expect(parseColors({ accent: "#00f", mute: "url(x)", junk: 1 })).toEqual({ ...DEFAULT_COLORS, accent: "#0000ff" });
  });

  it("overrides nothing for the stock theme, whose defaults match tokens.css", () => {
    expect(themeVars(DEFAULT_COLORS)).toEqual({});
    const token = (name: string) => new RegExp(`${name}:\\s*(#\\w+)`).exec(css)?.[1]?.toLowerCase();
    expect({
      accent: token("--accent"),
      background: token("--bg-1"),
      text: token("--text-1"),
      meterLow: token("--meter-green"),
      meterMid: token("--meter-amber"),
      meterHigh: token("--meter-red"),
      mute: token("--mute"),
      solo: token("--solo"),
    }).toEqual(DEFAULT_COLORS);
  });

  it("keeps text readable when text and background match", () => {
    for (const same of ["#000000", "#ffffff", "#808080"]) {
      const vars = themeVars({ ...DEFAULT_COLORS, background: same, text: same });
      expect(contrast(vars["--text-1"]!, same)).toBeGreaterThan(4);
    }
  });

  it("ships presets with readable text and accents", () => {
    for (const { name, colors } of PRESETS) {
      expect(contrast(colors.text, colors.background), name).toBeGreaterThan(7);
      expect(contrast(colors.accent, colors.background), name).toBeGreaterThan(3.5);
    }
  });
});
