import { grip, type Grip } from "./grip";

/** The universal continuous-control grammar (Svelte action):
 * vertical drag / Shift = 10× fine / Esc = cancel / double-click = reset /
 * wheel steps (Shift = fine). Touch: the finger drags relatively (never jumps
 * the level), double-tap = reset, one finger owns a control. Values are normalized 0..1; components map to
 * their own ranges.
 */
export interface VDragOptions {
  get(): number;
  set(v: number): void;
  /** Pixels of travel covering the full 0..1 range (read live per event). */
  pixels: () => number;
  /** Normalized value applied on double-click. */
  reset(): number;
  /** Normalized step per wheel notch. */
  wheelStep: number;
  /** Optional: map a mouse press to a jump-to position (fader track click). */
  jump?(clientY: number, el: HTMLElement): number;
  onStart?(): void;
  onEnd?(): void;
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

export function vdrag(el: HTMLElement, opts: VDragOptions): { destroy(): void } {
  /** The finger (or mouse) that owns the control. */
  let owner: number | null = null;
  let startVal = 0;
  let val = 0;
  let lastY = 0;

  const finish = () => {
    owner = null;
    el.classList.remove("dragging");
    opts.onEnd?.();
  };

  const g = grip(el, {
    down(p: Grip) {
      if (owner !== null) return false;
      owner = p.id;
      startVal = val = opts.get();
      lastY = p.y;
      el.classList.add("dragging");
      opts.onStart?.();
      if (opts.jump && !p.touch) {
        val = clamp01(opts.jump(p.y, el));
        opts.set(val);
      }
      return true;
    },
    move(p) {
      if (p.id !== owner || p.y === lastY) return;
      const fine = p.shift ? 0.1 : 1;
      val = clamp01(val + ((lastY - p.y) / opts.pixels()) * fine);
      lastY = p.y;
      opts.set(val);
    },
    up(p) {
      if (p.id === owner) finish();
    },
    double: () => opts.set(clamp01(opts.reset())),
  });

  const key = (e: KeyboardEvent) => {
    if (owner !== null && e.key === "Escape") {
      opts.set(startVal);
      finish();
    }
  };

  const wheel = (e: WheelEvent) => {
    e.preventDefault();
    const dir = e.deltaY < 0 ? 1 : -1;
    const step = e.shiftKey ? opts.wheelStep / 5 : opts.wheelStep;
    opts.set(clamp01(opts.get() + dir * step));
  };

  el.addEventListener("wheel", wheel, { passive: false });
  window.addEventListener("keydown", key);

  return {
    destroy() {
      g.destroy();
      el.removeEventListener("wheel", wheel);
      window.removeEventListener("keydown", key);
    },
  };
}
