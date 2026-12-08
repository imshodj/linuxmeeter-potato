/** UI scale: the whole interface zooms (Tauri page zoom, so pointer math in
 *  faders/knobs stays exact). Either a fixed percentage or FIT, which scales
 *  the mixer to whatever size the window is. Persisted in localStorage. */
import { IS_TAURI } from "../ipc";
import { FRAME } from "../window";

export const ZOOM_MIN = 0.5;
export const ZOOM_MAX = 2;
const STEP = 0.1;
const KEY = "lm.zoom";

/** Unzoomed CSS size the mixer needs to show everything without scrolling. */
let natural = { w: 1960, h: 640 };

const clamp = (z: number) => Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));

class ZoomStore {
  level = $state(1);
  fit = $state(false);

  /** Take up the stored setting: at startup, and after restoring a backup. */
  load(): void {
    try {
      const saved = JSON.parse(localStorage.getItem(KEY) ?? "null");
      this.level = clamp(Number(saved?.level) || 1);
      this.fit = !!saved?.fit;
    } catch {
      /* ignore bad storage */
    }
    // In FIT mode the rack's next setNatural refits.
    void this.apply();
  }

  init(): void {
    this.load();
    window.addEventListener("resize", () => {
      if (this.fit) void this.refit();
    });
    // Ctrl+wheel and Ctrl +/−/0, like a browser.
    window.addEventListener(
      "wheel",
      (e) => {
        if (!e.ctrlKey) return;
        e.preventDefault();
        this.step(e.deltaY < 0 ? 1 : -1);
      },
      { passive: false },
    );
    window.addEventListener("keydown", (e) => {
      if (!e.ctrlKey) return;
      if (e.key === "=" || e.key === "+") this.step(1);
      else if (e.key === "-") this.step(-1);
      else if (e.key === "0") this.set(1);
      else return;
      e.preventDefault();
    });
  }

  /** Called by the rack whenever its content size may have changed. */
  setNatural(w: number, h: number): void {
    natural = { w, h };
    if (this.fit) void this.refit();
  }

  step(dir: 1 | -1): void {
    this.set(this.level + dir * STEP);
  }

  set(level: number): void {
    this.fit = false;
    this.level = clamp(level);
    void this.apply();
  }

  toggleFit(): void {
    this.fit = !this.fit;
    if (this.fit) void this.refit();
    else this.save();
  }

  private async refit(): Promise<void> {
    const view = await viewportDip();
    // Capped at 150% so a maximized window on a big screen grows the mixer
    // without making it cartoonish.
    const z = clamp(Math.min(1.5, (view.w - 2 * FRAME) / natural.w, (view.h - FRAME) / natural.h));
    if (Math.abs(z - this.level) < 0.01) return;
    this.level = z;
    await this.apply();
  }

  private async apply(): Promise<void> {
    this.save();
    if (IS_TAURI) {
      const { getCurrentWebview } = await import("@tauri-apps/api/webview");
      await getCurrentWebview().setZoom(this.level);
    } else {
      (document.documentElement.style as CSSStyleDeclaration & { zoom: string }).zoom = String(this.level);
    }
    // Canvases size their backing store from devicePixelRatio; re-measure.
    window.dispatchEvent(new Event("lm-zoom"));
  }

  private save(): void {
    try {
      localStorage.setItem(KEY, JSON.stringify({ level: this.level, fit: this.fit }));
    } catch {
      /* ignore */
    }
  }
}

/** Window content size in device-independent px, unaffected by page zoom. */
async function viewportDip(): Promise<{ w: number; h: number }> {
  if (IS_TAURI) {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const w = getCurrentWindow();
    const [size, scale] = await Promise.all([w.innerSize(), w.scaleFactor()]);
    return { w: size.width / scale, h: size.height / scale };
  }
  return { w: window.innerWidth, h: window.innerHeight };
}

export const zoom = new ZoomStore();
