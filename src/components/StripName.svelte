<script lang="ts">
  /** A strip's name in its own color. Clicking it offers other colors. */
  import { look } from "../lib/state/look.svelte";
  import { theme } from "../lib/state/theme.svelte";
  import { readableOn } from "../lib/utils/color";
  import { STRIP_COLORS, type StripKey } from "../lib/utils/look";

  interface Props {
    label: string;
    stripKey: StripKey;
  }
  let { label, stripKey }: Props = $props();

  let color = $derived(look.color(stripKey));
  let open = $state(false);
  /** The strip group clips what leaves it, so open toward the side with room. */
  let right = $state(false);
  let root: HTMLDivElement;

  function toggle() {
    const r = root.getBoundingClientRect();
    const g = (root.closest(".group") ?? document.body).getBoundingClientRect();
    right = g.right - r.left < r.right - g.left;
    open = !open;
  }
  function onoutside(e: Event) {
    if (open && !root.contains(e.target as Node)) open = false;
  }
  function onkeydown(e: KeyboardEvent) {
    if (open && e.key === "Escape") {
      e.stopPropagation();
      open = false;
    }
  }
</script>

<svelte:window onpointerdown={onoutside} ontouchstart={onoutside} onkeydowncapture={onkeydown} />

<div class="wrap" bind:this={root}>
  {#if color}
    <button
      class="name"
      style:color={readableOn(color, theme.colors.background)}
      title="{label}: click to change its color"
      aria-haspopup="menu"
      aria-expanded={open}
      onclick={toggle}>{label}</button
    >
  {:else}
    <div class="name" title={label}>{label}</div>
  {/if}
  {#if open && color}
    <div class="menu" class:right role="menu">
      {#each STRIP_COLORS as c}
        <button
          role="menuitemradio"
          aria-checked={c === color}
          aria-label="Color {c}"
          style:background={c}
          onclick={() => {
            look.setColor(stripKey, c);
            open = false;
          }}
        ></button>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
    min-width: 0;
  }
  .name {
    display: block;
    max-width: 100%;
    font-size: 12px;
    font-weight: 600;
    color: var(--text-1);
    text-align: left;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  button.name:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 30;
    display: grid;
    grid-template-columns: repeat(4, 22px);
    gap: 6px;
    padding: 8px;
    background: var(--bg-3);
    border: 1px solid var(--border-1);
    border-radius: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
  }
  .menu.right {
    left: auto;
    right: 0;
  }
  .menu button {
    height: 22px;
    border-radius: 4px;
  }
  .menu button[aria-checked="true"] {
    outline: 2px solid var(--text-1);
    outline-offset: 1px;
  }
  :global([data-touch]) .menu {
    grid-template-columns: repeat(4, 44px);
  }
  :global([data-touch]) .menu button {
    height: 44px;
  }
</style>
