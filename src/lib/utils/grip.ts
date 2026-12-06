/** One input path for mouse and multi-touch (Svelte action + global taps).
 *
 * Touch uses TouchEvents, not PointerEvents: every finger is delivered to the
 * element it landed on for its whole life, so any number of controls can be
 * held at once without depending on how WebKitGTK maps fingers to pointers.
 * Touches we take are preventDefault()ed, so no emulated mouse events follow —
 * hence the double-tap detection here and `installTouchTaps` for buttons.
 */
export interface Grip {
  /** Finger identifier, or -1 for the mouse/pen. */
  id: number;
  x: number;
  y: number;
  touch: boolean;
  shift: boolean;
}

export interface GripOptions {
  /** Return false to decline (the grip is then not tracked). */
  down(g: Grip): boolean | void;
  move(g: Grip): void;
  up(g: Grip): void;
  /** Double-click or double-tap. */
  double?(g: Grip): void;
}

const MOUSE = -1;
export const TAP_MS = 300;
export const TAP_SLOP = 12;
const DOUBLE_SLOP = 30;

/** Recognizes double taps from completed taps. Pure, for testing. */
export class DoubleTap {
  #last: { t: number; x: number; y: number } | null = null;

  /** Feed each completed tap; true when it completes a double tap. */
  tap(t: number, x: number, y: number): boolean {
    const l = this.#last;
    if (l && t - l.t <= TAP_MS && Math.hypot(x - l.x, y - l.y) <= DOUBLE_SLOP) {
      this.#last = null;
      return true;
    }
    this.#last = { t, x, y };
    return false;
  }

  cancel(): void {
    this.#last = null;
  }
}

/** A touch that stayed put and was brief. */
export function isTap(a: { t: number; x: number; y: number }, b: { t: number; x: number; y: number }): boolean {
  return b.t - a.t <= TAP_MS && Math.hypot(b.x - a.x, b.y - a.y) <= TAP_SLOP;
}

export function grip(el: HTMLElement, initial: GripOptions): { update(o: GripOptions): void; destroy(): void } {
  let opts = initial;
  /** Fingers that landed here; `held` = the control accepted them. */
  const fingers = new Map<number, { t: number; x: number; y: number; moved: boolean; held: boolean }>();
  const taps = new DoubleTap();
  let mouse: number | null = null;
  const ac = new AbortController();
  const on = { signal: ac.signal };
  const active = { signal: ac.signal, passive: false };

  const onButton = (e: Event) => {
    const b = (e.target as Element).closest?.("button");
    return !!b && el.contains(b);
  };
  const fromTouch = (e: TouchEvent, t: Touch): Grip => ({
    id: t.identifier,
    x: t.clientX,
    y: t.clientY,
    touch: true,
    shift: e.shiftKey,
  });
  const fromPointer = (e: PointerEvent | MouseEvent): Grip => ({
    id: MOUSE,
    x: e.clientX,
    y: e.clientY,
    touch: false,
    shift: e.shiftKey,
  });

  // ---- touch ----
  el.addEventListener(
    "touchstart",
    (e) => {
      if (onButton(e)) return;
      e.preventDefault();
      for (const t of Array.from(e.changedTouches)) {
        if (!el.contains(t.target as Node)) continue;
        const g = fromTouch(e, t);
        const held = opts.down(g) !== false;
        fingers.set(g.id, { t: e.timeStamp, x: g.x, y: g.y, moved: false, held });
      }
    },
    active,
  );
  el.addEventListener(
    "touchmove",
    (e) => {
      for (const t of Array.from(e.changedTouches)) {
        const f = fingers.get(t.identifier);
        if (!f) continue;
        e.preventDefault();
        if (Math.hypot(t.clientX - f.x, t.clientY - f.y) > TAP_SLOP) f.moved = true;
        if (f.held) opts.move(fromTouch(e, t));
      }
    },
    active,
  );
  const touchEnd = (e: TouchEvent, cancelled: boolean) => {
    for (const t of Array.from(e.changedTouches)) {
      const f = fingers.get(t.identifier);
      if (!f) continue;
      fingers.delete(t.identifier);
      if (e.cancelable) e.preventDefault();
      const g = fromTouch(e, t);
      if (f.held) opts.up(g);
      const tapped = !cancelled && !f.moved && isTap(f, { t: e.timeStamp, x: g.x, y: g.y });
      if (!tapped) taps.cancel();
      else if (taps.tap(e.timeStamp, g.x, g.y)) opts.double?.(g);
    }
  };
  el.addEventListener("touchend", (e) => touchEnd(e, false), active);
  el.addEventListener("touchcancel", (e) => touchEnd(e, true), active);

  // ---- mouse / pen ----
  el.addEventListener(
    "pointerdown",
    (e) => {
      if (e.pointerType === "touch" || e.button !== 0 || mouse !== null || onButton(e)) return;
      if (opts.down(fromPointer(e)) === false) return;
      e.preventDefault();
      mouse = e.pointerId;
      el.setPointerCapture(e.pointerId);
    },
    on,
  );
  el.addEventListener(
    "pointermove",
    (e) => {
      if (e.pointerId === mouse) opts.move(fromPointer(e));
    },
    on,
  );
  const pointerEnd = (e: PointerEvent) => {
    if (e.pointerId !== mouse) return;
    mouse = null;
    opts.up(fromPointer(e));
  };
  el.addEventListener("pointerup", pointerEnd, on);
  el.addEventListener("pointercancel", pointerEnd, on);
  el.addEventListener(
    "dblclick",
    (e) => {
      if (!onButton(e)) opts.double?.(fromPointer(e));
    },
    on,
  );

  return {
    update(o) {
      opts = o;
    },
    destroy() {
      ac.abort();
      // Never leave a control stuck "held" if it is removed mid-drag.
      const gone = { x: 0, y: 0, shift: false };
      for (const [id, f] of fingers) if (f.held) opts.up({ id, touch: true, ...gone });
      if (mouse !== null) opts.up({ id: MOUSE, touch: false, ...gone });
      fingers.clear();
    },
  };
}

/** Make every <button> respond to any finger. Browsers synthesize a click only
 *  for a lone touch, so MUTE would be dead while another finger holds a fader. */
export function installTouchTaps(): () => void {
  const pressed = new Map<number, { btn: HTMLButtonElement; x: number; y: number }>();
  const ac = new AbortController();
  const active = { signal: ac.signal, passive: false };

  const release = (id: number) => {
    const p = pressed.get(id);
    if (!p) return;
    pressed.delete(id);
    if (![...pressed.values()].some((q) => q.btn === p.btn)) p.btn.classList.remove("pressed");
  };

  document.addEventListener(
    "touchstart",
    (e) => {
      const btn = (e.target as Element).closest?.("button");
      if (!btn || btn.disabled) return;
      e.preventDefault();
      for (const t of Array.from(e.changedTouches)) {
        // One event can carry fingers that landed on different elements.
        if (!btn.contains(t.target as Node)) continue;
        pressed.set(t.identifier, { btn, x: t.clientX, y: t.clientY });
        btn.classList.add("pressed");
      }
    },
    active,
  );
  document.addEventListener(
    "touchmove",
    (e) => {
      for (const t of Array.from(e.changedTouches)) {
        const p = pressed.get(t.identifier);
        if (!p) continue;
        e.preventDefault();
        // Sliding off cancels, like a native button.
        const r = p.btn.getBoundingClientRect();
        const out =
          t.clientX < r.left - TAP_SLOP ||
          t.clientX > r.right + TAP_SLOP ||
          t.clientY < r.top - TAP_SLOP ||
          t.clientY > r.bottom + TAP_SLOP;
        if (out) release(t.identifier);
      }
    },
    active,
  );
  document.addEventListener(
    "touchend",
    (e) => {
      for (const t of Array.from(e.changedTouches)) {
        const p = pressed.get(t.identifier);
        if (!p) continue;
        if (e.cancelable) e.preventDefault();
        release(t.identifier);
        p.btn.click();
      }
    },
    active,
  );
  document.addEventListener(
    "touchcancel",
    (e) => {
      for (const t of Array.from(e.changedTouches)) release(t.identifier);
    },
    active,
  );
  return () => ac.abort();
}
