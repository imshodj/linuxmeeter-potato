<script lang="ts">
  /** Plugin rack (VST3, VST2, LV2, LADSPA, CLAP) for one strip or bus.
   *  The plugins themselves live in Carla's window; this panel switches the
   *  rack in or out of the signal path and brings that window up. */
  import { fxNode, type BusState, type StripState } from "../lib/types";
  import type { Target } from "../lib/ipc";
  import { mixer } from "../lib/state/mixer.svelte";
  import { ui } from "../lib/state/ui.svelte";

  interface Props {
    target: Target;
    owner: StripState | BusState;
  }
  let { target, owner }: Props = $props();

  let isBus = $derived("bus" in target);
  let status = $derived(owner.fx ? mixer.fxStatus[fxNode(target)] : undefined);
  let statusText = $derived(
    !owner.fx
      ? "Off. Audio skips the rack."
      : status === "running"
        ? "On. Audio runs through the rack."
        : status === "failed"
          ? "Carla did not start or has quit, so audio skips the rack. OPEN RACK starts it again."
          : "Starting Carla… audio skips the rack until it is ready.",
  );

  function close() {
    ui.fxTarget = null;
  }
  function onkeydown(e: KeyboardEvent) {
    if (e.key === "Escape") close();
  }
</script>

<svelte:window {onkeydown} />

<!-- scrim click closes; Esc handled on window -->
<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="scrim" onclick={(e) => e.target === e.currentTarget && close()}>
  <div class="panel" role="dialog" aria-label="Plugins">
    <header>
      <div class="title">PLUGINS <span class="sub">{owner.label}</span></div>
      <button class="closebtn" title="Close" onclick={close}>
        <svg width="11" height="11" viewBox="0 0 12 12"><path d="M2.5 2.5l7 7M9.5 2.5l-7 7" stroke="currentColor" stroke-width="1.25" /></svg>
      </button>
    </header>

    {#if !mixer.fxAvailable}
      <p class="note">
        Plugins run in <b>Carla</b>, which is not installed. Install it, then reopen this panel:
        <code>sudo pacman -S carla</code>
      </p>
    {/if}

    <section>
      <div class="sechead">
        <span class="secname">PLUGIN RACK</span>
        <span class="secbtns">
          <button
            class="enbtn"
            class:active={owner.fx}
            aria-pressed={owner.fx}
            disabled={!mixer.fxAvailable && !owner.fx}
            onclick={() => mixer.setFx(target, !owner.fx)}
          >
            {owner.fx ? "ON" : "OFF"}
          </button>
        </span>
      </div>
      <div class="statusrow">
        <span class="dot" class:on={status === "running"} class:busy={status === "starting"} class:bad={status === "failed"}></span>
        <span class="status">{statusText}</span>
      </div>
      <button class="open" disabled={!mixer.fxAvailable} onclick={() => mixer.showFx(target)}>OPEN RACK</button>
    </section>

    <div class="sep"></div>

    <p class="note">
      In the rack window, <b>Add Plugin</b> loads VST3, VST2, LV2, LADSPA or CLAP plugins. The first time, press
      <b>Refresh</b> there so Carla finds the plugins you have installed. They run top to bottom,
      {isBus ? "before this bus's EQ and limiter" : "after this strip's own effects (denoise, gate, compressor, de-esser, EQ)"}.
    </p>
    <p class="note">
      Closing the rack window only hides it: the plugins keep running and the rack saves itself. Keep the
      <b>Pass-through</b> entry, or another plugin, in the rack: an empty Carla rack is silent.
    </p>
  </div>
</div>

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: rgba(10, 11, 13, 0.7);
    display: flex;
    align-items: center;
    justify-content: center;
  }
  .panel {
    width: min(420px, calc(100vw - 24px));
    max-height: calc(100vh - 24px);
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
  .title .sub {
    color: var(--text-2);
    font-weight: 500;
    margin-left: 6px;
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
  .sep {
    height: 1px;
    background: var(--border-0);
    margin: 0 -12px;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .sechead {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  .secname {
    font-size: 10px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--text-2);
  }
  .secbtns {
    display: flex;
    gap: 4px;
  }
  .enbtn,
  .open {
    height: 20px;
    padding: 0 10px;
    font: 500 10px var(--mono);
    letter-spacing: 0.06em;
    background: var(--bg-3);
    color: var(--text-3);
    border: 1px solid var(--border-0);
    border-radius: 2px;
    box-shadow: inset 0 1px 0 var(--hl-top);
  }
  .enbtn.active {
    background: var(--accent-glow);
    color: var(--accent);
    border-color: var(--accent);
  }
  .open {
    height: 28px;
    color: var(--text-1);
  }
  .open:hover:not(:disabled) {
    background: var(--bg-4);
  }
  .enbtn:disabled,
  .open:disabled {
    opacity: 0.45;
    cursor: default;
  }
  .statusrow {
    display: flex;
    align-items: baseline;
    gap: 8px;
  }
  .dot {
    flex: none;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    background: rgba(var(--ink), 0.2);
  }
  .dot.on {
    background: var(--accent);
    box-shadow: 0 0 6px var(--accent-glow);
  }
  .dot.busy {
    background: var(--text-3);
    animation: blink 1s steps(2) infinite;
  }
  .dot.bad {
    background: var(--mute);
  }
  @keyframes blink {
    50% {
      opacity: 0.3;
    }
  }
  .status {
    font-size: 11px;
    color: var(--text-2);
  }
  .note {
    margin: 0;
    font-size: 11px;
    line-height: 1.45;
    color: var(--text-3);
  }
  .note b {
    color: var(--text-2);
    font-weight: 600;
  }
  .note code {
    font: 500 10.5px var(--mono);
    color: var(--text-2);
  }
</style>
