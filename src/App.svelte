<script lang="ts">
  import { onMount } from "svelte";
  import { mixer } from "./lib/state/mixer.svelte";
  import { ui } from "./lib/state/ui.svelte";
  import { touch } from "./lib/state/touch.svelte";
  import { collapse } from "./lib/state/collapse.svelte";
  import { installTouchTaps } from "./lib/utils/grip";
  import { zoom } from "./lib/state/zoom.svelte";
  import { FRAME } from "./lib/window";
  import ResizeHandles from "./components/ResizeHandles.svelte";
  import TopBar from "./components/TopBar.svelte";
  import StripRack from "./components/StripRack.svelte";
  import EqPanel from "./components/EqPanel.svelte";
  import DynPanel from "./components/DynPanel.svelte";
  import ThemePanel from "./components/ThemePanel.svelte";

  onMount(() => {
    touch.init();
    collapse.init();
    zoom.init();
    void mixer.init();
    return installTouchTaps();
  });

  let eqStrip = $derived(ui.eqStrip !== null ? mixer.strip(ui.eqStrip) : undefined);
  let dynStrip = $derived(ui.dynStrip !== null ? mixer.strip(ui.dynStrip) : undefined);
</script>

<div class="app" style:--frame="{FRAME / zoom.level}px">
  <TopBar />
  {#if mixer.ready}
    <StripRack />
  {:else}
    <main class="loading">connecting…</main>
  {/if}
</div>
{#if ui.themeOpen}
  <ThemePanel />
{/if}
{#if eqStrip}
  <EqPanel strip={eqStrip} />
{/if}
{#if dynStrip}
  <DynPanel strip={dynStrip} />
{/if}
<ResizeHandles />

<style>
  .app {
    height: 100%;
    display: flex;
    flex-direction: column;
    /* Clear of the resize handles, so they never cover a scrollbar. */
    padding: 0 var(--frame) var(--frame);
    background: var(--bg-1);
  }
  .loading {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-1);
    color: var(--text-3);
    font: 500 11px var(--mono);
    letter-spacing: 0.08em;
  }
</style>
