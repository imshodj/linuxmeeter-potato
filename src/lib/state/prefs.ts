/** Display preferences as they travel in a backup: the raw localStorage values.
 *  The window size stays out, since it belongs to the screen it was set on. */
import { collapse, collapsedBuses, colorPads } from "./stripview.svelte";
import { look } from "./look.svelte";
import { theme } from "./theme.svelte";
import { touch } from "./touch.svelte";
import { zoom } from "./zoom.svelte";

const KEYS = ["lm.theme", "lm.touch", "lm.zoom", "lm.collapsed", "lm.collapsedbuses", "lm.colorpads", "lm.look"];

export function exportPrefs(): Record<string, string> {
  const out: Record<string, string> = {};
  for (const k of KEYS) {
    const v = localStorage.getItem(k);
    if (v !== null) out[k] = v;
  }
  return out;
}

/** A preference missing from the backup goes back to its default. Each store
 *  validates what it loads, as it does at startup. */
export function importPrefs(prefs: Record<string, string>): void {
  for (const k of KEYS) {
    const v = prefs[k];
    if (typeof v === "string") localStorage.setItem(k, v);
    else localStorage.removeItem(k);
  }
  look.init();
  theme.init();
  touch.init();
  collapse.init();
  collapsedBuses.init();
  colorPads.init();
  zoom.load();
}
