<script lang="ts">
  import { mixer } from "../lib/state/mixer.svelte";
  import { setContentSize } from "../lib/window";
  import InputStrip from "./InputStrip.svelte";
  import BusStrip from "./BusStrip.svelte";

  let hardware = $derived(mixer.strips.filter((s) => s.kind === "hardware"));
  let virtual = $derived(mixer.strips.filter((s) => s.kind === "virtual"));

  const WINDOW_H = 860;
  let rack: HTMLElement;
  let fitted = false;

  // The window is resizable. Once, at startup, fit it to the strip content
  // (clamped to the screen); after that the user's size wins and the rack
  // scrolls if the window is smaller than the mixer.
  $effect(() => {
    void mixer.strips.length;
    void mixer.buses.length;
    if (!rack || fitted || mixer.strips.length === 0) return;
    fitted = true;
    requestAnimationFrame(() => {
      const groups = Array.from(rack.querySelectorAll<HTMLElement>(".group"));
      if (groups.length === 0) return;
      const content = groups.reduce((sum, g) => sum + g.offsetWidth, 0) + 16 * (groups.length + 1);
      const width = Math.min(content, window.screen.availWidth - 32);
      const height = Math.min(WINDOW_H, window.screen.availHeight - 32);
      void setContentSize(width, height);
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
