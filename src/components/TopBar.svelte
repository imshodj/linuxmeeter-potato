<script lang="ts">
  import { onMount } from "svelte";
  import { ipc } from "../lib/ipc";
  import { look } from "../lib/state/look.svelte";
  import { mixer } from "../lib/state/mixer.svelte";
  import { touch } from "../lib/state/touch.svelte";
  import { ui } from "../lib/state/ui.svelte";
  import { zoom } from "../lib/state/zoom.svelte";
  import { METER_STYLES } from "../lib/utils/look";
  import { startDragging, toggleMaximize } from "../lib/window";
  import Popover from "./Popover.svelte";
  import SetupsMenu from "./SetupsMenu.svelte";
  import WindowControls from "./WindowControls.svelte";

  let autostart = $state(false);
  onMount(async () => {
    autostart = await ipc.getAutostart();
  });
  function toggleAutostart() {
    autostart = !autostart;
    void ipc.setAutostart(autostart);
  }

  let repairing = $state(false);
  function repair() {
    repairing = true; // the window closes and reopens, which resets this
    ipc.repair().catch(() => (repairing = false));
  }

  /** Drag only from non-interactive surface (buttons stop propagation naturally
   *  because we check the event target). A double-click toggles maximize —
   *  mousedown (not pointerdown) because only it carries the click count, and
   *  it must be decided here: once a drag starts, GTK owns the pointer. */
  function onmousedown(e: MouseEvent) {
    if (e.button !== 0) return;
    const el = e.target as HTMLElement;
    if (el.closest("button, input, [data-no-drag]")) return;
    if (e.detail === 2) void toggleMaximize();
    else void startDragging();
  }
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -- window-drag surface, not a semantic control -->
<header class="topbar" {onmousedown}>
  <div class="wordmark">LINUXMEETER</div>
  <div class="center">
    <SetupsMenu />
    <button
      class="toggle"
      class:active={mixer.takeDefaultOutput}
      aria-pressed={mixer.takeDefaultOutput}
      title="Route all desktop audio through the System strip (makes linuxmeeter the default output device)"
      onclick={() => mixer.setDefaultOutput(!mixer.takeDefaultOutput)}
    >
      DEFAULT OUT
    </button>
    <button
      class="toggle"
      class:attention={mixer.returned.length > 0}
      disabled={repairing}
      title={mixer.returned.length > 0
        ? "A device was plugged back in. If it is silent, press this to reconnect it. Keeps your settings; sound drops for a few seconds."
        : "Faders or sound not working? Restarts the mixer and reconnects everything. Keeps your settings; sound drops for a few seconds."}
      onclick={repair}
    >
      {repairing ? "FIXING…" : "FIX AUDIO"}
    </button>
  </div>
  <Popover label="SETTINGS" title="Size, touch layout, colors, backups and autostart" align="right">
    {#snippet children(close)}
      <div class="row" title="UI scale (Ctrl + scroll, Ctrl +/−, Ctrl 0 resets)">
        <span>Size</span>
        <button class="mbtn" title="Smaller" aria-label="Smaller" onclick={() => zoom.step(-1)}>−</button>
        <button class="mbtn wide" title="Reset to 100%" onclick={() => zoom.set(1)}>{Math.round(zoom.level * 100)}%</button>
        <button class="mbtn" title="Larger" aria-label="Larger" onclick={() => zoom.step(1)}>+</button>
      </div>
      {@render check("Fit to window", zoom.fit, () => zoom.toggleFit(), "Scale the whole mixer to fit the window")}
      {@render check("Touch layout", touch.on, () => touch.toggle(), "Finger-sized layout for touchscreens")}
      {@render check("Start at login", autostart, toggleAutostart, "Start linuxmeeter (minimized to tray) at login so virtual devices always exist")}
      <hr />
      <div class="row" title="How the level meters are drawn">
        <span>Meters</span>
        {#each METER_STYLES as m}
          <button class="mbtn text" class:on={look.current.meters === m} aria-pressed={look.current.meters === m} onclick={() => look.set({ meters: m })}>
            {m === "led" ? "LED" : m === "smooth" ? "Smooth" : "Flat"}
          </button>
        {/each}
      </div>
      {@render check("Shaded faders and knobs", look.current.shaded, () => look.set({ shaded: !look.current.shaded }), "Off is the plain flat look")}
      {@render check("Strip colors", look.current.stripColors, () => look.set({ stripColors: !look.current.stripColors }), "Give each strip its own color. Click a strip's name to change it")}
      <hr />
      <button class="mitem" onclick={() => { ui.side = "colors"; close(); }}>Colors…</button>
      <button class="mitem" onclick={() => { ui.side = "backup"; close(); }}>Backup and restore…</button>
    {/snippet}
  </Popover>
  <WindowControls />
</header>

{#snippet check(label: string, on: boolean, toggle: () => void, title: string)}
  <button class="mitem" role="menuitemcheckbox" aria-checked={on} {title} onclick={toggle}>
    <span>{label}</span>
    <i class:on></i>
  </button>
{/snippet}

<style>
  .topbar {
    flex: none;
    height: var(--topbar-h);
    background: var(--bg-1);
    border-bottom: 1px solid var(--border-0);
    display: flex;
    align-items: center;
    padding-left: 12px;
    gap: 12px;
  }
  .wordmark {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.14em;
    color: var(--text-2);
  }
  .wordmark::before {
    content: "";
    width: 8px;
    height: 8px;
    background: var(--accent);
    border-radius: 1px;
  }
  .center {
    margin: 0 auto;
    display: flex;
    align-items: center;
    gap: 6px;
  }
  .toggle {
    height: 24px;
    padding: 0 8px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .toggle:hover {
    background: var(--bg-4);
    color: var(--text-2);
  }
  .toggle.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  .toggle.attention {
    color: var(--accent);
    border-color: var(--accent);
  }
  .row {
    display: flex;
    align-items: center;
    gap: 3px;
    padding: 4px 8px;
  }
  .row span {
    flex: 1;
  }
  .mbtn {
    width: 24px;
    height: 24px;
    font: 500 12px var(--mono);
    background: var(--bg-2);
    border: 1px solid var(--border-1);
    border-radius: 2px;
  }
  .mbtn.wide {
    width: 48px;
    font-size: 11px;
  }
  .mbtn.text {
    width: auto;
    padding: 0 7px;
    font: 500 11px var(--ui);
  }
  .mbtn.on {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  .mbtn:hover:not(.on) {
    background: var(--bg-4);
  }
  i {
    flex: none;
    width: 26px;
    height: 14px;
    border-radius: 7px;
    background: var(--border-1);
    position: relative;
  }
  i::after {
    content: "";
    position: absolute;
    left: 2px;
    top: 2px;
    width: 10px;
    height: 10px;
    border-radius: 5px;
    background: var(--text-1);
  }
  i.on {
    background: var(--accent);
  }
  i.on::after {
    left: 14px;
    background: var(--on-accent);
  }
  hr {
    border: none;
    height: 1px;
    margin: 4px 0;
    background: var(--border-1);
  }
  :global([data-touch]) .toggle {
    height: 36px;
    padding: 0 12px;
    font-size: 11px;
  }
  :global([data-touch]) .mbtn {
    width: 44px;
    height: 40px;
  }
  :global([data-touch]) .mbtn.text {
    width: auto;
  }
  :global([data-touch]) .mbtn.wide {
    width: 56px;
  }
</style>
