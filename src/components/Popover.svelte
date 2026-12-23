<script lang="ts">
  /** A top-bar button with a menu under it. Clicking elsewhere or Escape closes it. */
  import type { Snippet } from "svelte";

  interface Props {
    label: string;
    title: string;
    align?: "left" | "right";
    onopen?: () => void;
    /** Gets a function that closes the menu. */
    children: Snippet<[() => void]>;
  }
  let { label, title, align = "left", onopen, children }: Props = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  const close = () => (open = false);

  function onoutside(e: PointerEvent | TouchEvent) {
    if (open && !root.contains(e.target as Node)) close();
  }
  function onkeydown(e: KeyboardEvent) {
    if (!open || e.key !== "Escape") return;
    e.stopPropagation(); // not also the panel underneath
    close();
  }
</script>

<svelte:window onpointerdown={onoutside} ontouchstart={onoutside} onkeydowncapture={onkeydown} />

<div class="pop" bind:this={root} data-no-drag>
  <button
    class="trigger"
    class:open
    {title}
    aria-haspopup="menu"
    aria-expanded={open}
    onclick={() => {
      open = !open;
      if (open) onopen?.();
    }}
  >
    {label}
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
      <path d="M2.5 4l2.5 2.5L7.5 4" stroke="currentColor" stroke-width="1.25" />
    </svg>
  </button>
  {#if open}
    <div class="menu" class:right={align === "right"}>{@render children(close)}</div>
  {/if}
</div>

<style>
  .pop {
    position: relative;
  }
  .trigger {
    height: 24px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 6px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    color: var(--text-2);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .trigger:hover,
  .trigger.open {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .menu {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 40;
    width: 230px;
    max-height: 70vh;
    overflow-y: auto;
    padding: 4px;
    background: var(--bg-3);
    border: 1px solid var(--border-1);
    border-radius: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
    font-size: 12px;
    color: var(--text-1);
  }
  .menu.right {
    left: auto;
    right: 0;
  }
  .menu :global(.mitem) {
    width: 100%;
    min-height: 28px;
    padding: 4px 8px;
    display: flex;
    align-items: center;
    gap: 8px;
    text-align: left;
    border-radius: 3px;
  }
  .menu :global(.mitem:hover:not(:disabled)) {
    background: var(--bg-4);
  }
  .menu :global(.mitem > span) {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  :global([data-touch]) .trigger {
    height: 36px;
    padding: 0 12px;
    font-size: 11px;
  }
  :global([data-touch]) .menu {
    width: 290px;
    font-size: 14px;
  }
  :global([data-touch]) .menu :global(.mitem) {
    min-height: 44px;
  }
</style>
