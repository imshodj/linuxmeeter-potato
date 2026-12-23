<script lang="ts">
  import type { StripState } from "../lib/types";
  import { mixer } from "../lib/state/mixer.svelte";
  import { collapse, colorPads } from "../lib/state/stripview.svelte";
  import { look } from "../lib/state/look.svelte";
  import { ui } from "../lib/state/ui.svelte";
  import StripHeader from "./StripHeader.svelte";
  import Meter from "./Meter.svelte";
  import Scale from "./Scale.svelte";
  import Fader from "./Fader.svelte";
  import DbReadout from "./DbReadout.svelte";
  import Knob from "./Knob.svelte";
  import RoutingToggleGroup from "./RoutingToggleGroup.svelte";
  import MuteSoloButtons from "./MuteSoloButtons.svelte";
  import PanelButton from "./PanelButton.svelte";
  import ColorPad from "./ColorPad.svelte";

  interface Props {
    strip: StripState;
  }
  let { strip }: Props = $props();

  let padOpen = $derived(colorPads.has(strip.id));
  /** Bands 4–7 belong to the pad. */
  let colored = $derived(strip.eq.enabled && strip.eq.bands.slice(4).some((b) => b.gainDb !== 0));

  let deviceOptions = $derived(
    strip.kind === "hardware"
      ? mixer.devices.filter((d) => d.mediaClass === "Audio/Source").map((d) => ({ value: d.nodeName, label: d.description }))
      : [],
  );
  let missing = $derived(mixer.isMissing(strip.hwKey));
  let deviceDisplay = $derived(
    strip.kind === "hardware"
      ? strip.hwKey === null
        ? "select input…"
        : (mixer.devices.find((d) => d.nodeName === strip.hwKey)?.description ?? strip.hwKey)
      : `lm.strip.${strip.id}`,
  );
</script>

<div style:--strip={look.color(`s:${strip.id}`)} class="strip" class:offline={!strip.online && !missing} class:missing>
  <StripHeader
    stripKey={`s:${strip.id}`}
    label={strip.label}
    deviceValue={strip.hwKey}
    {deviceDisplay}
    {missing}
    {deviceOptions}
    deviceDisabled={strip.kind === "virtual"}
    ondevicechange={(v) => mixer.setStripDevice(strip.id, v)}
    oncollapse={() => collapse.set([strip.id], true)}
  />

  <div class="mf">
    <Meter key={`s:${strip.id}`} />
    <Scale />
    <Fader
      value={strip.gainDb}
      onchange={(db) => mixer.setGain({ strip: strip.id }, db)}
      onstart={() => mixer.beginGainDrag({ strip: strip.id })}
      onend={() => mixer.endGainDrag({ strip: strip.id })}
    />
  </div>
  <DbReadout value={strip.gainDb} />

  <div class="sep"></div>
  <div class="knobs">
    <Knob
      label="GATE"
      min={-70}
      max={0}
      value={strip.gate.thresholdDb}
      defaultValue={-40}
      enabled={strip.gate.enabled}
      onchange={(v) => mixer.setGateParams(strip.id, { ...strip.gate, thresholdDb: v, enabled: true })}
      onenabledchange={(on) => mixer.setGateParams(strip.id, { ...strip.gate, enabled: on })}
    />
    <Knob
      label="COMP"
      min={-60}
      max={0}
      value={strip.comp.thresholdDb}
      defaultValue={-18}
      enabled={strip.comp.enabled}
      onchange={(v) => mixer.setCompParams(strip.id, { ...strip.comp, thresholdDb: v, enabled: true })}
      onenabledchange={(on) => mixer.setCompParams(strip.id, { ...strip.comp, enabled: on })}
    />
    <div class="panelbtns">
      <PanelButton
        label="EQ"
        title="Open equalizer"
        active={strip.eq.enabled || strip.bass.enabled}
        onclick={() => (ui.eqTarget = { strip: strip.id })}
      />
      <PanelButton
        label="DYN"
        title="Open dynamics and enhancements (gate, compressor, AI denoise, de-esser, presets)"
        active={strip.gate.enabled || strip.comp.enabled || strip.deess.enabled || (strip.denoise.enabled && mixer.denoiseAvailable)}
        onclick={() => (ui.dynStrip = strip.id)}
      />
      <PanelButton
        label="XY"
        title="{padOpen ? 'Hide' : 'Show'} the voice color pad"
        active={colored}
        expanded={padOpen}
        onclick={() => colorPads.set([strip.id], !padOpen)}
      />
      <PanelButton
        label="FX"
        title="Plugins (VST3, LV2…) on this strip"
        active={strip.fx}
        onclick={() => (ui.fxTarget = { strip: strip.id })}
      />
    </div>
  </div>

  {#if padOpen}<ColorPad {strip} />{/if}

  <div class="sep"></div>
  <RoutingToggleGroup routes={strip.routes} ontoggle={(bus, on) => mixer.setRoute(strip.id, bus, on)} />

  <MuteSoloButtons
    mute={strip.mute}
    onmute={(on) => mixer.setMute({ strip: strip.id }, on)}
    solo={strip.solo}
    onsolo={(on) => mixer.setSolo(strip.id, on)}
    mono={strip.mono}
    onmono={(on) => mixer.setMono(strip.id, on)}
  />
</div>

<style>
  .strip {
    width: var(--strip-w);
    flex: none;
    background: var(--bg-2);
    border: 1px solid var(--border-0);
    border-radius: 4px;
    box-shadow: inset 0 1px 0 var(--hl-top);
    padding: 8px;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .strip.offline {
    opacity: 0.45;
  }
  .strip.missing .mf {
    opacity: 0.45;
  }
  .sep {
    height: 1px;
    background: var(--border-0);
    margin: 0 -8px;
  }
  .mf {
    display: flex;
    justify-content: center;
    gap: 5px;
    padding-top: 8px;
    /* Extra strip height becomes fader/meter travel, not blank card. */
    flex: 1;
    min-height: calc(var(--fader-h) + 8px);
  }
  .knobs {
    display: flex;
    justify-content: space-between;
    align-items: flex-start;
    padding: 0 2px;
  }
  .panelbtns {
    display: flex;
    flex-direction: column;
    gap: 3px;
    margin-top: 1px;
  }
  /* TOUCH: fader down the left, controls down the right, so a short screen
     still gets long fader travel and finger-sized buttons. */
  :global([data-touch]) .strip {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    grid-template-rows: auto auto auto minmax(0, 1fr) auto auto;
    gap: 8px;
  }
  :global([data-touch]) .strip > :global(.head),
  :global([data-touch]) .strip > :global(.ms) {
    grid-column: 1 / -1;
  }
  :global([data-touch]) .sep {
    display: none;
  }
  :global([data-touch]) .mf {
    grid-column: 1;
    grid-row: 2 / 5;
    padding: 16px 0;
  }
  :global([data-touch]) .strip > :global(.readout) {
    grid-column: 1;
    grid-row: 5;
  }
  :global([data-touch]) .knobs {
    grid-column: 2;
    grid-row: 2;
    flex-wrap: wrap;
    gap: 6px 0;
    padding: 0;
  }
  /* EQ DYN XY FX don't fit across the column at finger size: two by two. */
  :global([data-touch]) .panelbtns {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    width: 100%;
    gap: 5px;
    margin: 0;
  }
  :global([data-touch]) .strip > :global(.wrap) {
    grid-column: 2;
    grid-row: 3;
  }
  :global([data-touch]) .strip > :global(.routes) {
    grid-column: 2;
    grid-row: 4 / 6;
  }
  :global([data-touch]) .strip > :global(.ms) {
    grid-row: 6;
  }
</style>
