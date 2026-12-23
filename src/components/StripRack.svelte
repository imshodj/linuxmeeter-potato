<script lang="ts">
  import type { StripState } from "../lib/types";
  import { mixer } from "../lib/state/mixer.svelte";
  import { FRAME, initWindowSize } from "../lib/window";
  import { collapse, collapsedBuses, isUnused, isUnusedBus } from "../lib/state/stripview.svelte";
  import { touch } from "../lib/state/touch.svelte";
  import { zoom } from "../lib/state/zoom.svelte";
  import CollapsedStrip from "./CollapsedStrip.svelte";
  import InputStrip from "./InputStrip.svelte";
  import BusStrip from "./BusStrip.svelte";

  let hardware = $derived(mixer.strips.filter((s) => s.kind === "hardware"));
  let virtual = $derived(mixer.strips.filter((s) => s.kind === "virtual"));
  let unused = $derived(hardware.filter(isUnused).map((s) => s.id));
  let unusedHidden = $derived(unused.every((id) => collapse.has(id)));

  let unusedBuses = $derived(mixer.buses.filter(isUnusedBus).map((b) => b.id));
  let unusedBusesHidden = $derived(unusedBuses.every((id) => collapsedBuses.has(id)));

  const WINDOW_H = 860;
  /** Topbar + rack padding + the groups' min-height: everything visible. */
  const naturalHeight = () => (touch.on ? 48 : 40) + 32 + 560;
  let rack: HTMLElement;
  let fitted = false;

  function contentWidth(): number {
    const groups = Array.from(rack.querySelectorAll<HTMLElement>(".group"));
    return groups.reduce((sum, g) => sum + g.offsetWidth, 0) + 16 * (groups.length + 1);
  }

  // Tell FIT mode how big the mixer is whenever its population or layout changes.
  $effect(() => {
    void touch.on;
    void collapse.ids;
    void collapsedBuses.ids;
    void mixer.strips.length;
    void mixer.buses.length;
    if (!rack) return;
    requestAnimationFrame(() => zoom.setNatural(contentWidth(), naturalHeight()));
  });

  // Once, at startup: restore the user's window size, or on first run fit the
  // window to the strip content (clamped to the screen). The rack scrolls if
  // the window is smaller than the mixer.
  $effect(() => {
    void mixer.strips.length;
    void mixer.buses.length;
    if (!rack || fitted || mixer.strips.length === 0) return;
    fitted = true;
    // First run: tuck away what has no device, so every output is in view.
    if (collapse.fresh && unused.length > 0) collapse.set(unused, true);
    if (collapsedBuses.fresh && unusedBuses.length > 0) collapsedBuses.set(unusedBuses, true);
    requestAnimationFrame(() => {
      const z = zoom.level;
      const w = Math.min(contentWidth() * z + 2 * FRAME, window.screen.availWidth - 32);
      const h = Math.min(WINDOW_H * z + FRAME, window.screen.availHeight - 32);
      // FIT mode scales to the window instead of the other way round.
      void initWindowSize(zoom.fit ? null : { w, h });
    });
  });
</script>

{#snippet input(strip: StripState)}
  {#if collapse.has(strip.id)}
    <CollapsedStrip
      label={strip.label}
      meterKey={`s:${strip.id}`}
      online={strip.online}
      missing={mixer.isMissing(strip.hwKey)}
      mute={strip.mute}
      solo={strip.solo}
      mono={strip.mono}
      onexpand={() => collapse.set([strip.id], false)}
    />
  {:else}
    <InputStrip {strip} />
  {/if}
{/snippet}

<main class="rack" bind:this={rack}>
  <section class="group">
    <div class="grouplabel">
      Hardware Inputs
      {#if unused.length > 0}
        <button
          class="unused"
          title={unusedHidden ? "Expand the inputs with no device" : "Collapse the inputs with no device"}
          onclick={() => collapse.set(unused, !unusedHidden)}
        >
          {unusedHidden ? "SHOW UNUSED" : "HIDE UNUSED"}
        </button>
      {/if}
    </div>
    <div class="striprow">
      {#each hardware as strip (strip.id)}
        {@render input(strip)}
      {/each}
    </div>
  </section>

  <section class="group">
    <div class="grouplabel">Virtual Inputs</div>
    <div class="striprow">
      {#each virtual as strip (strip.id)}
        {@render input(strip)}
      {/each}
    </div>
  </section>

  <section class="group busgroup">
    <div class="grouplabel">
      <span title="Hardware outputs (A) and virtual microphones (B)">Outputs</span>
      {#if unusedBuses.length > 0}
        <button
          class="unused"
          title={unusedBusesHidden ? "Expand the outputs with no device" : "Collapse the outputs with no device"}
          onclick={() => collapsedBuses.set(unusedBuses, !unusedBusesHidden)}
        >
          {unusedBusesHidden ? "SHOW UNUSED" : "HIDE UNUSED"}
        </button>
      {/if}
    </div>
    <div class="striprow">
      {#each mixer.buses as bus (bus.id)}
        {#if collapsedBuses.has(bus.id)}
          <CollapsedStrip
            label={bus.label}
            badge={bus.id}
            meterKey={`b:${bus.id}`}
            online={bus.online}
            missing={mixer.isMissing(bus.targetHwKey)}
            mute={bus.mute}
            onexpand={() => collapsedBuses.set([bus.id], false)}
          />
        {:else}
          <BusStrip {bus} />
        {/if}
      {/each}
    </div>
  </section>
</main>

<style>
  .rack {
    flex: 1;
    min-height: 0;
    display: flex;
    align-items: stretch;
    /* Center when the window is wider than the mixer; never clip the left edge when narrower. */
    justify-content: safe center;
    gap: 16px;
    padding: 16px;
    background: var(--bg-1);
    overflow: auto;
  }
  .group {
    display: flex;
    flex-direction: column;
    gap: 8px;
    flex: none;
    /* Taller window = longer faders; below this, the rack scrolls vertically. */
    min-height: 560px;
    contain: layout paint style;
  }
  .grouplabel {
    display: flex;
    align-items: center;
    gap: 8px;
    white-space: nowrap;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-2);
    padding-left: 2px;
  }
  .unused {
    height: 18px;
    /* Keeps all three group labels, and so the strips, level. */
    margin: -3px 0 -3px auto;
    padding: 0 6px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    color: var(--text-3);
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
  }
  .unused:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  :global([data-touch]) .grouplabel {
    min-height: 32px;
  }
  :global([data-touch]) .unused {
    height: 32px;
    margin-block: 0;
    padding: 0 12px;
    font-size: 11px;
  }
  .striprow {
    display: flex;
    align-items: stretch;
    gap: 8px;
    flex: 1;
  }
  .rack::-webkit-scrollbar {
    width: 10px;
    height: 10px;
  }
  .rack::-webkit-scrollbar-track {
    background: var(--bg-1);
  }
  .rack::-webkit-scrollbar-thumb {
    background: var(--bg-4);
    border: 2px solid var(--bg-1);
    border-radius: 5px;
  }
  .rack::-webkit-scrollbar-thumb:hover {
    background: var(--border-1);
  }
  .rack::-webkit-scrollbar-corner {
    background: var(--bg-1);
  }
</style>
