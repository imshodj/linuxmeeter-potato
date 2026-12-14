<script lang="ts">
  import type { StripState } from "../lib/types";
  import { collapse } from "../lib/state/stripview.svelte";
  import Meter from "./Meter.svelte";

  interface Props {
    strip: StripState;
  }
  let { strip }: Props = $props();
</script>

<div class="mini" class:offline={!strip.online}>
  <button
    class="expand"
    title="Expand {strip.label}"
    aria-label="Expand {strip.label}"
    aria-expanded="false"
    onclick={() => collapse.set([strip.id], false)}
  >
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
      <path d="M4 2.5L6.5 5L4 7.5" stroke="currentColor" stroke-width="1.25" />
    </svg>
    <span class="name">{strip.label}</span>
  </button>
  <!-- Still live: show signal, and why it might be silent. -->
  {#if strip.online}
    <div class="level"><Meter key={`s:${strip.id}`} /></div>
  {/if}
  {#if strip.mute}<span class="flag m" title="Muted">M</span>{/if}
  {#if strip.solo}<span class="flag s" title="Solo">S</span>{/if}
  {#if strip.mono}<span class="flag mono" title="Mono">MO</span>{/if}
</div>

<style>
  .mini {
    width: 34px;
    flex: none;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 6px;
    padding-bottom: 8px;
    background: var(--bg-2);
    border: 1px solid var(--border-0);
    border-radius: 4px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .mini.offline {
    opacity: 0.6;
  }
  .expand {
    width: 100%;
    flex: 1;
    min-height: 0;
    padding-top: 10px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    border-radius: 3px;
    color: var(--text-2);
  }
  .expand:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .expand svg {
    flex: none;
  }
  .name {
    writing-mode: vertical-rl;
    min-height: 0;
    font-size: 12px;
    font-weight: 600;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .level {
    flex: none;
    height: var(--fader-h);
  }
  .flag {
    width: 22px;
    padding: 3px 0;
    border-radius: 2px;
    font: 500 10px var(--mono);
    text-align: center;
  }
  .flag.m {
    background: var(--mute);
    color: var(--on-mute);
  }
  .flag.s {
    background: var(--solo);
    color: var(--on-solo);
  }
  .flag.mono {
    font-size: 9px;
    color: var(--accent);
    border: 1px solid var(--accent);
  }
  :global([data-touch]) .mini {
    width: 48px;
  }
</style>
