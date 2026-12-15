<script lang="ts">
  /** Panel docked under the top bar. No scrim: the mixer stays visible and
   *  usable beside it. */
  import type { Snippet } from "svelte";
  import { ui } from "../lib/state/ui.svelte";

  interface Props {
    title: string;
    actions?: Snippet;
    children: Snippet;
  }
  let { title, actions, children }: Props = $props();

  function close() {
    ui.side = null;
  }
  function onkeydown(e: KeyboardEvent) {
    // An EQ/dynamics panel opened on top takes Escape first.
    if (e.key === "Escape" && ui.eqTarget === null && ui.dynStrip === null && ui.fxTarget === null) close();
  }
</script>

<svelte:window {onkeydown} />

<div class="panel" role="dialog" aria-label={title}>
  <header>
    <div class="title">{title.toUpperCase()}</div>
    {@render actions?.()}
    <button class="closebtn" title="Close" onclick={close}>
      <svg width="11" height="11" viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.25" /></svg>
    </button>
  </header>
  {@render children()}
</div>

<style>
  .panel {
    position: fixed;
    top: calc(var(--topbar-h) + 8px);
    right: 12px;
    z-index: 30;
    width: 264px;
    max-height: calc(100% - var(--topbar-h) - 20px);
    overflow-y: auto;
    background: var(--bg-2);
    border: 1px solid var(--border-1);
    border-radius: 6px;
    box-shadow: inset 0 1px 0 var(--hl-top), 0 8px 24px rgba(0, 0, 0, 0.6);
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .panel > :global(*) {
    flex: none;
  }
  header {
    display: flex;
    align-items: center;
    gap: 8px;
  }
  .title {
    flex: 1;
    font-size: 12px;
    font-weight: 600;
    letter-spacing: 0.08em;
  }
  .panel :global(.btn) {
    height: 22px;
    padding: 0 10px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    color: var(--text-2);
  }
  .panel :global(.btn:hover:not(:disabled)) {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .panel :global(.btn:disabled) {
    opacity: 0.5;
    cursor: default;
  }
  .panel :global(input) {
    min-width: 0;
    height: 24px;
    padding: 0 8px;
    background: var(--bg-0);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    color: var(--text-1);
    font: 500 11px var(--mono);
  }
  .closebtn {
    width: 24px;
    height: 22px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
    border-radius: 2px;
  }
  .closebtn:hover {
    background: var(--mute);
    color: #fff;
  }
  :global([data-touch]) .panel {
    width: 340px;
  }
  :global([data-touch]) .panel :global(.btn),
  :global([data-touch]) .panel :global(input) {
    height: 36px;
  }
  :global([data-touch]) .closebtn {
    width: 44px;
    height: 36px;
  }
</style>
