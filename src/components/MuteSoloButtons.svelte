<script lang="ts">
  interface Props {
    mute: boolean;
    onmute: (on: boolean) => void;
    solo?: boolean;
    onsolo?: (on: boolean) => void;
    mono?: boolean;
    onmono?: (on: boolean) => void;
  }
  let { mute, onmute, solo, onsolo, mono, onmono }: Props = $props();
</script>

<div class="ms">
  <button class="msbtn m" class:active={mute} aria-pressed={mute} onclick={() => onmute(!mute)}>M</button>
  {#if onsolo}
    <button class="msbtn s" class:active={solo} aria-pressed={solo} onclick={() => onsolo?.(!solo)}>S</button>
  {/if}
  {#if onmono}
    <button
      class="msbtn mono"
      class:active={mono}
      aria-pressed={mono}
      title="Mono: mix left and right together"
      onclick={() => onmono?.(!mono)}>MONO</button
    >
  {/if}
</div>

<style>
  .ms {
    display: flex;
    gap: 4px;
  }
  .msbtn {
    flex: 1;
    height: 22px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .msbtn:hover {
    background: var(--bg-4);
    color: var(--text-2);
  }
  .msbtn.m.active {
    background: var(--mute);
    color: var(--on-mute);
    border-color: var(--mute);
  }
  .msbtn.s.active {
    background: var(--solo);
    color: var(--on-solo);
    border-color: var(--solo);
  }
  .msbtn.mono {
    flex: 1.4;
    padding: 0;
  }
  .msbtn.mono.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  :global([data-touch]) .msbtn {
    height: 44px;
    font-size: 14px;
  }
</style>
