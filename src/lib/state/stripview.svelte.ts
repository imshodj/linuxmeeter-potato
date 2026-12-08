/** Per-strip display choices. Neither affects audio: a collapsed strip keeps
 *  playing, and a hidden color pad keeps coloring. Persisted in localStorage. */
import type { StripState } from "../types";

/** A hardware input nobody picked a device for. Virtual inputs always exist
 *  for apps to play into, so they are never "unused". */
export const isUnused = (s: StripState): boolean => s.kind === "hardware" && s.hwKey === null;

class StripIdSet {
  ids = $state.raw<readonly number[]>([]);
  #key: string;

  constructor(key: string) {
    this.#key = key;
  }

  init(): void {
    try {
      const saved = JSON.parse(localStorage.getItem(this.#key) ?? "null");
      this.ids = Array.isArray(saved) ? saved.filter((id) => Number.isInteger(id)) : [];
    } catch {
      /* ignore bad storage */
    }
  }

  has(id: number): boolean {
    return this.ids.includes(id);
  }

  set(ids: number[], on: boolean): void {
    const rest = this.ids.filter((id) => !ids.includes(id));
    this.ids = on ? [...rest, ...ids] : rest;
    try {
      localStorage.setItem(this.#key, JSON.stringify(this.ids));
    } catch {
      /* ignore */
    }
  }
}

/** Input strips folded down to a slim bar. */
export const collapse = new StripIdSet("lm.collapsed");
/** Input strips showing their voice-color pad. */
export const colorPads = new StripIdSet("lm.colorpads");
