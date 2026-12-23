<script lang="ts">
  import type { Target } from "../lib/ipc";
  import type { BassParams, BusState, EqBand, StripState } from "../lib/types";
  import { mixer } from "../lib/state/mixer.svelte";
  import { ui } from "../lib/state/ui.svelte";
  import Knob from "./Knob.svelte";
  import { grip, type Grip } from "../lib/utils/grip";
  import { bassBand, EQ_FMAX, EQ_FMIN, freqToX, responseCurve, xToFreq } from "../lib/utils/eq";

  interface Props {
    target: Target;
    owner: StripState | BusState;
  }
  let { target, owner }: Props = $props();

  const W = 396;
  const H = 180;
  const DB_RANGE = 18; // ±18 dB display

  import { onMount } from "svelte";

  let canvas: HTMLCanvasElement;
  let selected = $state(0);
  /** Band held by each finger: several can be dragged at once. */
  const held = new Map<number, number>();

  onMount(() => {
    // Untangle crossed bands from older sessions: keep kinds in place,
    // redistribute the frequencies in ascending order.
    const freqs = owner.eq.bands.slice(0, 4).map((b) => b.freqHz);
    const sorted = [...freqs].sort((a, b) => a - b);
    if (freqs.some((f, i) => f !== sorted[i])) {
      const bands = owner.eq.bands.map((b, i) => (i < 4 ? { ...b, freqHz: sorted[i]! } : b));
      mixer.setEqParams(target, { ...owner.eq, bands });
    }
  });

  const KIND_LABEL = { low_shelf: "LOW", peak: "PEAK", high_shelf: "HIGH" } as const;
  const GRID_FREQS = [50, 100, 200, 500, 1000, 2000, 5000, 10000];

  function yForDb(db: number): number {
    return H / 2 - (db / DB_RANGE) * (H / 2 - 8);
  }
  function dbForY(y: number): number {
    return ((H / 2 - y) / (H / 2 - 8)) * DB_RANGE;
  }

  function setBand(i: number, patch: Partial<EqBand>) {
    const bands = owner.eq.bands.map((b, j) => (j === i ? { ...b, ...patch } : b));
    mixer.setEqParams(target, { ...owner.eq, bands, enabled: true });
  }

  function fmtFreq(f: number): string {
    return f >= 1000 ? `${(f / 1000).toFixed(f >= 10000 ? 0 : 1)}k` : `${Math.round(f)}`;
  }

  // ---- canvas drawing (redraws on any eq change via $effect) ----
  $effect(() => {
    const eq = owner.eq;
    const bass = owner.bass;
    const sel = selected;
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = W * dpr;
    canvas.height = H * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const css = getComputedStyle(document.documentElement);
    const col = (name: string) => css.getPropertyValue(name).trim();

    ctx.fillStyle = col("--bg-0");
    ctx.fillRect(0, 0, W, H);

    // grid
    ctx.strokeStyle = `rgba(${col("--ink")}, 0.05)`;
    ctx.lineWidth = 1;
    for (const f of GRID_FREQS) {
      const x = Math.round(freqToX(f, W)) + 0.5;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, H);
      ctx.stroke();
    }
    for (const db of [-12, -6, 6, 12]) {
      const y = Math.round(yForDb(db)) + 0.5;
      ctx.beginPath();
      ctx.moveTo(0, y);
      ctx.lineTo(W, y);
      ctx.stroke();
    }
    // 0 dB line
    ctx.strokeStyle = `rgba(${col("--ink")}, 0.14)`;
    ctx.beginPath();
    ctx.moveTo(0, Math.round(yForDb(0)) + 0.5);
    ctx.lineTo(W, Math.round(yForDb(0)) + 0.5);
    ctx.stroke();

    // grid labels
    ctx.fillStyle = col("--text-3");
    ctx.font = `500 8px ${col("--mono") || "monospace"}`;
    for (const f of [100, 1000, 10000]) {
      ctx.fillText(fmtFreq(f), freqToX(f, W) + 3, H - 4);
    }

    // response curve
    const curve = responseCurve(eq.bands, 160);
    ctx.strokeStyle = eq.enabled ? col("--accent") : col("--text-3");
    ctx.lineWidth = 2;
    ctx.beginPath();
    curve.forEach((p, i) => {
      const x = freqToX(p.f, W);
      const y = yForDb(Math.max(-DB_RANGE, Math.min(DB_RANGE, p.db)));
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    });
    ctx.stroke();

    // subtle fill under curve
    ctx.lineTo(W, yForDb(0));
    ctx.lineTo(0, yForDb(0));
    ctx.closePath();
    ctx.fillStyle = eq.enabled ? col("--accent-glow") : `rgba(${col("--ink")}, 0.03)`;
    ctx.fill();

    // deep bass, on its own line since it runs whether or not the EQ is on
    if (bass.enabled) {
      ctx.strokeStyle = col("--text-1");
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 3]);
      ctx.beginPath();
      responseCurve([bassBand(bass)], 160).forEach((p, i) => {
        if (i === 0) ctx.moveTo(0, yForDb(p.db));
        else if (p.f < 400) ctx.lineTo(freqToX(p.f, W), yForDb(p.db));
      });
      ctx.stroke();
      ctx.setLineDash([]);
    }

    // band handles
    eq.bands.slice(0, 4).forEach((b, i) => {
      const x = freqToX(b.freqHz, W);
      const y = yForDb(b.gainDb);
      ctx.beginPath();
      ctx.arc(x, y, i === sel ? 6 : 5, 0, Math.PI * 2);
      ctx.fillStyle = col("--bg-2");
      ctx.fill();
      ctx.lineWidth = 2;
      ctx.strokeStyle = eq.enabled ? col("--accent") : col("--text-2");
      ctx.stroke();
      if (i === sel) {
        ctx.beginPath();
        ctx.arc(x, y, 9, 0, Math.PI * 2);
        ctx.strokeStyle = col("--accent-glow");
        ctx.lineWidth = 3;
        ctx.stroke();
      }
    });
  });

  // ---- interaction ----
  function bandAt(mx: number, my: number, radius = 14): number | null {
    let best: number | null = null;
    let bestDist = radius;
    owner.eq.bands.slice(0, 4).forEach((b, i) => {
      const dx = freqToX(b.freqHz, W) - mx;
      const dy = yForDb(b.gainDb) - my;
      const d = Math.hypot(dx, dy);
      if (d < bestDist) {
        bestDist = d;
        best = i;
      }
    });
    return best;
  }

  function canvasPos(e: { clientX: number; clientY: number }): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * W, ((e.clientY - r.top) / r.height) * H];
  }

  const gripPos = (g: Grip) => canvasPos({ clientX: g.x, clientY: g.y });
  const TOUCH_RADIUS = 30;

  function moveBand(i: number, mx: number, my: number) {
    // Bands cannot cross: keep each band between its neighbors (small margin)
    // so LOW/PEAK/PEAK/HIGH always appear left-to-right in chip order.
    const bands = owner.eq.bands;
    let lo = i > 0 ? bands[i - 1]!.freqHz * 1.1 : EQ_FMIN;
    let hi = i < 3 ? bands[i + 1]!.freqHz / 1.1 : EQ_FMAX;
    lo = Math.max(EQ_FMIN, lo);
    hi = Math.max(lo, Math.min(EQ_FMAX, hi));
    const freqHz = Math.max(lo, Math.min(hi, xToFreq(mx, W)));
    const gainDb = Math.max(-DB_RANGE, Math.min(DB_RANGE, dbForY(my)));
    setBand(i, {
      freqHz: Math.round(freqHz),
      gainDb: Math.round(gainDb * 10) / 10,
    });
  }
  const drag = {
    down(g: Grip) {
      const hit = bandAt(...gripPos(g), g.touch ? TOUCH_RADIUS : undefined);
      if (hit === null || [...held.values()].includes(hit)) return false;
      selected = hit;
      held.set(g.id, hit);
      return true;
    },
    move(g: Grip) {
      const i = held.get(g.id);
      if (i !== undefined) moveBand(i, ...gripPos(g));
    },
    up(g: Grip) {
      held.delete(g.id);
    },
    double(g: Grip) {
      const hit = bandAt(...gripPos(g), g.touch ? TOUCH_RADIUS : undefined);
      if (hit !== null) setBand(hit, { gainDb: 0 });
    },
  };
  function onwheel(e: WheelEvent) {
    e.preventDefault();
    const [mx, my] = canvasPos(e);
    const hit = bandAt(mx, my) ?? selected;
    const b = owner.eq.bands[hit];
    if (!b) return;
    const dir = e.deltaY < 0 ? 1 : -1;
    const q = Math.max(0.1, Math.min(10, b.q * (dir > 0 ? 1.15 : 1 / 1.15)));
    selected = hit;
    setBand(hit, { q: Math.round(q * 100) / 100 });
  }

  function setBass(patch: Partial<BassParams>) {
    mixer.setBassParams(target, { ...owner.bass, ...patch });
  }

  function toggleEnabled() {
    mixer.setEqParams(target, { ...owner.eq, enabled: !owner.eq.enabled });
  }
  function close() {
    ui.eqTarget = null;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }
</script>

<svelte:window {onkeydown} />

<!-- scrim click closes; Esc handled on window -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="panel" role="dialog" aria-label="Equalizer">
    <header>
      <div class="title">EQ <span class="sub">{owner.label}</span></div>
      <button
        class="enbtn"
        title="Reset all bands to defaults"
        onclick={() =>
          mixer.setEqParams(target, {
            ...owner.eq,
            bands: [
              { kind: "low_shelf", freqHz: 100, gainDb: 0, q: 0.7 },
              { kind: "peak", freqHz: 400, gainDb: 0, q: 1 },
              { kind: "peak", freqHz: 2500, gainDb: 0, q: 1 },
              { kind: "high_shelf", freqHz: 8000, gainDb: 0, q: 0.7 },
              ...owner.eq.bands.slice(4),
            ],
          })}
      >
        RESET
      </button>
      <button class="enbtn" class:active={owner.eq.enabled} aria-pressed={owner.eq.enabled} onclick={toggleEnabled}>
        {owner.eq.enabled ? "ON" : "OFF"}
      </button>
      <button class="closebtn" title="Close" onclick={close}>
        <svg width="11" height="11" viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.25" /></svg>
      </button>
    </header>

    <canvas
      bind:this={canvas}
      style:width="{W}px"
      style:height="{H}px"
      use:grip={drag}
      {onwheel}
      title="Drag dots: freq/gain · wheel: Q · double-click: reset band"
    ></canvas>

    <div class="bands">
      {#each owner.eq.bands.slice(0, 4) as b, i}
        <button class="band" class:sel={i === selected} onclick={() => (selected = i)}>
          <span class="kind">{KIND_LABEL[b.kind]}</span>
          <span class="vals">{fmtFreq(b.freqHz)}Hz {b.gainDb > 0 ? "+" : ""}{b.gainDb.toFixed(1)}dB Q{b.q.toFixed(1)}</span>
        </button>
      {/each}
    </div>

    <div class="bass">
      <div class="basshead">
        <button
          class="enbtn"
          class:active={owner.bass.enabled}
          aria-pressed={owner.bass.enabled}
          title="Boost the lowest bass, below 60 Hz. Works with the EQ on or off."
          onclick={() => setBass({ enabled: !owner.bass.enabled })}
        >
          DEEP BASS
        </button>
        <button
          class="enbtn"
          class:active={owner.bass.enabled && owner.bass.headroom}
          aria-pressed={owner.bass.headroom}
          title="Makes room for the boost, so it can't distort or make the limiter push the rest of the sound down"
          onclick={() => setBass({ headroom: !owner.bass.headroom })}
        >
          KEEP CLEAN
        </button>
      </div>
      <Knob
        label="AMOUNT"
        min={0}
        max={12}
        value={owner.bass.gainDb}
        defaultValue={6}
        enabled={owner.bass.enabled}
        fmt={(v) => `+${v.toFixed(1)} dB`}
        onchange={(v) => setBass({ gainDb: Math.round(v * 10) / 10, enabled: true })}
      />
      <Knob
        label="FREQ"
        min={25}
        max={55}
        value={owner.bass.freqHz}
        defaultValue={36}
        enabled={owner.bass.enabled}
        fmt={(v) => `${Math.round(v)} Hz`}
        onchange={(v) => setBass({ freqHz: Math.round(v), enabled: true })}
      />
      <p>
        {#if !owner.bass.enabled}
          Lifts the lowest bass, under 60 Hz, and leaves 80 Hz and up nearly alone.
        {:else if owner.bass.headroom}
          Everything else is {owner.bass.gainDb.toFixed(1)} dB quieter to make room. Turn up your speakers to match.
        {:else}
          Full volume. Loud bass can reach the limiter, which ducks the rest.
        {/if}
      </p>
    </div>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(10, 11, 13, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .panel {
    width: 420px;
    background: var(--bg-2);
    border: 1px solid var(--border-1);
    border-radius: 6px;
    box-shadow: inset 0 1px 0 var(--hl-top), 0 8px 24px rgba(0, 0, 0, 0.6);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title {
    flex: 1;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
  }
  .title .sub {
    color: var(--text-2);
    font-weight: 500;
    margin-left: 6px;
  }
  .enbtn {
    height: 22px;
    padding: 0 10px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .enbtn.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  .closebtn {
    width: 24px;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    border-radius: 2px;
  }
  .closebtn:hover {
    background: var(--mute);
    color: #fff;
  }
  canvas {
    display: block;
    border: 1px solid var(--border-0);
    border-radius: 2px;
    cursor: crosshair;
    touch-action: none;
  }
  .bands {
    display: grid;
    grid-template-columns: repeat(4, 1fr);
    gap: 4px;
  }
  .band {
    display: flex;
    flex-direction: column;
    gap: 2px;
    align-items: center;
    padding: 5px 2px;
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .band:hover {
    background: var(--bg-4);
  }
  .band.sel {
    border-color: var(--accent);
  }
  .kind {
    font-size: 9px;
    letter-spacing: 0.08em;
    color: var(--text-2);
  }
  .band.sel .kind {
    color: var(--accent);
  }
  .vals {
    font: 500 9px var(--mono);
    color: var(--text-1);
    white-space: nowrap;
  }
  .bass {
    display: flex;
    align-items: center;
    gap: 16px;
    padding-top: 10px;
    border-top: 1px solid var(--border-0);
  }
  .basshead {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }
  .bass p {
    flex: 1;
    margin: 0;
    font-size: 11px;
    line-height: 1.4;
    color: var(--text-2);
  }
  :global([data-touch]) .enbtn {
    height: 36px;
    min-width: 56px;
  }
  :global([data-touch]) .closebtn {
    width: 44px;
    height: 36px;
  }
</style>
