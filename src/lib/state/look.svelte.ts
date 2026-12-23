/** How the mixer is drawn: meter style, shaded or flat controls, and a color
 *  per strip. Never affects audio. Persisted in localStorage; CSS reads
 *  `:root[data-shaded]`, meters listen for `lm-theme`. */
import { DEFAULT_LOOK, defaultStripColor, parseLook, type Look, type StripKey } from "../utils/look";

const KEY = "lm.look";

class LookStore {
  current = $state.raw<Look>(DEFAULT_LOOK);

  init(): void {
    let raw: unknown = null;
    try {
      raw = JSON.parse(localStorage.getItem(KEY) ?? "null");
    } catch {
      /* ignore bad storage */
    }
    this.current = parseLook(raw);
    this.#apply();
  }

  set(patch: Partial<Look>): void {
    this.current = { ...this.current, ...patch };
    try {
      localStorage.setItem(KEY, JSON.stringify(this.current));
    } catch {
      /* ignore */
    }
    this.#apply();
  }

  /** null when strips are not colored. */
  color(key: StripKey): string | null {
    return this.current.stripColors ? (this.current.colors[key] ?? defaultStripColor(key)) : null;
  }

  setColor(key: StripKey, hex: string): void {
    this.set({ colors: { ...this.current.colors, [key]: hex } });
  }

  #apply(): void {
    document.documentElement.toggleAttribute("data-shaded", this.current.shaded);
    window.dispatchEvent(new Event("lm-theme"));
  }
}

export const look = new LookStore();
