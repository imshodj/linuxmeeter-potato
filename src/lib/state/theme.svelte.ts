/** User colors, applied as inline custom properties over tokens.css.
 *  Persisted in localStorage. */
import { COLOR_KEYS, DEFAULT_COLORS, parseColors, themeVars, type ThemeColors } from "../utils/color";

const KEY = "lm.theme";

class ThemeStore {
  colors = $state.raw<ThemeColors>(DEFAULT_COLORS);
  #applied: string[] = [];

  /** Before the first render, so a custom theme never flashes the stock one. */
  init(): void {
    try {
      this.colors = parseColors(JSON.parse(localStorage.getItem(KEY) ?? "null"));
    } catch {
      /* ignore bad storage */
    }
    this.#apply();
  }

  set(patch: Partial<ThemeColors>): void {
    this.colors = { ...this.colors, ...patch };
    try {
      localStorage.setItem(KEY, JSON.stringify(this.colors));
    } catch {
      /* ignore */
    }
    this.#apply();
  }

  matches(colors: ThemeColors): boolean {
    return COLOR_KEYS.every((k) => this.colors[k] === colors[k]);
  }

  #apply(): void {
    const { style } = document.documentElement;
    for (const name of this.#applied) style.removeProperty(name);
    const vars = themeVars(this.colors);
    this.#applied = Object.keys(vars);
    for (const [name, value] of Object.entries(vars)) style.setProperty(name, value);
    // Canvases cannot see CSS variables change; meters re-read them on this.
    window.dispatchEvent(new Event("lm-theme"));
  }
}

export const theme = new ThemeStore();
