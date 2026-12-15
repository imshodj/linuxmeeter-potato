<script lang="ts">
  import type { StripState } from "../lib/types";
  import { mixer } from "../lib/state/mixer.svelte";
  import { ui } from "../lib/state/ui.svelte";
  import { grip, type Grip } from "../lib/utils/grip";
  import Knob from "./Knob.svelte";
  import { applyPreset, matchPreset, PRESETS, type Preset } from "../lib/presets";

  interface Props {
    strip: StripState;
  }
  let { strip }: Props = $props();

  // ---- compressor transfer curve ----
  const CW = 150;
  const CH = 150;
  const DB_MIN = -60; // both axes: -60..0 dBFS

  let canvas: HTMLCanvasElement;
  let dragging = $state(false);
  let hover = $state<"knee" | "slope" | null>(null);

  const xFor = (db: number) => ((db - DB_MIN) / -DB_MIN) * CW;
  const yFor = (db: number) => CH - ((db - DB_MIN) / -DB_MIN) * CH;
  const xDb = (x: number) => DB_MIN + (x / CW) * -DB_MIN;
  const yDb = (y: number) => DB_MIN + ((CH - y) / CH) * -DB_MIN;

  function transfer(inDb: number): number {
    const c = strip.comp;
    const out = inDb <= c.thresholdDb ? inDb : c.thresholdDb + (inDb - c.thresholdDb) / Math.max(1, c.ratio);
    return out + c.makeupDb;
  }

  function setComp(patch: Partial<StripState["comp"]>, enable = true) {
    mixer.setCompParams(strip.id, { ...strip.comp, ...patch, ...(enable ? { enabled: true } : {}) });
  }
  function setGate(patch: Partial<StripState["gate"]>, enable = true) {
    mixer.setGateParams(strip.id, { ...strip.gate, ...patch, ...(enable ? { enabled: true } : {}) });
  }

  $effect(() => {
    const c = strip.comp;
    void c; // track
    const ctx = canvas?.getContext("2d");
    if (!ctx) return;
    const dpr = window.devicePixelRatio || 1;
    canvas.width = CW * dpr;
    canvas.height = CH * dpr;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const css = getComputedStyle(document.documentElement);
    const col = (n: string) => css.getPropertyValue(n).trim();

    ctx.fillStyle = col("--bg-0");
    ctx.fillRect(0, 0, CW, CH);

    // grid every 12 dB + unity diagonal
    ctx.strokeStyle = `rgba(${col("--ink")}, 0.05)`;
    ctx.lineWidth = 1;
    for (let db = -48; db < 0; db += 12) {
      const x = Math.round(xFor(db)) + 0.5;
      const y = Math.round(yFor(db)) + 0.5;
      ctx.beginPath();
      ctx.moveTo(x, 0);
      ctx.lineTo(x, CH);
      ctx.moveTo(0, y);
      ctx.lineTo(CW, y);
      ctx.stroke();
    }
    ctx.strokeStyle = `rgba(${col("--ink")}, 0.12)`;
    ctx.setLineDash([3, 3]);
    ctx.beginPath();
    ctx.moveTo(xFor(DB_MIN), yFor(DB_MIN));
    ctx.lineTo(xFor(0), yFor(0));
    ctx.stroke();
    ctx.setLineDash([]);

    // transfer curve — slope segment gets a hover/drag highlight
    const curveCol = c.enabled ? col("--accent") : col("--text-3");
    const slopeHot = hover === "slope" || (dragging && dragMode === "slope");
    ctx.lineWidth = 2;
    ctx.strokeStyle = curveCol;
    ctx.beginPath();
    for (let px = 0; px <= Math.min(CW, xFor(c.thresholdDb)); px += 2) {
      const y = yFor(Math.max(DB_MIN, Math.min(0, transfer(xDb(px)))));
      if (px === 0) ctx.moveTo(px, y);
      else ctx.lineTo(px, y);
    }
    ctx.stroke();
    ctx.lineWidth = slopeHot ? 3.5 : 2;
    ctx.strokeStyle = slopeHot ? col("--accent-hi") : curveCol;
    ctx.beginPath();
    let first = true;
    for (let px = Math.max(0, Math.floor(xFor(c.thresholdDb))); px <= CW; px += 2) {
      const y = yFor(Math.max(DB_MIN, Math.min(0, transfer(xDb(px)))));
      if (first) {
        ctx.moveTo(px, y);
        first = false;
      } else ctx.lineTo(px, y);
    }
    ctx.stroke();

    // knee point (threshold, threshold+makeup)
    const kneeHot = hover === "knee" || (dragging && dragMode === "knee");
    const kx = xFor(c.thresholdDb);
    const ky = yFor(Math.max(DB_MIN, Math.min(0, c.thresholdDb + c.makeupDb)));
    ctx.beginPath();
    ctx.arc(kx, ky, kneeHot ? 7 : 5, 0, Math.PI * 2);
    ctx.fillStyle = col("--bg-2");
    ctx.fill();
    ctx.lineWidth = 2;
    ctx.strokeStyle = c.enabled ? (kneeHot ? col("--accent-hi") : col("--accent")) : col("--text-2");
    ctx.stroke();
    if (kneeHot) {
      ctx.beginPath();
      ctx.arc(kx, ky, 11, 0, Math.PI * 2);
      ctx.strokeStyle = col("--accent-glow");
      ctx.lineWidth = 3;
      ctx.stroke();
    }
  });

  function canvasPos(e: { clientX: number; clientY: number }): [number, number] {
    const r = canvas.getBoundingClientRect();
    return [((e.clientX - r.left) / r.width) * CW, ((e.clientY - r.top) / r.height) * CH];
  }

  /** Direct manipulation: the grabbed point of the curve stays under the
   *  pointer. "knee" carries threshold+makeup (with grab offset so nothing
   *  jumps); "slope" solves the ratio so the curve passes through the pointer. */
  let dragMode: "knee" | "slope" = "knee";
  let grabOffset = { x: 0, y: 0 };

  function hitTest(mx: number, my: number, radius = 14): "knee" | "slope" | null {
    const c = strip.comp;
    const kx = xFor(c.thresholdDb);
    const ky = yFor(Math.max(DB_MIN, Math.min(0, c.thresholdDb + c.makeupDb)));
    if (Math.hypot(kx - mx, ky - my) < radius) return "knee";
    // Near the curve, right of the knee?
    if (mx > kx + 6) {
      const curveY = yFor(Math.max(DB_MIN, Math.min(0, transfer(xDb(mx)))));
      if (Math.abs(curveY - my) < radius) return "slope";
    }
    return null;
  }

  let owner: number | null = null;

  function down(g: Grip): boolean {
    if (owner !== null) return false;
    const [mx, my] = canvasPos({ clientX: g.x, clientY: g.y });
    const mode = hitTest(mx, my, g.touch ? 26 : undefined);
    if (!mode) return false;
    const c = strip.comp;
    dragMode = mode;
    grabOffset = {
      x: xFor(c.thresholdDb) - mx,
      y: yFor(Math.max(DB_MIN, Math.min(0, c.thresholdDb + c.makeupDb))) - my,
    };
    owner = g.id;
    dragging = true;
    return true;
  }
  function onpointermove(e: PointerEvent) {
    if (!dragging && e.pointerType !== "touch") hover = hitTest(...canvasPos(e));
  }
  function move(g: Grip) {
    const [mx, my] = canvasPos({ clientX: g.x, clientY: g.y });
    const c = strip.comp;
    if (dragMode === "knee") {
      const thresholdDb = Math.round(Math.max(-60, Math.min(0, xDb(mx + grabOffset.x))));
      const makeupDb = Math.round(Math.max(-12, Math.min(24, yDb(my + grabOffset.y) - thresholdDb)) * 2) / 2;
      setComp({ thresholdDb, makeupDb });
    } else {
      // Solve ratio so the curve passes through the pointer:
      // out = T + (in - T)/ratio + makeup  =>  ratio = (in - T) / (out - T - makeup)
      const inDb = Math.max(c.thresholdDb + 2, xDb(mx));
      const outAboveKnee = yDb(my) - c.thresholdDb - c.makeupDb;
      const ratio = Math.max(1, Math.min(20, (inDb - c.thresholdDb) / Math.max(0.15, outAboveKnee)));
      setComp({ ratio: Math.round(ratio * 10) / 10 });
    }
  }
  function up() {
    owner = null;
    dragging = false;
  }
  function onpointerleave() {
    if (!dragging) hover = null;
  }
  function resetCurve() {
    setComp({ thresholdDb: -18, makeupDb: 0, ratio: 4 }, false);
  }

  const COMP_DEFAULTS = { thresholdDb: -18, ratio: 4, attackMs: 20, releaseMs: 100, makeupDb: 0 };
  const GATE_DEFAULTS = { thresholdDb: -40, attackMs: 20, releaseMs: 100, holdMs: 50 };

  function resetComp() {
    mixer.setCompParams(strip.id, { ...strip.comp, ...COMP_DEFAULTS });
  }
  function resetGate() {
    mixer.setGateParams(strip.id, { ...strip.gate, ...GATE_DEFAULTS });
  }

  // ---- enhancements ----
  const DEESS_DEFAULTS = { thresholdDb: -30, freqHz: 6000, ratio: 6 };
  let canDenoise = $derived(strip.kind === "hardware" && mixer.denoiseAvailable);
  let activePreset = $derived(matchPreset(strip, mixer.denoiseAvailable));

  function setDeess(patch: Partial<StripState["deess"]>, enable = true) {
    mixer.setDeessParams(strip.id, { ...strip.deess, ...patch, ...(enable ? { enabled: true } : {}) });
  }
  function resetDeess() {
    mixer.setDeessParams(strip.id, { ...strip.deess, ...DEESS_DEFAULTS });
  }
  /** Knobs never switch DENOISE on: that rebuilds the strip (a short dropout). */
  function setDenoise(patch: Partial<StripState["denoise"]>) {
    mixer.setDenoiseParams(strip.id, { ...strip.denoise, ...patch });
  }
  function usePreset(p: Preset) {
    const r = applyPreset(strip, p, mixer.denoiseAvailable);
    mixer.setGateParams(strip.id, r.gate);
    mixer.setCompParams(strip.id, r.comp);
    mixer.setDeessParams(strip.id, r.deess);
    mixer.setEqParams({ strip: strip.id }, r.eq);
    if (canDenoise) mixer.setDenoiseParams(strip.id, r.denoise);
  }

  const fmtKhz = (v: number) => `${(v / 1000).toFixed(1)} kHz`;
  const fmtPct = (v: number) => `${Math.round(v)}%`;

  function close() {
    ui.dynStrip = null;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }

  const fmtMs = (v: number) => (v < 10 ? `${v.toFixed(1)} ms` : `${Math.round(v)} ms`);
</script>

<svelte:window {onkeydown} />

<!-- scrim click closes; Esc handled on window -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="panel" role="dialog" aria-label="Dynamics">
    <header>
      <div class="title">DYNAMICS &amp; ENHANCE <span class="sub">{strip.label}</span></div>
      <button class="closebtn" title="Close" onclick={close}>
        <svg width="11" height="11" viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.25" /></svg>
      </button>
    </header>

    <div class="cols">
    <div class="col">
    <section>
      <div class="sechead">
        <span class="secname">COMPRESSOR</span>
        <span class="secbtns">
          <button class="enbtn" title="Reset compressor to defaults" onclick={resetComp}>RESET</button>
          <button
            class="enbtn"
            class:active={strip.comp.enabled}
            aria-pressed={strip.comp.enabled}
            onclick={() => mixer.setCompParams(strip.id, { ...strip.comp, enabled: !strip.comp.enabled })}
          >
            {strip.comp.enabled ? "ON" : "OFF"}
          </button>
        </span>
      </div>
      <div class="comprow">
        <canvas
          bind:this={canvas}
          style:width="{CW}px"
          style:height="{CH}px"
          use:grip={{ down, move, up, double: resetCurve }}
          {onpointermove}
          {onpointerleave}
          style:cursor={hover === "knee" ? "move" : hover === "slope" ? "ns-resize" : "default"}
          title="Drag knee: threshold + makeup · drag slope: ratio · double-click: reset"
        ></canvas>
        <div class="knobs">
          <Knob label="THRESH" min={-60} max={0} value={strip.comp.thresholdDb} defaultValue={-18} onchange={(v) => setComp({ thresholdDb: v })} />
          <Knob label="RATIO" min={1} max={20} taper="log" value={strip.comp.ratio} defaultValue={4} fmt={(v) => `${v.toFixed(1)}:1`} onchange={(v) => setComp({ ratio: Math.round(v * 10) / 10 })} />
          <Knob label="MAKEUP" min={-12} max={24} value={strip.comp.makeupDb} defaultValue={0} onchange={(v) => setComp({ makeupDb: Math.round(v * 2) / 2 })} />
          <Knob label="ATTACK" min={0.1} max={500} taper="log" value={strip.comp.attackMs} defaultValue={20} fmt={fmtMs} onchange={(v) => setComp({ attackMs: Math.round(v * 10) / 10 })} />
          <Knob label="RELEASE" min={10} max={2000} taper="log" value={strip.comp.releaseMs} defaultValue={100} fmt={fmtMs} onchange={(v) => setComp({ releaseMs: Math.round(v) })} />
        </div>
      </div>
    </section>

    <div class="sep"></div>

    <section>
      <div class="sechead">
        <span class="secname">GATE</span>
        <span class="secbtns">
          <button class="enbtn" title="Reset gate to defaults" onclick={resetGate}>RESET</button>
          <button
            class="enbtn"
            class:active={strip.gate.enabled}
            aria-pressed={strip.gate.enabled}
            onclick={() => mixer.setGateParams(strip.id, { ...strip.gate, enabled: !strip.gate.enabled })}
          >
            {strip.gate.enabled ? "ON" : "OFF"}
          </button>
        </span>
      </div>
      <div class="knobs gaterow">
        <Knob label="THRESH" min={-70} max={0} value={strip.gate.thresholdDb} defaultValue={-40} onchange={(v) => setGate({ thresholdDb: v })} />
        <Knob label="ATTACK" min={0.1} max={500} taper="log" value={strip.gate.attackMs} defaultValue={20} fmt={fmtMs} onchange={(v) => setGate({ attackMs: Math.round(v * 10) / 10 })} />
        <Knob label="RELEASE" min={10} max={2000} taper="log" value={strip.gate.releaseMs} defaultValue={100} fmt={fmtMs} onchange={(v) => setGate({ releaseMs: Math.round(v) })} />
        <Knob label="HOLD" min={1} max={1000} taper="log" value={strip.gate.holdMs} defaultValue={50} fmt={fmtMs} onchange={(v) => setGate({ holdMs: Math.round(v) })} />
      </div>
    </section>
    </div>

    <div class="vsep"></div>

    <div class="col">
    <section>
      <div class="sechead">
        <span class="secname">PRESETS</span>
      </div>
      <div class="presets">
        {#each PRESETS as p (p.id)}
          <button class="enbtn preset" class:active={activePreset === p.id} title={p.title} onclick={() => usePreset(p)}>{p.label}</button>
        {/each}
      </div>
    </section>

    <div class="sep"></div>

    <section>
      <div class="sechead">
        <span class="secname">AI DENOISE</span>
        <span class="secbtns">
          <button
            class="enbtn"
            class:active={strip.denoise.enabled && canDenoise}
            aria-pressed={strip.denoise.enabled}
            disabled={!canDenoise}
            title={canDenoise ? "RNNoise neural noise removal (switching it rebuilds the input: a short dropout)" : ""}
            onclick={() => setDenoise({ enabled: !strip.denoise.enabled })}
          >
            {strip.denoise.enabled && canDenoise ? "ON" : "OFF"}
          </button>
        </span>
      </div>
      {#if strip.kind !== "hardware"}
        <p class="note">For hardware inputs (mics) only.</p>
      {:else if !mixer.denoiseAvailable}
        <p class="note">Needs RNNoise: install <code>noise-suppression-for-voice</code>, then restart the mixer.</p>
      {:else}
        <div class="knobs dnrow" class:dim={!strip.denoise.enabled}>
          <Knob label="AMOUNT" min={0} max={100} value={strip.denoise.amount} defaultValue={100} fmt={fmtPct} onchange={(v) => setDenoise({ amount: Math.round(v) })} />
          <Knob label="VOICE GATE" min={0} max={95} value={strip.denoise.voiceGate} defaultValue={0} fmt={(v) => (Math.round(v) === 0 ? "OFF" : fmtPct(v))} onchange={(v) => setDenoise({ voiceGate: Math.round(v) })} />
          <Knob label="GRACE" min={0} max={1000} value={strip.denoise.graceMs} defaultValue={200} fmt={fmtMs} onchange={(v) => setDenoise({ graceMs: Math.round(v / 10) * 10 })} />
        </div>
      {/if}
    </section>

    <div class="sep"></div>

    <section>
      <div class="sechead">
        <span class="secname">DE-ESSER</span>
        <span class="secbtns">
          <button class="enbtn" title="Reset de-esser to defaults" onclick={resetDeess}>RESET</button>
          <button
            class="enbtn"
            class:active={strip.deess.enabled}
            aria-pressed={strip.deess.enabled}
            onclick={() => mixer.setDeessParams(strip.id, { ...strip.deess, enabled: !strip.deess.enabled })}
          >
            {strip.deess.enabled ? "ON" : "OFF"}
          </button>
        </span>
      </div>
      <div class="knobs dnrow">
        <Knob label="THRESH" min={-60} max={0} value={strip.deess.thresholdDb} defaultValue={-30} onchange={(v) => setDeess({ thresholdDb: v })} />
        <Knob label="FREQ" min={2000} max={12000} taper="log" value={strip.deess.freqHz} defaultValue={6000} fmt={fmtKhz} onchange={(v) => setDeess({ freqHz: Math.round(v / 100) * 100 })} />
        <Knob label="RATIO" min={1} max={20} taper="log" value={strip.deess.ratio} defaultValue={6} fmt={(v) => `${v.toFixed(1)}:1`} onchange={(v) => setDeess({ ratio: Math.round(v * 10) / 10 })} />
      </div>
    </section>
    </div>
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
    width: min(860px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
    overflow-y: auto;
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
  .sep {
    height: 1px;
    background: var(--border-0);
    margin: 0 -12px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sechead {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .secname {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--text-2);
  }
  .secbtns {
    display: flex;
    gap: 4px;
  }
  .enbtn {
    height: 20px;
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
  canvas {
    display: block;
    border: 1px solid var(--border-0);
    border-radius: 2px;
    cursor: crosshair;
    touch-action: none;
    flex: none;
  }
  .comprow {
    display: flex;
    gap: 14px;
    align-items: flex-start;
  }
  .knobs {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 10px 6px;
    flex: 1;
  }
  .cols {
    display: flex;
    flex-wrap: wrap;
    gap: 12px;
  }
  .col {
    flex: 1 1 380px;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .vsep {
    width: 1px;
    background: var(--border-0);
  }
  .presets {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }
  .enbtn:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .note {
    margin: 0;
    font-size: 11px;
    line-height: 1.4;
    color: var(--text-3);
  }
  .note code {
    font: 500 10.5px var(--mono);
    color: var(--text-2);
  }
  .dnrow {
    grid-template-columns: repeat(3, 1fr);
  }
  .dim {
    opacity: 0.55;
  }
  .gaterow {
    grid-template-columns: repeat(4, 1fr);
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
