<script lang="ts">
  import { onMount } from "svelte";
  import { ipc } from "../lib/ipc";
  import { mixer } from "../lib/state/mixer.svelte";
  import { touch } from "../lib/state/touch.svelte";
  import { zoom } from "../lib/state/zoom.svelte";
  import { startDragging, toggleMaximize } from "../lib/window";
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
    <button class="chip" title="Profile">
      {mixer.profileName}
      <svg width="10" height="10" viewBox="0 0 10 10" fill="none">
        <path d="M2.5 4l2.5 2.5L7.5 4" stroke="currentColor" stroke-width="1.25" />
      </svg>
    </button>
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
      class:active={autostart}
      aria-pressed={autostart}
      title="Start linuxmeeter (minimized to tray) at login so virtual devices always exist"
      onclick={toggleAutostart}
    >
      AUTOSTART
    </button>
    <button
      class="toggle"
      class:active={touch.on}
      aria-pressed={touch.on}
      title="Finger-sized layout for touchscreens"
      onclick={() => touch.toggle()}
    >
      TOUCH
    </button>
    <button
      class="toggle repair"
      disabled={repairing}
      title="Faders or sound not working? Restarts the mixer and reconnects everything. Keeps your settings; sound drops for a few seconds."
      onclick={repair}
    >
      {repairing ? "FIXING…" : "FIX AUDIO"}
    </button>
  </div>
  <div class="zoom" title="UI scale (Ctrl + scroll, Ctrl +/−, Ctrl 0 resets)">
    <button class="zbtn" title="Smaller" onclick={() => zoom.step(-1)}>−</button>
    <button class="zval" title="Reset to 100%" onclick={() => zoom.set(1)}>{Math.round(zoom.level * 100)}%</button>
    <button class="zbtn" title="Larger" onclick={() => zoom.step(1)}>+</button>
    <button
      class="toggle"
      class:active={zoom.fit}
      aria-pressed={zoom.fit}
      title="Scale the whole mixer to fit the window"
      onclick={() => zoom.toggleFit()}
    >
      FIT
    </button>
  </div>
  <button class="iconbtn" title="Settings">
    <svg width="14" height="14" viewBox="0 0 16 16" fill="none">
      <circle cx="8" cy="8" r="2.2" stroke="currentColor" stroke-width="1.25" />
      <path
        d="M8 1.5v2M8 12.5v2M1.5 8h2M12.5 8h2M3.4 3.4l1.4 1.4M11.2 11.2l1.4 1.4M12.6 3.4l-1.4 1.4M4.8 11.2l-1.4 1.4"
        stroke="currentColor"
        stroke-width="1.25"
      />
    </svg>
  </button>
  <WindowControls />
</header>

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
  .chip {
    height: 24px;
    padding: 0 8px;
    display: flex;
    align-items: center;
    gap: 6px;
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    font-size: 12px;
    color: var(--text-1);
  }
  .chip:hover {
    background: var(--bg-4);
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
  .toggle.repair {
    color: var(--accent);
  }
  .zoom {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .zoom .toggle {
    margin-left: 4px;
  }
  .zbtn,
  .zval {
    height: 24px;
    background: var(--bg-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    color: var(--text-2);
  }
  .zbtn {
    width: 22px;
    font: 500 13px var(--mono);
  }
  .zval {
    width: 46px;
    font: 500 10px var(--mono);
  }
  .zbtn:hover,
  .zval:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  .chip svg {
    color: var(--text-3);
  }
  .iconbtn {
    width: 28px;
    height: 24px;
    border-radius: 2px;
    display: flex;
    align-items: center;
    justify-content: center;
    color: var(--text-2);
  }
  .iconbtn:hover {
    background: var(--bg-4);
    color: var(--text-1);
  }
  :global([data-touch]) .chip,
  :global([data-touch]) .toggle,
  :global([data-touch]) .zbtn,
  :global([data-touch]) .zval,
  :global([data-touch]) .iconbtn {
    height: 36px;
  }
  :global([data-touch]) .toggle {
    padding: 0 12px;
    font-size: 11px;
  }
  :global([data-touch]) .zbtn,
  :global([data-touch]) .iconbtn {
    width: 40px;
  }
</style>
