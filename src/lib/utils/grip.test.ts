import { describe, expect, it } from "vitest";
import { DoubleTap, isTap } from "./grip";

describe("DoubleTap", () => {
  it("fires on the second quick tap in the same place, not the third", () => {
    const d = new DoubleTap();
    expect(d.tap(0, 10, 10)).toBe(false);
    expect(d.tap(200, 12, 11)).toBe(true);
    expect(d.tap(350, 12, 11)).toBe(false);
  });
  it("ignores slow or distant taps", () => {
    const d = new DoubleTap();
    d.tap(0, 10, 10);
    expect(d.tap(500, 10, 10)).toBe(false);
    expect(d.tap(600, 10, 200)).toBe(false);
  });
  it("a drag in between breaks the pair", () => {
    const d = new DoubleTap();
    d.tap(0, 10, 10);
    d.cancel();
    expect(d.tap(100, 10, 10)).toBe(false);
  });
});

describe("isTap", () => {
  it("is brief and still", () => {
    expect(isTap({ t: 0, x: 0, y: 0 }, { t: 100, x: 3, y: 3 })).toBe(true);
    expect(isTap({ t: 0, x: 0, y: 0 }, { t: 900, x: 0, y: 0 })).toBe(false);
    expect(isTap({ t: 0, x: 0, y: 0 }, { t: 100, x: 0, y: 40 })).toBe(false);
  });
});
