<script lang="ts">
  import { onMount } from "svelte";
  import type { MeterKey } from "../lib/types";
  import { look } from "../lib/state/look.svelte";
  import { clearAllClips, clearClip, getMeter, markDirty, registerRenderer } from "../lib/state/meters";

  interface Props {
    key: MeterKey;
  }
  let { key }: Props = $props();

  let canvas: HTMLCanvasElement;

  const CLIP_H = 4;
  const GAP = 2;
  const W = 10;

  let colors = {
    trough: "#0A0B0D",
    green: "#2BD96A",
    amber: "#F5B800",
    red: "#FF453A",
    hold: "rgba(255,255,255,0.85)",
    clip: "#FF2E43",
    ink: "255, 255, 255",
  };

  function readColors() {
    const css = getComputedStyle(document.documentElement);
    colors = {
      trough: css.getPropertyValue("--bg-0").trim(),
      green: css.getPropertyValue("--meter-green").trim(),
      amber: css.getPropertyValue("--meter-amber").trim(),
      red: css.getPropertyValue("--meter-red").trim(),
      hold: css.getPropertyValue("--meter-peak").trim(),
      clip: css.getPropertyValue("--clip").trim(),
      ink: css.getPropertyValue("--ink").trim(),
    };
  }

  function zoneColor(db: number): string {
    return db >= -6 ? colors.red : db >= -18 ? colors.amber : colors.green;
  }

  onMount(() => {
    readColors();
    let dpr = window.devicePixelRatio || 1;
    const ctx = canvas.getContext("2d", { alpha: false })!;
    const state = getMeter(key);

    // Backing store follows the rendered size (height is flexible).
    // Resizing the backing store clears it, so the meter owes a repaint even
    // if its values have not moved.
    // Smooth and LED bars are drawn once: unlit, lit, then the glow near
    // clipping. A repaint only copies the parts it needs.
    const bars = document.createElement("canvas");
    const SEG = 4; // LED pitch: 3 lit, 1 gap
    const paintBars = () => {
      const style = look.current.meters;
      if (style === "flat") return;
      const H = canvas.height / dpr;
      const top = CLIP_H + GAP;
      bars.width = Math.ceil((8 + W) * dpr);
      bars.height = canvas.height;
      const b = bars.getContext("2d")!;
      b.setTransform(dpr, 0, 0, dpr, 0, 0);
      const at = (db: number) => (db + 60) / 60;
      if (style === "led") {
        for (let y = H - SEG; y >= top; y -= SEG) {
          b.fillStyle = zoneColor(-60 + (1 - (y + SEG - 1 - top) / (H - top)) * 60);
          b.fillRect(0, y, 8, SEG - 1);
        }
      } else {
        const g = b.createLinearGradient(0, H, 0, top);
        g.addColorStop(0, colors.green);
        g.addColorStop(at(-24), colors.green);
        g.addColorStop(at(-12), colors.amber);
        g.addColorStop(at(-3), colors.red);
        g.addColorStop(1, colors.red);
        b.fillStyle = g;
        b.fillRect(0, top, 8, H - top);
      }
      // Dim the unlit half so the scale shows through.
      b.globalAlpha = 0.86;
      b.fillStyle = colors.trough;
      b.fillRect(0, 0, 4, H);
      // Opaque red masked by a gradient, so it fades to nothing by -24 dB.
      b.globalAlpha = 1;
      b.fillStyle = colors.red;
      b.fillRect(8, 0, W, H);
      b.globalCompositeOperation = "destination-in";
      const fade = b.createLinearGradient(0, 0, 0, top + (24 / 60) * (H - top));
      fade.addColorStop(0, "rgba(0,0,0,1)");
      fade.addColorStop(1, "rgba(0,0,0,0)");
      b.fillStyle = fade;
      b.beginPath();
      b.rect(8, 0, W, H);
      b.clip();
      b.fillRect(8, 0, W, H);
    };

    const resize = () => {
      dpr = window.devicePixelRatio || 1;
      canvas.width = W * dpr;
      canvas.height = Math.max(1, Math.round(canvas.clientHeight * dpr));
      paintBars();
      markDirty(key);
    };
    resize();
    // UI zoom changes devicePixelRatio without changing the CSS size.
    window.addEventListener("lm-zoom", resize);
    const recolor = () => {
      readColors();
      paintBars();
      markDirty(key);
    };
    window.addEventListener("lm-theme", recolor);
    const ro = new ResizeObserver(resize);
    ro.observe(canvas);

    let visible = true;
    const io = new IntersectionObserver((entries) => {
      const now = entries[0]?.isIntersecting ?? true;
      // Draws are skipped while off-screen, so coming back owes a repaint.
      if (now && !visible) markDirty(key);
      visible = now;
    });
    io.observe(canvas);

    const draw = () => {
      if (!visible) return;
      const H = canvas.height / dpr;
      const barTop = CLIP_H + GAP;
      const barH = H - barTop;
      const yFor = (db: number) => barTop + (1 - Math.max(0, Math.min(1, (db + 60) / 60))) * barH;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.fillStyle = colors.trough;
      ctx.fillRect(0, 0, W, H);
      ctx.fillStyle = `rgba(${colors.ink}, 0.06)`;
      for (const t of [-6, -18, -40]) ctx.fillRect(0, Math.round(yFor(t)), W, 1);

      const style = look.current.meters;
      const loudest = Math.max(state.peak[0]!, state.peak[1]!);
      for (let ch = 0; ch < 2; ch++) {
        const x = ch * 6;
        const rms = state.rms[ch]!;
        const peak = state.peak[ch]!;
        const hold = state.hold[ch]!;
        if (style !== "flat") {
          let y = yFor(rms);
          if (style === "led") y = H - Math.floor((H - y) / SEG) * SEG;
          const cut = Math.round(y * dpr);
          ctx.drawImage(bars, 0, 0, 4 * dpr, bars.height, x, 0, 4, H);
          if (cut < bars.height) {
            ctx.drawImage(bars, 4 * dpr, cut, 4 * dpr, bars.height - cut, x, cut / dpr, 4, H - cut / dpr);
          }
          if (peak > -60) {
            ctx.fillStyle = zoneColor(peak);
            const py = style === "led" ? H - Math.ceil((H - yFor(peak)) / SEG) * SEG : Math.round(yFor(peak)) - 1;
            ctx.fillRect(x, py, 4, style === "led" ? SEG - 1 : 2);
          }
        } else {
          const zones: Array<[number, number, string]> = [
            [-60, -18, colors.green],
            [-18, -6, colors.amber],
            [-6, 0, colors.red],
          ];
          ctx.globalAlpha = 0.9;
          for (const [lo, hi, col] of zones) {
            const top = Math.min(hi, rms);
            if (top > lo) {
              ctx.fillStyle = col;
              ctx.fillRect(x, yFor(top), 4, yFor(lo) - yFor(top));
            }
          }
          ctx.globalAlpha = 1;
          if (peak > -60) {
            ctx.fillStyle = zoneColor(peak);
            ctx.fillRect(x, Math.round(yFor(peak)) - 1, 4, 2);
          }
        }
        if (hold > -59) {
          ctx.fillStyle = colors.hold;
          ctx.fillRect(x, Math.round(yFor(hold)), 4, 1);
        }
      }

      // Soft glow across the whole meter as it nears clipping.
      if (style !== "flat" && loudest > -6) {
        ctx.globalAlpha = Math.min(1, (loudest + 6) / 6) * 0.5;
        ctx.drawImage(bars, 8 * dpr, 0, W * dpr, bars.height, 0, 0, W, H);
        ctx.globalAlpha = 1;
      }

      ctx.fillStyle = state.clip ? colors.clip : `rgba(${colors.ink}, 0.05)`;
      ctx.fillRect(0, 0, W, CLIP_H);
    };

    const unregister = registerRenderer(key, draw);
    return () => {
      unregister();
      io.disconnect();
      ro.disconnect();
      window.removeEventListener("lm-zoom", resize);
      window.removeEventListener("lm-theme", recolor);
    };
  });

  function onclick(e: MouseEvent) {
    if (e.altKey) clearAllClips();
    else clearClip(key);
  }
</script>

<div class="meter">
  <canvas bind:this={canvas} {onclick} title="Click to clear clip (Alt: clear all)"></canvas>
</div>

<style>
  /* A canvas is a replaced element: its width/height *attributes* are an
     intrinsic aspect ratio. Since the backing store tracks the rendered height
     (10 × N), a `height: 100%` canvas resolving that percentage against an
     indefinite height falls back to the ratio and reports ~N px of min-content
     — which ratchets the strip taller than the rack on every resize until the
     bottom rows are clipped. The wrapper owns the layout box and the canvas is
     taken out of flow, so the backing store can never feed back into layout. */
  .meter {
    position: relative;
    width: 10px;
    height: 100%;
    min-height: var(--fader-h);
    flex: none;
  }
  canvas {
    position: absolute;
    left: 0;
    top: 0;
    /* Explicit, not `inset: 0` — insets do not stretch a replaced element,
       which would leave the canvas at its intrinsic 150px. */
    width: 100%;
    height: 100%;
    display: block;
  }
</style>
