<script lang="ts">
  import { vdrag } from "../lib/utils/vdrag";
  import { dbToPos, posToDb } from "../lib/utils/db";

  interface Props {
    value: number;
    onchange: (db: number) => void;
    onstart?: () => void;
    onend?: () => void;
  }
  let { value, onchange, onstart, onend }: Props = $props();

  /** Travel follows the rendered height so taller windows get longer throw. */
  let travel = $state(200);
  let handleTop = $derived((1 - dbToPos(value)) * travel);

  function nudge(e: KeyboardEvent) {
    const step = e.shiftKey ? 0.1 : 0.5;
    let db = value === -Infinity ? -72 : value;
    switch (e.key) {
      case "ArrowUp":
        db += step;
        break;
      case "ArrowDown":
        db -= step;
        break;
      case "PageUp":
        db += 3;
        break;
      case "PageDown":
        db -= 3;
        break;
      case "Home":
        db = 0;
        break;
      case "End":
        db = -Infinity;
        break;
      default:
        return;
    }
    e.preventDefault();
    onchange(db === -Infinity ? db : Math.max(-72, Math.min(12, db)));
  }
</script>

<div
  class="fader"
  role="slider"
  tabindex="0"
  aria-label="Gain"
  aria-valuemin={-72}
  aria-valuemax={12}
  aria-valuenow={value === -Infinity ? -72 : Math.round(value * 10) / 10}
  bind:clientHeight={travel}
  onkeydown={nudge}
  use:vdrag={{
    get: () => dbToPos(value),
    set: (p) => onchange(posToDb(p)),
    pixels: () => travel,
    reset: () => dbToPos(0),
    wheelStep: 0.5 / 84,
    jump: (y, el) => 1 - (y - el.getBoundingClientRect().top) / travel,
    onStart: onstart,
    onEnd: onend,
  }}
>
  <div class="track"></div>
  <div class="lit" style:top="{handleTop}px"></div>
  <div class="handle" style:top="{handleTop}px"></div>
</div>

<style>
  .fader {
    position: relative;
    width: 34px;
    height: 100%;
    min-height: var(--fader-h);
    cursor: ns-resize;
    touch-action: none;
  }
  .track {
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    top: 0;
    bottom: 0;
    width: 4px;
    background: var(--bg-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 2px rgba(0, 0, 0, 0.6);
  }
  .lit {
    display: none;
  }
  .handle {
    position: absolute;
    left: 0;
    width: 34px;
    height: 14px;
    margin-top: -7px;
    background: var(--bg-3);
    border: 1px solid var(--border-1);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top), 0 1px 2px rgba(0, 0, 0, 0.4);
  }
  .handle::after {
    content: "";
    position: absolute;
    left: 4px;
    right: 4px;
    top: 50%;
    height: 2px;
    transform: translateY(-50%);
    background: var(--text-1);
    border-radius: 1px;
  }
  .fader:hover .handle {
    background: var(--bg-4);
  }
  .fader:global(.dragging) .handle {
    border-color: var(--accent);
  }
  /* Shaded look: the track lights up to the setting, the cap has depth. */
  :global([data-shaded]) .lit {
    display: block;
    position: absolute;
    left: 50%;
    transform: translateX(-50%);
    bottom: 0;
    width: 4px;
    border-radius: 2px;
    background: var(--strip, var(--accent));
    opacity: 0.75;
  }
  :global([data-shaded]) .handle {
    height: 22px;
    margin-top: -11px;
    border-radius: 3px;
    border-color: rgba(0, 0, 0, 0.55);
    /* Raised edges and a dished middle, lit from above. */
    background:
      linear-gradient(
        rgba(255, 255, 255, 0.3),
        rgba(255, 255, 255, 0.1) 22%,
        rgba(0, 0, 0, 0.26) 46%,
        rgba(255, 255, 255, 0.02) 54%,
        rgba(255, 255, 255, 0.16) 80%,
        rgba(0, 0, 0, 0.22)
      ),
      var(--bg-4);
    box-shadow: 0 3px 5px rgba(0, 0, 0, 0.5);
  }
  :global([data-shaded]) .handle::after {
    left: 0;
    right: 0;
    background: var(--strip, var(--text-1));
    border-radius: 0;
    box-shadow: 0 1px 0 rgba(0, 0, 0, 0.45);
  }
  :global([data-touch]) .fader,
  :global([data-touch]) .handle {
    width: 44px;
  }
  :global(:root[data-touch]) .handle {
    height: 32px;
    margin-top: -16px;
    border-radius: 4px;
  }
  /* Grab anywhere over the dB scale too, not just the fader column. */
  :global([data-touch]) .fader::before {
    content: "";
    position: absolute;
    inset: -8px -6px -8px -22px;
  }
</style>
