<script lang="ts">
  import { zoom } from "../lib/state/zoom.svelte";
  import { startResize, type ResizeDirection } from "../lib/window";

  // The window is undecorated, so the compositor draws no borders to grab.
  const HANDLES: [ResizeDirection, string][] = [
    ["North", "n"],
    ["South", "s"],
    ["West", "w"],
    ["East", "e"],
    ["NorthWest", "nw"],
    ["NorthEast", "ne"],
    ["SouthWest", "sw"],
    ["SouthEast", "se"],
  ];

  function onmousedown(e: MouseEvent, dir: ResizeDirection) {
    if (e.button !== 0) return;
    e.preventDefault();
    void startResize(dir);
  }
</script>

<!-- --u is one screen pixel: handles stay the same size at any UI scale. -->
<div style:--u="{1 / zoom.level}px">
  {#each HANDLES as [dir, cls] (dir)}
    <!-- svelte-ignore a11y_no_static_element_interactions -- window border, not a semantic control -->
    <div class="handle {cls}" onmousedown={(e) => onmousedown(e, dir)}>
      {#if cls === "se"}
        <svg viewBox="0 0 18 18"><path d="M15 5L5 15M15 10l-5 5" stroke="currentColor" stroke-width="1.5" /></svg>
      {/if}
    </div>
  {/each}
</div>

<style>
  .handle {
    position: fixed;
    z-index: 50;
  }
  .n,
  .s {
    left: 0;
    right: 0;
    height: calc(6 * var(--u));
    cursor: ns-resize;
  }
  .w,
  .e {
    top: 0;
    bottom: 0;
    width: calc(6 * var(--u));
    cursor: ew-resize;
  }
  .n {
    top: 0;
    height: calc(4 * var(--u));
  }
  .s {
    bottom: 0;
  }
  .w {
    left: 0;
  }
  .e {
    right: 0;
  }
  .nw,
  .ne,
  .sw {
    width: calc(10 * var(--u));
    height: calc(10 * var(--u));
  }
  .nw {
    top: 0;
    left: 0;
    cursor: nwse-resize;
  }
  .ne {
    top: 0;
    right: 0;
    cursor: nesw-resize;
  }
  .sw {
    bottom: 0;
    left: 0;
    cursor: nesw-resize;
  }
  .se {
    right: 0;
    bottom: 0;
    width: calc(18 * var(--u));
    height: calc(18 * var(--u));
    cursor: nwse-resize;
    color: var(--text-3);
  }
  .se:hover {
    color: var(--text-1);
  }
  .se svg {
    display: block;
    width: 100%;
    height: 100%;
  }
</style>
