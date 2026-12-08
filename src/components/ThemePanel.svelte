<script lang="ts">
  import { theme } from "../lib/state/theme.svelte";
  import {
    DEFAULT_COLORS,
    hexToHsv,
    hsvToHex,
    normalizeHex,
    PRESETS,
    type Hsv,
    type ThemeColors,
  } from "../lib/utils/color";
  import { grip, type Grip } from "../lib/utils/grip";
  import SidePanel from "./SidePanel.svelte";

  const ROWS: [keyof ThemeColors, string][] = [
    ["accent", "Accent"],
    ["background", "Background"],
    ["text", "Text"],
    ["mute", "Mute"],
    ["solo", "Solo"],
    ["meterLow", "Meter low"],
    ["meterMid", "Meter mid"],
    ["meterHigh", "Meter high"],
  ];

  let selected = $state<keyof ThemeColors>("accent");
  let current = $derived(theme.colors[selected]);

  /** The picker's own position. Greys and black have no hue, so reading it back
   *  from the color alone would throw the hue slider to red mid-drag. */
  let picked = $state.raw<Hsv>(hexToHsv(theme.colors.accent));
  let hsv = $derived(hsvToHex(picked) === current ? picked : hexToHsv(current));

  function pick(next: Hsv) {
    picked = next;
    theme.set({ [selected]: hsvToHex(next) });
  }

  const unit = (n: number) => Math.max(0, Math.min(1, n));
  /** Drag anywhere on `el`; `to` gets the position as 0–1 fractions. */
  function dragOn(el: () => HTMLElement, to: (x: number, y: number) => void) {
    const move = (g: Grip) => {
      const r = el().getBoundingClientRect();
      to(unit((g.x - r.left) / r.width), unit((g.y - r.top) / r.height));
    };
    return { down: move, move, up() {} };
  }
  let pad: HTMLElement;
  let hue: HTMLElement;
  const padDrag = dragOn(() => pad, (x, y) => pick([hsv[0], x, 1 - y]));
  const hueDrag = dragOn(() => hue, (x) => pick([x * 360, hsv[1], hsv[2]]));

  const ARROWS: Record<string, [number, number]> = {
    ArrowLeft: [-1, 0],
    ArrowRight: [1, 0],
    ArrowUp: [0, 1],
    ArrowDown: [0, -1],
  };
  function padKey(e: KeyboardEvent) {
    const d = ARROWS[e.key];
    if (!d) return;
    e.preventDefault();
    pick([hsv[0], unit(hsv[1] + d[0] * 0.02), unit(hsv[2] + d[1] * 0.02)]);
  }
  function hueKey(e: KeyboardEvent) {
    const d = ARROWS[e.key];
    if (!d) return;
    e.preventDefault();
    pick([Math.max(0, Math.min(360, hsv[0] + (d[0] + d[1]) * 3)), hsv[1], hsv[2]]);
  }

  function typed(e: Event & { currentTarget: HTMLInputElement }) {
    const hex = normalizeHex(e.currentTarget.value);
    if (hex) theme.set({ [selected]: hex });
    e.currentTarget.value = theme.colors[selected];
  }
</script>

<SidePanel title="Colors">
  {#snippet actions()}
    <button class="btn" title="Back to the original colors" onclick={() => theme.set(DEFAULT_COLORS)}>RESET</button>
  {/snippet}

  <div class="presets">
    {#each PRESETS as p (p.name)}
      <button
        class="preset"
        class:sel={theme.matches(p.colors)}
        aria-pressed={theme.matches(p.colors)}
        onclick={() => theme.set(p.colors)}
      >
        <span class="chip" style:background={p.colors.background}>
          <i style:background={p.colors.accent}></i>
          <i style:background={p.colors.meterLow}></i>
        </span>
        {p.name}
      </button>
    {/each}
  </div>

  <div class="rows">
    {#each ROWS as [key, label] (key)}
      <button class="row" class:sel={key === selected} aria-pressed={key === selected} onclick={() => (selected = key)}>
        <span class="swatch" style:background={theme.colors[key]}></span>
        {label}
      </button>
    {/each}
  </div>

  <div
    class="pad"
    bind:this={pad}
    use:grip={padDrag}
    style:--hue="hsl({hsv[0]} 100% 50%)"
    role="slider"
    tabindex="0"
    aria-label="Saturation and brightness"
    aria-valuenow={Math.round(hsv[2] * 100)}
    aria-valuetext="saturation {Math.round(hsv[1] * 100)}%, brightness {Math.round(hsv[2] * 100)}%"
    onkeydown={padKey}
  >
    <span class="dot" style:left="{hsv[1] * 100}%" style:top="{(1 - hsv[2]) * 100}%" style:background={current}></span>
  </div>
  <div
    class="hue"
    bind:this={hue}
    use:grip={hueDrag}
    role="slider"
    tabindex="0"
    aria-label="Hue"
    aria-valuemin="0"
    aria-valuemax="360"
    aria-valuenow={Math.round(hsv[0])}
    onkeydown={hueKey}
  >
    <span class="dot" style:left="{(hsv[0] / 360) * 100}%" style:top="50%" style:background="hsl({hsv[0]} 100% 50%)"></span>
  </div>

  <label class="hex">
    HEX
    <input value={current} maxlength="7" spellcheck="false" onchange={typed} />
  </label>
</SidePanel>

<style>
  .preset,
  .row {
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    color: var(--text-2);
  }
  .preset:hover,
  .row:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .presets {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 4px;
  }
  .preset {
    padding: 4px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 4px;
    font-size: 10px;
  }
  .chip {
    width: 100%;
    height: 18px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 4px;
    border: 1px solid var(--border-1);
    border-radius: 2px;
  }
  .chip i {
    width: 8px;
    height: 8px;
    border-radius: 1px;
  }
  .rows {
    display: grid;
    grid-template-columns: repeat(2, 1fr);
    gap: 4px;
  }
  .row {
    height: 26px;
    padding: 0 6px;
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11px;
  }
  .preset.sel,
  .row.sel {
    border-color: var(--accent);
    color: var(--text-1);
  }
  .swatch {
    width: 14px;
    height: 14px;
    flex: none;
    border: 1px solid var(--border-1);
    border-radius: 2px;
  }
  .pad,
  .hue {
    position: relative;
    border-radius: 2px;
    cursor: crosshair;
    touch-action: none;
  }
  .pad {
    height: 120px;
    background:
      linear-gradient(to top, #000, transparent),
      linear-gradient(to right, #fff, transparent),
      var(--hue);
  }
  .hue {
    height: 16px;
    background: linear-gradient(to right, #f00, #ff0, #0f0, #0ff, #00f, #f0f, #f00);
  }
  .dot {
    position: absolute;
    width: 12px;
    height: 12px;
    margin: -6px 0 0 -6px;
    border: 2px solid #fff;
    border-radius: 50%;
    box-shadow: 0 0 0 1px rgba(0, 0, 0, 0.6);
    pointer-events: none;
  }
  .hex {
    display: flex;
    align-items: center;
    gap: 8px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    color: var(--text-2);
  }
  .hex input {
    flex: 1;
  }
  :global([data-touch]) .row,
  :global([data-touch]) .hue {
    height: 36px;
  }
</style>
