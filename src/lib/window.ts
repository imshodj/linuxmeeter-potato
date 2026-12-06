/** Window chrome helpers — no-ops outside Tauri so the browser mock works. */
import { IS_TAURI } from "./ipc";

async function win() {
  const { getCurrentWindow } = await import("@tauri-apps/api/window");
  return getCurrentWindow();
}

/** Compositor-native move — correct on both Wayland (xdg-toplevel) and X11. */
export async function startDragging(): Promise<void> {
  if (IS_TAURI) await (await win()).startDragging();
}

export async function minimize(): Promise<void> {
  if (IS_TAURI) await (await win()).minimize();
}

export async function close(): Promise<void> {
  if (IS_TAURI) await (await win()).close();
}

export async function toggleMaximize(): Promise<void> {
  if (IS_TAURI) await (await win()).toggleMaximize();
}

export type ResizeDirection =
  | "East" | "North" | "NorthEast" | "NorthWest"
  | "South" | "SouthEast" | "SouthWest" | "West";

/** Compositor-native resize from an edge or corner. */
export async function startResize(dir: ResizeDirection): Promise<void> {
  if (IS_TAURI) await (await win()).startResizeDragging(dir);
}

/** Frame around the mixer (screen px) kept clear for the resize handles. */
export const FRAME = 6;

const SIZE_KEY = "lm.winsize";

function savedSize(): { w: number; h: number } | null {
  try {
    const s = JSON.parse(localStorage.getItem(SIZE_KEY) ?? "null");
    return s && s.w > 0 && s.h > 0 ? { w: Number(s.w), h: Number(s.h) } : null;
  } catch {
    return null;
  }
}

/** Once at startup: restore the size the user last left the window at, or
 *  use `fallback` if there is none. Then remember every later resize. */
export async function initWindowSize(fallback: { w: number; h: number } | null): Promise<void> {
  if (!IS_TAURI) return;
  const size = savedSize() ?? fallback;
  const w = await win();
  if (size) {
    const { LogicalSize } = await import("@tauri-apps/api/dpi");
    await w.setSize(new LogicalSize(Math.round(size.w), Math.round(size.h)));
  }
  let timer: ReturnType<typeof setTimeout> | undefined;
  window.addEventListener("resize", () => {
    clearTimeout(timer);
    timer = setTimeout(() => void saveSize(), 300);
  });
}

async function saveSize(): Promise<void> {
  const w = await win();
  const [size, scale, maximized, visible] = await Promise.all([
    w.innerSize(),
    w.scaleFactor(),
    w.isMaximized(),
    w.isVisible(),
  ]);
  // Restoring from maximized should give back the user's own size.
  if (maximized || !visible) return;
  localStorage.setItem(SIZE_KEY, JSON.stringify({ w: size.width / scale, h: size.height / scale }));
}
