<script lang="ts">
  import { onMount } from "svelte";
  import { mixer } from "./lib/state/mixer.svelte";
  import { ui } from "./lib/state/ui.svelte";
  import { look } from "./lib/state/look.svelte";
  import { touch } from "./lib/state/touch.svelte";
  import { collapse, collapsedBuses, colorPads } from "./lib/state/stripview.svelte";
  import { installTouchTaps } from "./lib/utils/grip";
  import { zoom } from "./lib/state/zoom.svelte";
  import { FRAME } from "./lib/window";
  import ResizeHandles from "./components/ResizeHandles.svelte";
  import TopBar from "./components/TopBar.svelte";
  import StripRack from "./components/StripRack.svelte";
  import EqPanel from "./components/EqPanel.svelte";
  import DynPanel from "./components/DynPanel.svelte";
  import FxPanel from "./components/FxPanel.svelte";
  import BackupPanel from "./components/BackupPanel.svelte";
  import ThemePanel from "./components/ThemePanel.svelte";

  onMount(() => {
    look.init();
    touch.init();
    collapse.init();
    collapsedBuses.init();
    colorPads.init();
    zoom.init();
    void mixer.init();
    return installTouchTaps();
  });

  let eqOwner = $derived(ui.eqTarget !== null ? mixer.target(ui.eqTarget) : undefined);
  let dynStrip = $derived(ui.dynStrip !== null ? mixer.strip(ui.dynStrip) : undefined);
  let fxOwner = $derived(ui.fxTarget !== null ? mixer.target(ui.fxTarget) : undefined);
</script>

<!-- Shared by every knob. Hidden by size: display:none would disable it. -->
<svg width="0" height="0" style="position: absolute" aria-hidden="true">
  <linearGradient id="knob-shade" x1="0" y1="0" x2="0" y2="1">
    <stop offset="0" stop-color="#fff" stop-opacity="0.3" />
    <stop offset="0.45" stop-color="#fff" stop-opacity="0.04" />
    <stop offset="1" stop-color="#000" stop-opacity="0.3" />
  </linearGradient>
</svg>
<div class="app" style:--frame="{FRAME / zoom.level}px">
  <TopBar />
  {#if mixer.ready}
    <StripRack />
  {:else}
    <main class="loading">connecting…</main>
  {/if}
</div>
{#if ui.side === "colors"}
  <ThemePanel />
{:else if ui.side === "backup"}
  <BackupPanel />
{/if}
{#if eqOwner && ui.eqTarget}
  <EqPanel target={ui.eqTarget} owner={eqOwner} />
{/if}
{#if dynStrip}
  <DynPanel strip={dynStrip} />
{/if}
{#if fxOwner && ui.fxTarget}
  <FxPanel target={ui.fxTarget} owner={fxOwner} />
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
