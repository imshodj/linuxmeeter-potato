/** Transient UI state that isn't mixer state (open panels, etc.). */
import type { Target } from "../ipc";

class UiStore {
  /** Strip or bus whose EQ panel is open, or null. */
  eqTarget = $state.raw<Target | null>(null);
  /** Strip id whose Dynamics (gate/comp) panel is open, or null. */
  dynStrip = $state<number | null>(null);
  /** Strip or bus whose plugin (FX) panel is open, or null. */
  fxTarget = $state.raw<Target | null>(null);
  /** Panel docked under the top bar. */
  side = $state<"colors" | "backup" | null>(null);
}

export const ui = new UiStore();
