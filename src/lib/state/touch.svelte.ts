/** TOUCH layout: finger-sized controls, laid out for a wide, short screen.
 *  Multi-touch itself always works; this only changes sizes and arrangement.
 *  Styled through `:root[data-touch]`. Persisted in localStorage. */
const KEY = "lm.touch";

class TouchStore {
  on = $state(false);

  init(): void {
    try {
      this.on = localStorage.getItem(KEY) === "1";
    } catch {
      /* ignore */
    }
    this.#apply();
  }

  toggle(): void {
    this.on = !this.on;
    try {
      localStorage.setItem(KEY, this.on ? "1" : "0");
    } catch {
      /* ignore */
    }
    this.#apply();
  }

  #apply(): void {
    document.documentElement.toggleAttribute("data-touch", this.on);
  }
}

export const touch = new TouchStore();
