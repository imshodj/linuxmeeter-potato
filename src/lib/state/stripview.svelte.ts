/** Per-strip display choices. Neither affects audio: a collapsed strip keeps
 *  playing, and a hidden color pad keeps coloring. Persisted in localStorage. */
import { isHardwareBus, type BusId, type BusState, type StripState } from "../types";

/** A hardware input nobody picked a device for. Virtual inputs always exist
 *  for apps to play into, so they are never "unused". */
export const isUnused = (s: StripState): boolean => s.kind === "hardware" && s.hwKey === null;

/** A hardware output nobody picked a device for. */
export const isUnusedBus = (b: BusState): boolean => isHardwareBus(b.id) && b.targetHwKey === null;

class IdSet<T extends string | number> {
  ids = $state.raw<readonly T[]>([]);
  /** Nothing was ever saved: the rack may pick a starting state. */
  fresh = true;
  #key: string;
  #type: "string" | "number";

  constructor(key: string, type: "string" | "number") {
    this.#key = key;
    this.#type = type;
  }

  init(): void {
    try {
      const saved = JSON.parse(localStorage.getItem(this.#key) ?? "null");
      this.ids = Array.isArray(saved) ? saved.filter((id) => typeof id === this.#type) : [];
      this.fresh = !Array.isArray(saved);
    } catch {
      /* ignore bad storage */
    }
  }

  has(id: T): boolean {
    return this.ids.includes(id);
  }

  set(ids: T[], on: boolean): void {
    this.fresh = false;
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
export const collapse = new IdSet<number>("lm.collapsed", "number");
/** Output strips folded down to a slim bar. */
export const collapsedBuses = new IdSet<BusId>("lm.collapsedbuses", "string");
/** Input strips showing their voice-color pad. */
export const colorPads = new IdSet<number>("lm.colorpads", "number");
