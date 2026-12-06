<script lang="ts">
  import { mixer } from "../lib/state/mixer.svelte";
  import { FRAME, initWindowSize } from "../lib/window";
  import { touch } from "../lib/state/touch.svelte";
  import { zoom } from "../lib/state/zoom.svelte";
  import InputStrip from "./InputStrip.svelte";
  import BusStrip from "./BusStrip.svelte";

  let hardware = $derived(mixer.strips.filter((s) => s.kind === "hardware"));
  let virtual = $derived(mixer.strips.filter((s) => s.kind === "virtual"));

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
    requestAnimationFrame(() => {
      const z = zoom.level;
      const w = Math.min(contentWidth() * z + 2 * FRAME, window.screen.availWidth - 32);
      const h = Math.min(WINDOW_H * z + FRAME, window.screen.availHeight - 32);
      // FIT mode scales to the window instead of the other way round.
      void initWindowSize(zoom.fit ? null : { w, h });
    });
  });
</script>

<main class="rack" bind:this={rack}>
  <section class="group">
    <div class="grouplabel">Hardware Inputs</div>
    <div class="striprow">
      {#each hardware as strip (strip.id)}
        <InputStrip {strip} />
      {/each}
    </div>
  </section>

  <section class="group">
    <div class="grouplabel">Virtual Inputs</div>
    <div class="striprow">
      {#each virtual as strip (strip.id)}
        <InputStrip {strip} />
      {/each}
    </div>
  </section>

  <section class="group busgroup">
    <div class="grouplabel">Hardware Out · Virtual Out</div>
    <div class="striprow">
      {#each mixer.buses as bus (bus.id)}
        <BusStrip {bus} />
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
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--text-2);
    padding-left: 2px;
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
