/** Input strips folded down to a slim bar. Display only: a collapsed strip
 *  keeps passing audio. Persisted in localStorage. */
import type { StripState } from "../types";

const KEY = "lm.collapsed";

/** A hardware input nobody picked a device for. Virtual inputs always exist
 *  for apps to play into, so they are never "unused". */
export const isUnused = (s: StripState): boolean => s.kind === "hardware" && s.hwKey === null;

class CollapseStore {
  ids = $state.raw<readonly number[]>([]);

  init(): void {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
      if (Array.isArray(saved)) this.ids = saved.filter((id) => Number.isInteger(id));
    } catch {
      /* ignore bad storage */
    }
  }

  has(id: number): boolean {
    return this.ids.includes(id);
  }

  set(ids: number[], collapsed: boolean): void {
    const rest = this.ids.filter((id) => !ids.includes(id));
    this.ids = collapsed ? [...rest, ...ids] : rest;
    try {
      localStorage.setItem(KEY, JSON.stringify(this.ids));
    } catch {
      /* ignore */
    }
  }
}

export const collapse = new CollapseStore();
