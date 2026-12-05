<script lang="ts">
  import { BUS_IDS, isHardwareBus, type BusId } from "../lib/types";

  interface Props {
    routes: Record<BusId, boolean>;
    ontoggle: (bus: BusId, on: boolean) => void;
  }
  let { routes, ontoggle }: Props = $props();
</script>

<div class="routes">
  {#each BUS_IDS as bus}
    <button
      class="rbtn"
      class:virt={!isHardwareBus(bus)}
      title={isHardwareBus(bus) ? `Route to hardware out ${bus}` : `Route to virtual mic ${bus}`}
      class:active={routes[bus]}
      aria-pressed={routes[bus]}
      onclick={() => ontoggle(bus, !routes[bus])}
    >
      {bus}
    </button>
  {/each}
</div>

<style>
  /* Potato layout: A1–A5 on the top row, B1–B3 below. */
  .routes {
    display: grid;
    grid-template-columns: repeat(5, 1fr);
    gap: 3px;
  }
  .rbtn {
    height: 20px;
    min-width: 0;
    padding: 0;
    font: 500 9px var(--mono);
    letter-spacing: 0.02em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .rbtn:hover {
    background: var(--bg-4);
    color: var(--text-2);
  }
  .rbtn.virt:nth-child(6) {
    grid-column: 1;
  }
  .rbtn.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
</style>
