<script lang="ts">
  interface Option {
    value: string;
    label: string;
  }
  interface Props {
    value: string | null;
    display: string;
    options: Option[];
    onchange?: (value: string) => void;
    disabled?: boolean;
    missing?: boolean;
  }
  let { value, display, options, onchange, disabled = false, missing = false }: Props = $props();

  let open = $state(false);
  let root: HTMLDivElement;
  /** The menu is wider than the strip; open it toward the side with room,
   *  since the strip group clips whatever leaves it. */
  let alignRight = $state(false);
  let room = $state(220);

  function toggle() {
    if (!open) {
      const r = root.getBoundingClientRect();
      const g = (root.closest(".group") ?? document.body).getBoundingClientRect();
      // Rects are in zoomed px outside Tauri; the ratio undoes that.
      const k = root.offsetWidth / r.width;
      const right = (g.right - r.left) * k;
      const left = (r.right - g.left) * k;
      alignRight = left > right && right < 320;
      room = Math.min(320, alignRight ? left : right);
    }
    open = !open;
  }

  function onWindowPointerDown(e: PointerEvent | TouchEvent) {
    if (open && root && !root.contains(e.target as Node)) open = false;
  }
</script>

<svelte:window onpointerdown={onWindowPointerDown} ontouchstart={onWindowPointerDown} />

<div class="wrap" bind:this={root}>
  <button
    class="dev"
    {disabled}
    aria-haspopup="listbox"
    aria-expanded={open}
    class:missing
    title={missing ? `${display} is unplugged. Plug it in, or pick another device.` : display}
    onclick={() => {
      if (!disabled) toggle();
    }}
  >
    <span>{missing ? "Unplugged" : display}</span>
    {#if !disabled && !missing}<svg width="10" height="10" viewBox="0 0 10 10" fill="none">
      <path d="M2.5 4l2.5 2.5L7.5 4" stroke="currentColor" stroke-width="1.25" />
    </svg>{/if}
  </button>
  {#if open}
    <div class="menu" class:right={alignRight} style:max-width="{room}px" role="listbox">
      {#each options as opt}
        <button
          class="item"
          role="option"
          title={opt.label}
          aria-selected={opt.value === value}
          class:selected={opt.value === value}
          onclick={() => {
            open = false;
            onchange?.(opt.value);
          }}
        >
          {opt.label}
        </button>
      {:else}
        <div class="none">No devices found</div>
      {/each}
    </div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  .dev {
    width: 100%;
    height: 22px;
    padding: 0 5px;
    display: flex;
    align-items: center;
    gap: 2px;
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    font-size: 11px;
    color: var(--text-2);
    text-align: left;
  }
  .dev:hover:not(:disabled) {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .dev:disabled {
    opacity: 0.5;
    cursor: default;
  }
  .dev.missing {
    border-color: var(--mute);
    color: var(--text-1);
  }
  .dev span {
    flex: 1;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .dev svg {
    flex: none;
    color: var(--text-3);
  }
  .menu {
    position: absolute;
    top: calc(100% + 2px);
    left: 0;
    min-width: 100%;
    width: max-content;
    z-index: 30;
    background: var(--bg-3);
    border: 1px solid var(--border-1);
    border-radius: 6px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.6);
    padding: 3px;
    display: flex;
    flex-direction: column;
  }
  .menu.right {
    left: auto;
    right: 0;
  }
  .none {
    padding: 5px 8px;
    font-size: 11px;
    color: var(--text-2);
    white-space: nowrap;
  }
  .item {
    padding: 5px 8px;
    font-size: 11px;
    color: var(--text-2);
    text-align: left;
    border-radius: 2px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .item:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .item.selected {
    color: var(--accent);
  }
  :global([data-touch]) .dev {
    height: 34px;
  }
  :global([data-touch]) .item {
    padding: 12px 10px;
    font-size: 13px;
  }
</style>
